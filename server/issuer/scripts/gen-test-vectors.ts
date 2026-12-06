// Writes spec/test-vectors/*.json. Run with: pnpm gen-vectors
// The Rust core loads the same files in its tests, which keeps both implementations in step.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { formatCode } from "../src/base32.ts";
import { toBase64Url, toHex, utf8 } from "../src/bytes.ts";
import { derive, importSigningKey, issue, signContainer, toLink } from "../src/checkcode.ts";
import { EXPIRED_CONFIG, POLICY_CASES, SAMPLE_CONFIG, TEST_CODE_BYTES, TEST_SEED } from "./fixtures.ts";

const outDir = resolve(dirname(fileURLToPath(import.meta.url)), "../../../spec/test-vectors");
mkdirSync(outDir, { recursive: true });

const key = await importSigningKey(TEST_SEED);
const d = await derive(TEST_CODE_BYTES);

async function makeCase(name: string, config: typeof SAMPLE_CONFIG, expectError: string | null) {
  const issued = await issue(config, key, TEST_CODE_BYTES);
  const payload = JSON.stringify(config);
  return {
    name,
    expect_error: expectError,
    payload_utf8: payload,
    container_b64url: toBase64Url(await signContainer(utf8(payload), key)),
    blob_b64url: toBase64Url(issued.blob),
    link: toLink(issued, "https://example.org/"),
  };
}

const basic = await makeCase("valid", SAMPLE_CONFIG, null);
const code = basic.link.slice(basic.link.indexOf("#") + 1).replace(/-/g, "");

const vectors = {
  description:
    "NetPathProof check-code v1 test vectors. The signing key is a PUBLIC test key: production builds must not trust it.",
  spec: "spec/check-code-v1.md",
  signing_key: {
    seed_hex: toHex(TEST_SEED),
    public_key_hex: toHex(key.publicKey),
    key_id_hex: toHex(key.keyId),
  },
  code: {
    bytes_hex: toHex(TEST_CODE_BYTES),
    text: code,
    display: formatCode(code),
    accepted_inputs: [
      code,
      formatCode(code),
      formatCode(code).toLowerCase(),
      ` ${formatCode(code).replace(/-/g, " ")} `,
      code.replace(/0/g, "O").replace(/1/g, "l"),
    ],
    rejected_inputs: ["", "ABCD", `${code}0`, code.slice(0, 15) + "U", code.slice(0, 15) + "*"],
    lookup_id: d.lookupId,
    enc_key_hex: toHex(d.encKey),
    nonce_hex: toHex(d.nonce),
  },
  cases: [basic, await makeCase("expired", EXPIRED_CONFIG, "code.expired")],
};

writeFileSync(resolve(outDir, "checkcode-v1.json"), JSON.stringify(vectors, null, 2) + "\n");
writeFileSync(
  resolve(outDir, "policy-v1.json"),
  JSON.stringify({ description: "Target policy cases. See spec/check-code-v1.md section 8.", hosts: POLICY_CASES }, null, 2) + "\n",
);
console.log(`wrote ${outDir}/checkcode-v1.json and policy-v1.json`);
