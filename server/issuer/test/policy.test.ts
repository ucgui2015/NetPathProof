import assert from "node:assert/strict";
import { test } from "node:test";
import { type Config, ConfigError, validateConfig } from "../src/config.ts";
import { checkHost, checkUrl } from "../src/policy.ts";
import { featurePoints, price } from "../src/pricing.ts";
import { POLICY_CASES, SAMPLE_CONFIG } from "../scripts/fixtures.ts";

test("target policy cases", () => {
  for (const c of POLICY_CASES) {
    assert.equal(checkHost(c.host) === null, c.allowed, `host ${JSON.stringify(c.host)}`);
  }
});

test("url policy", () => {
  assert.equal(checkUrl("https://example.com/probe?size=1"), null);
  assert.notEqual(checkUrl("https://192.168.0.1/"), null);
  assert.notEqual(checkUrl("https://[::1]:8443/"), null);
  assert.notEqual(checkUrl("ftp://example.com/"), null);
  assert.notEqual(checkUrl("https://user:pw@example.com/"), null);
  assert.notEqual(checkUrl("not a url"), null);
});

function invalid(patch: (c: Config) => void, code: string) {
  const c = structuredClone(SAMPLE_CONFIG);
  patch(c);
  assert.throws(
    () => validateConfig(c),
    (e: unknown) => e instanceof ConfigError && e.code === code,
  );
}

test("configuration validation", () => {
  validateConfig(SAMPLE_CONFIG);
  invalid((c) => (c.tasks = []), "config.invalid");
  invalid((c) => (c.exp = c.iat), "config.invalid");
  invalid((c) => (c.report.email = "nobody"), "config.invalid");
  invalid((c) => (c.issuer.name = {}), "config.invalid");
  invalid((c) => c.tasks.push({ kind: "tcp", host: "example.com", port: 70000 }), "config.invalid");
  invalid((c) => c.tasks.push({ kind: "tcp", host: "example.com", port: 443, count: 21 }), "config.invalid");
  invalid((c) => c.tasks.push({ kind: "bogus" } as never), "config.invalid");
  invalid((c) => c.tasks.push({ kind: "dns", host: "10.0.0.5" }), "policy.forbidden_target");
  invalid((c) => c.tasks.push({ kind: "http", url: "http://localhost:8080/" }), "policy.forbidden_target");
});

test("pricing counts each feature point once", () => {
  assert.deepEqual(featurePoints(SAMPLE_CONFIG), ["basic", "route"]);
  assert.equal(price(SAMPLE_CONFIG), 2);
});
