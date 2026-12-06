import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { decodeCode, encodeCode, formatCode, normalizeCode } from "../src/base32.ts";
import { fromBase64Url, toBase64Url, toHex } from "../src/bytes.ts";
import { derive, importSigningKey, issue, toLink } from "../src/checkcode.ts";
import { OpenError, open, parseLink } from "../src/open.ts";
import { EXPIRED_CONFIG, SAMPLE_CONFIG, TEST_CODE_BYTES, TEST_SEED } from "../scripts/fixtures.ts";

const NOW = 1796553600;
const key = await importSigningKey(TEST_SEED);

async function rejects(p: Promise<unknown>, code: string) {
  await assert.rejects(p, (e: unknown) => e instanceof OpenError && e.code === code);
}

test("base32 round trip and normalization", () => {
  const code = encodeCode(TEST_CODE_BYTES);
  assert.equal(code.length, 16);
  assert.deepEqual(decodeCode(code), TEST_CODE_BYTES);
  assert.equal(normalizeCode(formatCode(code).toLowerCase()), code);
  assert.equal(normalizeCode("oOiIlL0011223344"), "0011110011223344");
  assert.equal(normalizeCode("ABCD"), null);
  assert.equal(normalizeCode("UUUUUUUUUUUUUUUU"), null);
  assert.equal(encodeCode(new Uint8Array(10)), "0000000000000000");
  assert.equal(encodeCode(new Uint8Array(10).fill(255)), "ZZZZZZZZZZZZZZZZ");
});

test("derivation is deterministic and the three outputs differ", async () => {
  const a = await derive(TEST_CODE_BYTES);
  const b = await derive(TEST_CODE_BYTES);
  assert.equal(a.lookupId, b.lookupId);
  assert.match(a.lookupId, /^[0-9a-f]{32}$/);
  assert.equal(a.encKey.length, 32);
  assert.equal(a.nonce.length, 12);
  assert.notEqual(toHex(a.encKey).slice(0, 32), a.lookupId);
});

test("issue then open returns the same configuration", async () => {
  const issued = await issue(SAMPLE_CONFIG, key);
  const config = await open(issued.blob, issued.codeDisplay, [key.publicKey], NOW);
  assert.deepEqual(config, SAMPLE_CONFIG);
});

test("link form round trip, host is ignored", async () => {
  const issued = await issue(SAMPLE_CONFIG, key);
  const link = toLink(issued, "https://mirror.example.net");
  const { blob, code } = parseLink(link);
  assert.deepEqual(await open(blob, code, [key.publicKey], NOW), SAMPLE_CONFIG);
  const custom = link.replace("https://mirror.example.net/", "netpathproof://");
  assert.deepEqual(parseLink(custom).blob, blob);
});

test("wrong code, tampering, unknown key and expiry are rejected with stable codes", async () => {
  const issued = await issue(SAMPLE_CONFIG, key, TEST_CODE_BYTES);
  await rejects(open(issued.blob, "0000-0000-0000-0000", [key.publicKey], NOW), "code.decrypt_failed");
  await rejects(open(issued.blob, "not a code", [key.publicKey], NOW), "code.invalid_format");

  const tampered = issued.blob.slice();
  tampered[tampered.length - 20]! ^= 1;
  await rejects(open(tampered, issued.code, [key.publicKey], NOW), "code.decrypt_failed");

  const other = await importSigningKey(new Uint8Array(32).fill(7));
  await rejects(open(issued.blob, issued.code, [other.publicKey], NOW), "code.unknown_key");
  await rejects(open(issued.blob, issued.code, [], NOW), "code.unknown_key");

  const expired = await issue(EXPIRED_CONFIG, key);
  await rejects(open(expired.blob, expired.code, [key.publicKey], NOW), "code.expired");
});

test("a container signed by another key under a trusted key id is rejected", async () => {
  // Forge: re-encrypt a container whose signature bytes were altered.
  const issued = await issue(SAMPLE_CONFIG, key, TEST_CODE_BYTES);
  const d = await derive(TEST_CODE_BYTES);
  const { encryptContainer, signContainer } = await import("../src/checkcode.ts");
  const container = await signContainer(new TextEncoder().encode(JSON.stringify(SAMPLE_CONFIG)), key);
  container[20]! ^= 1; // inside the signature
  const blob = await encryptContainer(container, d);
  await rejects(open(blob, issued.code, [key.publicKey], NOW), "code.bad_signature");

  const container2 = await signContainer(new TextEncoder().encode(JSON.stringify(SAMPLE_CONFIG)), key);
  container2[container2.length - 3]! ^= 1; // inside the payload
  await rejects(open(await encryptContainer(container2, d), issued.code, [key.publicKey], NOW), "code.bad_signature");
});

test("committed test vectors match this implementation", async () => {
  const path = new URL("../../../spec/test-vectors/checkcode-v1.json", import.meta.url);
  const v = JSON.parse(readFileSync(path, "utf8"));
  assert.equal(v.signing_key.public_key_hex, toHex(key.publicKey));
  assert.equal(v.signing_key.key_id_hex, toHex(key.keyId));
  const d = await derive(TEST_CODE_BYTES);
  assert.equal(v.code.lookup_id, d.lookupId);
  assert.equal(v.code.enc_key_hex, toHex(d.encKey));
  assert.equal(v.code.nonce_hex, toHex(d.nonce));
  for (const input of v.code.accepted_inputs) assert.equal(normalizeCode(input), v.code.text, input);
  for (const input of v.code.rejected_inputs) assert.equal(normalizeCode(input), null, input);
  const issued = await issue(SAMPLE_CONFIG, key, TEST_CODE_BYTES);
  assert.equal(v.cases[0].blob_b64url, toBase64Url(issued.blob));
  for (const c of v.cases) {
    const p = open(fromBase64Url(c.blob_b64url), v.code.text, [key.publicKey], NOW);
    if (c.expect_error) await rejects(p, c.expect_error);
    else assert.equal(JSON.stringify(await p), c.payload_utf8);
  }
});
