import assert from "node:assert/strict";
import { test } from "node:test";
import { fromBase64Url } from "../src/bytes.ts";
import { importSigningKey, lookupIdOf } from "../src/checkcode.ts";
import { open } from "../src/open.ts";
import { MemoryStore } from "../src/store.ts";
import { type Deps, handle, issueAndStore } from "../src/worker.ts";
import { EXPIRED_CONFIG, SAMPLE_CONFIG, TEST_SEED } from "../scripts/fixtures.ts";

const NOW = 1796553600;

async function setup(): Promise<Deps> {
  return {
    store: new MemoryStore(),
    signingKey: await importSigningKey(TEST_SEED),
    linkBase: "https://example.org/",
    now: () => NOW,
  };
}

function post(path: string, body: unknown): Request {
  return new Request(`https://api.example.org${path}`, { method: "POST", body: JSON.stringify(body) });
}

test("short-code redemption binds the first device", async () => {
  const deps = await setup();
  const { issued } = await issueAndStore(deps, SAMPLE_CONFIG);
  const lookup_id = await lookupIdOf(issued.codeDisplay);

  const first = await handle(deps, post("/v1/redeem", { lookup_id, device_id: "device-aaaaaaaa" }));
  assert.equal(first.status, 200);
  const { blob } = (await first.json()) as { blob: string };
  const config = await open(fromBase64Url(blob), issued.code, [deps.signingKey.publicKey], NOW);
  assert.equal(config.id, SAMPLE_CONFIG.id);

  const again = await handle(deps, post("/v1/redeem", { lookup_id, device_id: "device-aaaaaaaa" }));
  assert.equal(again.status, 200);

  const other = await handle(deps, post("/v1/redeem", { lookup_id, device_id: "device-bbbbbbbb" }));
  assert.equal(other.status, 409);
  assert.deepEqual(await other.json(), { error: "code.already_used" });
});

test("unknown, expired and malformed requests", async () => {
  const deps = await setup();
  const missing = await handle(deps, post("/v1/redeem", { lookup_id: "0".repeat(32), device_id: "device-aaaaaaaa" }));
  assert.equal(missing.status, 404);

  const { issued } = await issueAndStore(deps, EXPIRED_CONFIG);
  const lookup_id = await lookupIdOf(issued.code);
  const expired = await handle(deps, post("/v1/redeem", { lookup_id, device_id: "device-aaaaaaaa" }));
  assert.equal(expired.status, 410);

  assert.equal((await handle(deps, post("/v1/redeem", { lookup_id: "xyz" }))).status, 400);
  assert.equal((await handle(deps, post("/v1/issue", {}))).status, 501);
  assert.equal((await handle(deps, post("/v1/nope", {}))).status, 404);
});
