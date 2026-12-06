// Check-code issuing: sign, encrypt, derive. See spec/check-code-v1.md.
// WebCrypto only, so the same code runs in Cloudflare Workers and Node.

import { CODE_BYTES, decodeCode, encodeCode, formatCode } from "./base32.ts";
import { buf, concat, toBase64Url, toHex, utf8 } from "./bytes.ts";
import { type Config, ConfigError, LIMITS, validateConfig } from "./config.ts";

const SALT = utf8("NPP-CODE-V1");
const SIGN_CONTEXT = concat(utf8("NPP-CONFIG-V1"), new Uint8Array([0]));
const BLOB_AAD = utf8("NPP-BLOB-V1");
const MAGIC = utf8("NPC1");
const BLOB_VERSION = 1;
// PKCS#8 wrapper for a raw 32-byte Ed25519 seed.
const PKCS8_ED25519_PREFIX = new Uint8Array([
  0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);

export interface SigningKey {
  privateKey: CryptoKey;
  /** Raw 32-byte public key. */
  publicKey: Uint8Array;
  /** First 4 bytes of SHA-256(publicKey). */
  keyId: Uint8Array;
}

export interface Derived {
  lookupId: string;
  encKey: Uint8Array;
  nonce: Uint8Array;
}

export interface Issued {
  /** 16 characters, no separators. Show it once, never store it. */
  code: string;
  /** XXXX-XXXX-XXXX-XXXX */
  codeDisplay: string;
  /** What the platform stores, keyed by lookupId. */
  lookupId: string;
  blob: Uint8Array;
}

export async function importSigningKey(seed: Uint8Array): Promise<SigningKey> {
  if (seed.length !== 32) throw new Error("Ed25519 seed must be 32 bytes");
  const privateKey = await crypto.subtle.importKey(
    "pkcs8",
    buf(concat(PKCS8_ED25519_PREFIX, seed)),
    { name: "Ed25519" },
    true,
    ["sign"],
  );
  const jwk = await crypto.subtle.exportKey("jwk", privateKey);
  const publicKey = Uint8Array.from(atob(jwk.x!.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
  return { privateKey, publicKey, keyId: await keyIdOf(publicKey) };
}

export async function keyIdOf(publicKey: Uint8Array): Promise<Uint8Array> {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", buf(publicKey))).slice(0, 4);
}

async function hkdf(ikm: Uint8Array, info: string, length: number): Promise<Uint8Array> {
  const key = await crypto.subtle.importKey("raw", buf(ikm), "HKDF", false, ["deriveBits"]);
  const bits = await crypto.subtle.deriveBits(
    { name: "HKDF", hash: "SHA-256", salt: buf(SALT), info: buf(utf8(info)) },
    key,
    length * 8,
  );
  return new Uint8Array(bits);
}

export async function derive(codeBytes: Uint8Array): Promise<Derived> {
  if (codeBytes.length !== CODE_BYTES) throw new Error("check code must be 10 bytes");
  return {
    lookupId: toHex(await hkdf(codeBytes, "lookup", 16)),
    encKey: await hkdf(codeBytes, "enc", 32),
    nonce: await hkdf(codeBytes, "nonce", 12),
  };
}

/** Lookup id for a code as typed by a user, or null when the code is malformed. */
export async function lookupIdOf(code: string): Promise<string | null> {
  const bytes = decodeCode(code);
  return bytes === null ? null : (await derive(bytes)).lookupId;
}

/** magic || flags || key_id || signature || payload */
export async function signContainer(payload: Uint8Array, key: SigningKey): Promise<Uint8Array> {
  if (payload.length > LIMITS.payloadBytes) {
    throw new ConfigError("config.invalid", `payload is ${payload.length} bytes, limit is ${LIMITS.payloadBytes}`);
  }
  const flags = new Uint8Array([0]);
  const message = concat(SIGN_CONTEXT, flags, key.keyId, payload);
  const signature = new Uint8Array(await crypto.subtle.sign({ name: "Ed25519" }, key.privateKey, buf(message)));
  return concat(MAGIC, flags, key.keyId, signature, payload);
}

export async function encryptContainer(container: Uint8Array, d: Derived): Promise<Uint8Array> {
  const aes = await crypto.subtle.importKey("raw", buf(d.encKey), "AES-GCM", false, ["encrypt"]);
  const ct = await crypto.subtle.encrypt(
    { name: "AES-GCM", iv: buf(d.nonce), additionalData: buf(BLOB_AAD), tagLength: 128 },
    aes,
    buf(container),
  );
  return concat(new Uint8Array([BLOB_VERSION]), new Uint8Array(ct));
}

/**
 * Validate, sign and encrypt a configuration.
 * `codeBytes` is only passed by tests and vector generation; production callers leave it out.
 */
export async function issue(config: Config, key: SigningKey, codeBytes?: Uint8Array): Promise<Issued> {
  validateConfig(config);
  const bytes = codeBytes ?? crypto.getRandomValues(new Uint8Array(CODE_BYTES));
  const payload = utf8(JSON.stringify(config));
  const container = await signContainer(payload, key);
  const d = await derive(bytes);
  const blob = await encryptContainer(container, d);
  const code = encodeCode(bytes);
  return { code, codeDisplay: formatCode(code), lookupId: d.lookupId, blob };
}

/** Link form: works without the platform. The code travels in the fragment. */
export function toLink(issued: Issued, baseUrl: string): string {
  const base = baseUrl.endsWith("/") ? baseUrl : `${baseUrl}/`;
  return `${base}c/${toBase64Url(issued.blob)}#${issued.codeDisplay}`;
}
