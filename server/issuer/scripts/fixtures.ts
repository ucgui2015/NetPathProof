// Shared fixtures for tests and vector generation.
// The seed below is PUBLIC. It exists so that every implementation can reproduce the same bytes.
// Production builds must never trust the matching public key.

import { fromHex } from "../src/bytes.ts";
import type { Config } from "../src/config.ts";

export const TEST_SEED = fromHex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");

export const TEST_CODE_BYTES = fromHex("00443214c74254b635cf");

export const SAMPLE_CONFIG: Config = {
  v: 1,
  id: "c_3f9a1c0e7b2d4a68",
  iat: 1796550000,
  exp: 4102444800, // 2100-01-01, so the vector does not expire
  issuer: {
    id: "sp_demo",
    name: { en: "Example Games", "zh-Hans": "示例游戏", ru: "Пример Геймс", ar: "ألعاب المثال" },
  },
  purpose: {
    en: "Diagnose connection problems with our game servers.",
    "zh-Hans": "排查与游戏服务器的连接问题。",
  },
  report: { email: "netops@example.com" },
  tasks: [
    { kind: "dns", host: "example.com" },
    { kind: "tcp", host: "example.com", port: 443, count: 3 },
    { kind: "tls", host: "example.com" },
    { kind: "trace", host: "example.com" },
  ],
};

export const EXPIRED_CONFIG: Config = { ...SAMPLE_CONFIG, id: "c_expired000000000", iat: 1700000000, exp: 1700003600 };

/** Hosts and whether the target policy allows them. Both implementations must agree. */
export const POLICY_CASES: Array<{ host: string; allowed: boolean }> = [
  { host: "example.com", allowed: true },
  { host: "game.example.co.jp", allowed: true },
  { host: "xn--80ak6aa92e.com", allowed: true },
  { host: "8.8.8.8", allowed: true },
  { host: "203.0.113.10", allowed: true },
  { host: "2001:4860:4860::8888", allowed: true },
  { host: "[2001:4860:4860::8888]", allowed: true },
  { host: "localhost", allowed: false },
  { host: "printer.local", allowed: false },
  { host: "db.internal", allowed: false },
  { host: "nas.lan", allowed: false },
  { host: "intranet", allowed: false },
  { host: "127.0.0.1", allowed: false },
  { host: "0.0.0.0", allowed: false },
  { host: "10.1.2.3", allowed: false },
  { host: "172.16.0.1", allowed: false },
  { host: "172.31.255.255", allowed: false },
  { host: "172.32.0.1", allowed: true },
  { host: "192.168.1.1", allowed: false },
  { host: "169.254.169.254", allowed: false },
  { host: "100.64.0.1", allowed: false },
  { host: "100.127.255.255", allowed: false },
  { host: "100.128.0.1", allowed: true },
  { host: "224.0.0.1", allowed: false },
  { host: "255.255.255.255", allowed: false },
  { host: "::1", allowed: false },
  { host: "::", allowed: false },
  { host: "fe80::1", allowed: false },
  { host: "fd00::1", allowed: false },
  { host: "fc00::1", allowed: false },
  { host: "ff02::1", allowed: false },
  { host: "::ffff:10.0.0.1", allowed: false },
  { host: "::ffff:8.8.8.8", allowed: true },
  { host: "64:ff9b::a00:1", allowed: false },
  { host: "2130706433", allowed: false },
  { host: "10.1", allowed: false },
  { host: "0x7f000001", allowed: false },
  { host: "010.1.2.3", allowed: false },
  { host: "08.8.8.8", allowed: false },
  { host: "example.com.", allowed: true },
  { host: "EXAMPLE.COM", allowed: true },
  { host: "-bad.example.com", allowed: false },
  { host: "bad..example.com", allowed: false },
  { host: "exa mple.com", allowed: false },
  { host: "fe80::1%eth0", allowed: false },
  { host: "::2", allowed: false },
  { host: "1::2::3", allowed: false },
  { host: "", allowed: false },
];
