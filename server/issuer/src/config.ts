// Check configuration model and validation. See spec/check-code-v1.md section 6.

import { checkHost, checkUrl } from "./policy.ts";

export type LocalizedText = Record<string, string>;

export type Task =
  | { kind: "dns"; host: string }
  | { kind: "tcp"; host: string; port: number; count?: number; timeout_ms?: number }
  | { kind: "tls"; host: string; port?: number; sni?: string }
  | { kind: "ping"; host: string; count?: number }
  | { kind: "trace"; host: string; max_hops?: number }
  | { kind: "http"; url: string }
  | { kind: "transfer"; url: string; bytes: number }
  | { kind: "keepalive"; host: string; port: number; duration_s: number };

export type TaskKind = Task["kind"];

export interface Config {
  v: 1;
  id: string;
  iat: number;
  exp: number;
  issuer: { id: string; name: LocalizedText };
  purpose?: LocalizedText;
  report: { email: string; enc_pubkey?: string };
  tasks: Task[];
}

export const LIMITS = {
  payloadBytes: 16384,
  tasks: 32,
  textChars: 200,
  count: 20,
  timeoutMs: [500, 30000] as const,
  maxHops: 64,
  durationS: 600,
  transferBytes: 50 * 1024 * 1024,
};

export class ConfigError extends Error {
  readonly code: string;
  constructor(code: string, message: string) {
    super(message);
    this.code = code;
  }
}

function fail(message: string): never {
  throw new ConfigError("config.invalid", message);
}

function isInt(x: unknown, min: number, max: number): x is number {
  return typeof x === "number" && Number.isInteger(x) && x >= min && x <= max;
}

function checkText(t: unknown, where: string): void {
  if (typeof t !== "object" || t === null || Array.isArray(t)) fail(`${where}: must be an object`);
  const entries = Object.entries(t as Record<string, unknown>);
  if (entries.length === 0) fail(`${where}: needs at least one language`);
  for (const [lang, s] of entries) {
    if (typeof s !== "string" || s.length === 0 || [...s].length > LIMITS.textChars) {
      fail(`${where}.${lang}: must be 1..${LIMITS.textChars} characters`);
    }
  }
}

function policy(where: string, problem: string | null): void {
  if (problem !== null) throw new ConfigError("policy.forbidden_target", `${where}: ${problem}`);
}

function checkTask(t: Task, i: number): void {
  const w = `tasks[${i}]`;
  const opt = (x: unknown, min: number, max: number, name: string) => {
    if (x !== undefined && !isInt(x, min, max)) fail(`${w}.${name}: out of range`);
  };
  switch (t.kind) {
    case "dns":
      policy(w, checkHost(t.host));
      break;
    case "tcp":
      policy(w, checkHost(t.host));
      if (!isInt(t.port, 1, 65535)) fail(`${w}.port: out of range`);
      opt(t.count, 1, LIMITS.count, "count");
      opt(t.timeout_ms, LIMITS.timeoutMs[0], LIMITS.timeoutMs[1], "timeout_ms");
      break;
    case "tls":
      policy(w, checkHost(t.host));
      opt(t.port, 1, 65535, "port");
      if (t.sni !== undefined) policy(w, checkHost(t.sni));
      break;
    case "ping":
      policy(w, checkHost(t.host));
      opt(t.count, 1, LIMITS.count, "count");
      break;
    case "trace":
      policy(w, checkHost(t.host));
      opt(t.max_hops, 1, LIMITS.maxHops, "max_hops");
      break;
    case "http":
      policy(w, checkUrl(t.url));
      break;
    case "transfer":
      policy(w, checkUrl(t.url));
      if (!isInt(t.bytes, 1, LIMITS.transferBytes)) fail(`${w}.bytes: out of range`);
      break;
    case "keepalive":
      policy(w, checkHost(t.host));
      if (!isInt(t.port, 1, 65535)) fail(`${w}.port: out of range`);
      if (!isInt(t.duration_s, 1, LIMITS.durationS)) fail(`${w}.duration_s: out of range`);
      break;
    default:
      // The issuer never signs a kind it does not know. Clients are lenient, the issuer is strict.
      fail(`${w}.kind: unknown kind ${JSON.stringify((t as { kind: unknown }).kind)}`);
  }
}

/** Throws ConfigError when the configuration must not be signed. */
export function validateConfig(c: Config): void {
  if (c.v !== 1) fail("v: must be 1");
  if (typeof c.id !== "string" || c.id.length === 0 || c.id.length > 64) fail("id: 1..64 characters");
  if (!isInt(c.iat, 0, Number.MAX_SAFE_INTEGER) || !isInt(c.exp, 0, Number.MAX_SAFE_INTEGER)) {
    fail("iat/exp: must be unix seconds");
  }
  if (c.exp <= c.iat) fail("exp: must be after iat");
  if (typeof c.issuer?.id !== "string" || c.issuer.id.length === 0 || c.issuer.id.length > 64) {
    fail("issuer.id: 1..64 characters");
  }
  checkText(c.issuer.name, "issuer.name");
  if (c.purpose !== undefined) checkText(c.purpose, "purpose");
  const email = c.report?.email;
  if (typeof email !== "string" || email.length > 254 || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
    fail("report.email: not an email address");
  }
  if (!Array.isArray(c.tasks) || c.tasks.length < 1 || c.tasks.length > LIMITS.tasks) {
    fail(`tasks: 1..${LIMITS.tasks} items`);
  }
  c.tasks.forEach(checkTask);
}
