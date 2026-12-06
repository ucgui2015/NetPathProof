// HTTP surface of the issuing service. Skeleton: account, billing and durable storage are not wired yet.
//
//   POST /v1/redeem   client -> platform, short-code form (spec/check-code-v1.md section 5.2)
//   POST /v1/issue    console -> platform, sign a configuration (needs authentication, not implemented)

import { toBase64Url } from "./bytes.ts";
import { type Issued, type SigningKey, issue, toLink } from "./checkcode.ts";
import { type Config, ConfigError } from "./config.ts";
import { featurePoints, price } from "./pricing.ts";
import type { CodeStore } from "./store.ts";

export interface Deps {
  store: CodeStore;
  signingKey: SigningKey;
  /** Base URL used when building links, e.g. https://example.org/ */
  linkBase: string;
  now: () => number;
}

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });
}

export async function redeem(deps: Deps, body: unknown): Promise<Response> {
  const b = body as { lookup_id?: unknown; device_id?: unknown };
  if (typeof b?.lookup_id !== "string" || !/^[0-9a-f]{32}$/.test(b.lookup_id)) {
    return json(400, { error: "code.invalid_format" });
  }
  if (typeof b.device_id !== "string" || b.device_id.length < 8 || b.device_id.length > 128) {
    return json(400, { error: "code.invalid_format" });
  }
  const found = await deps.store.get(b.lookup_id);
  if (!found) return json(404, { error: "code.not_found" });
  if (found.revoked || found.exp <= deps.now()) return json(410, { error: "code.expired" });
  const bound = await deps.store.bind(b.lookup_id, b.device_id);
  if (!bound || bound.deviceId !== b.device_id) return json(409, { error: "code.already_used" });
  return json(200, { blob: toBase64Url(bound.blob) });
}

export interface IssueResult {
  issued: Issued;
  link: string;
  points: number;
}

/** Core of /v1/issue. The caller is responsible for authentication and for charging `points`. */
export async function issueAndStore(deps: Deps, config: Config): Promise<IssueResult> {
  const issued = await issue(config, deps.signingKey);
  await deps.store.put(issued.lookupId, { blob: issued.blob, exp: config.exp, deviceId: null, revoked: false });
  return { issued, link: toLink(issued, deps.linkBase), points: price(config) };
}

export async function handle(deps: Deps, request: Request): Promise<Response> {
  const url = new URL(request.url);
  if (request.method !== "POST") return json(405, { error: "method_not_allowed" });
  let body: unknown;
  try {
    body = await request.json();
  } catch {
    return json(400, { error: "bad_json" });
  }
  if (url.pathname === "/v1/redeem") return redeem(deps, body);
  if (url.pathname === "/v1/issue") {
    // TODO: authenticate the service provider, verify target ownership, charge points before signing.
    return json(501, { error: "not_implemented" });
  }
  return json(404, { error: "not_found" });
}

export { ConfigError, featurePoints };
