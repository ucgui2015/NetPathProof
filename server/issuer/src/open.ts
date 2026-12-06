// Reference implementation of the client side: decrypt, verify, parse.
// The real client is the Rust core. This copy exists for tests and for service-provider tooling.

import { decodeCode } from "./base32.ts";
import { buf, concat, fromBase64Url, toHex, utf8 } from "./bytes.ts";
import { derive, keyIdOf } from "./checkcode.ts";
import type { Config } from "./config.ts";

export class OpenError extends Error {
  readonly code: string;
  constructor(code: string) {
    super(code);
    this.code = code;
  }
}

/** Splits a link into blob and code. Only the last path segment and the fragment matter. */
export function parseLink(link: string): { blob: Uint8Array; code: string } {
  const hash = link.indexOf("#");
  if (hash < 0) throw new OpenError("code.invalid_format");
  const code = link.slice(hash + 1);
  const path = link.slice(0, hash).replace(/\?.*$/, "");
  const marker = path.lastIndexOf("/c/");
  if (marker < 0) throw new OpenError("code.invalid_format");
  try {
    return { blob: fromBase64Url(path.slice(marker + 3)), code };
  } catch {
    throw new OpenError("code.invalid_format");
  }
}

export async function open(blob: Uint8Array, code: string, trustedPublicKeys: Uint8Array[], now: number): Promise<Config> {
  const codeBytes = decodeCode(code);
  if (codeBytes === null) throw new OpenError("code.invalid_format");
  if (blob.length < 1 + 16 || blob[0] !== 1) throw new OpenError("code.decrypt_failed");
  const d = await derive(codeBytes);
  let container: Uint8Array;
  try {
    const aes = await crypto.subtle.importKey("raw", buf(d.encKey), "AES-GCM", false, ["decrypt"]);
    container = new Uint8Array(
      await crypto.subtle.decrypt(
        { name: "AES-GCM", iv: buf(d.nonce), additionalData: buf(utf8("NPP-BLOB-V1")), tagLength: 128 },
        aes,
        buf(blob.slice(1)),
      ),
    );
  } catch {
    throw new OpenError("code.decrypt_failed");
  }
  if (container.length < 73 || toHex(container.slice(0, 4)) !== toHex(utf8("NPC1")) || container[4] !== 0) {
    throw new OpenError("config.invalid");
  }
  const keyId = container.slice(5, 9);
  const signature = container.slice(9, 73);
  const payload = container.slice(73);
  let publicKey: Uint8Array | null = null;
  for (const k of trustedPublicKeys) {
    if (toHex(await keyIdOf(k)) === toHex(keyId)) publicKey = k;
  }
  if (publicKey === null) throw new OpenError("code.unknown_key");
  const vk = await crypto.subtle.importKey("raw", buf(publicKey), { name: "Ed25519" }, false, ["verify"]);
  const message = concat(utf8("NPP-CONFIG-V1"), new Uint8Array([0]), container.slice(4, 5), keyId, payload);
  if (!(await crypto.subtle.verify({ name: "Ed25519" }, vk, buf(signature), buf(message)))) {
    throw new OpenError("code.bad_signature");
  }
  let config: Config;
  try {
    config = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(payload)) as Config;
  } catch {
    throw new OpenError("config.invalid");
  }
  if (config.v !== 1) throw new OpenError("config.invalid");
  if (config.exp <= now) throw new OpenError("code.expired");
  if (config.iat > now + 600) throw new OpenError("config.invalid");
  return config;
}
