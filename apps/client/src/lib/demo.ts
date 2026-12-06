// Demo backend for browser development. Nothing here touches the network, and no check is real.
// The behaviour mirrors the Rust core closely enough to exercise every screen and every state.

import { errorText, pick, t, taskName } from "./i18n.svelte";
import type { AppError, AppInfo, Preview, ProgressEvent, Report, RunRequest, TaskResult } from "./types";

const DEMO_CODE = "0123456789ABCDEF";

const DEMO_PREVIEW: Preview = {
  config_id: "c_3f9a1c0e7b2d4a68",
  preset_id: null,
  issuer: {
    id: "sp_demo",
    name: {
      en: "Example Games",
      "zh-Hans": "示例游戏",
      "zh-Hant": "範例遊戲",
      ja: "サンプルゲームズ",
      ru: "Пример Геймс",
      fa: "بازی‌های نمونه",
      ar: "ألعاب المثال",
      tr: "Örnek Oyunlar",
    },
  },
  purpose: {
    en: "Diagnose connection problems with our game servers.",
    "zh-Hans": "排查与游戏服务器的连接问题。",
    "zh-Hant": "排查與遊戲伺服器的連線問題。",
    ja: "ゲームサーバーとの接続問題を調査します。",
    ru: "Диагностика проблем с подключением к нашим игровым серверам.",
    fa: "عیب‌یابی مشکلات اتصال به سرورهای بازی ما.",
    ar: "تشخيص مشكلات الاتصال بخوادم ألعابنا.",
    tr: "Oyun sunucularımıza bağlantı sorunlarını teşhis etmek.",
  },
  title: null,
  report_email: "netops@example.com",
  expires_at: Math.floor(Date.now() / 1000) + 7 * 24 * 3600,
  tasks: [
    { index: 0, kind: "dns", target: "game.example.com" },
    { index: 1, kind: "tcp", target: "game.example.com:443" },
    { index: 2, kind: "tcp", target: "203.0.113.10:7001" },
    { index: 3, kind: "tls", target: "game.example.com:443" },
    { index: 4, kind: "trace", target: "game.example.com" },
  ],
};

const PRESET_PREVIEW: Preview = {
  config_id: null,
  preset_id: "global-basic",
  issuer: null,
  purpose: null,
  title: {
    en: "Common services",
    "zh-Hans": "常用服务",
    "zh-Hant": "常用服務",
    ja: "よく使われるサービス",
    ru: "Популярные сервисы",
    fa: "سرویس‌های رایج",
    ar: "الخدمات الشائعة",
    tr: "Yaygın hizmetler",
  },
  report_email: null,
  expires_at: null,
  tasks: ["www.cloudflare.com", "www.apple.com", "www.wikipedia.org"].flatMap((host, i) => [
    { index: i * 2, kind: "dns", target: host },
    { index: i * 2 + 1, kind: "tcp", target: `${host}:443` },
  ]),
};

function normalize(input: string): string | null {
  const hash = input.indexOf("#");
  const code = (hash >= 0 ? input.slice(hash + 1) : input)
    .replace(/[\s-]/g, "")
    .toUpperCase()
    .replace(/O/g, "0")
    .replace(/[IL]/g, "1");
  return /^[0-9A-HJKMNP-TV-Z]{16}$/.test(code) ? code : null;
}

// Set by a code ending in V, so the "measured through a VPN" state can be reviewed in the browser.
let demoVpn = false;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function info(): Promise<AppInfo> {
  return { app_version: "0.1.0", core_version: "demo", platform: "browser" };
}

export async function inspect(input: string): Promise<Preview> {
  await sleep(200);
  const code = normalize(input);
  if (code === null) throw { code: "code.invalid_format" } satisfies AppError;
  // Codes ending in a few fixed characters trigger the error states, so every message can be reviewed.
  const outcomes: Record<string, string> = { Z: "code.expired", Y: "code.bad_signature", X: "code.platform_unavailable" };
  const forced = outcomes[code.slice(-1)];
  if (forced) throw { code: forced } satisfies AppError;
  demoVpn = code.endsWith("V");
  if (code !== DEMO_CODE && !demoVpn && !input.includes("#")) throw { code: "code.decrypt_failed" } satisfies AppError;
  return structuredClone(DEMO_PREVIEW);
}

export async function inspectPreset(_id: string): Promise<Preview> {
  return structuredClone(PRESET_PREVIEW);
}

function fakeResult(kind: string, target: string, index: number, startedAt: number): TaskResult {
  const base = { index, kind, target, started_at: startedAt };
  if (kind === "dns") {
    return { ...base, status: "ok", duration_ms: 23, data: { addresses: ["203.0.113.10", "2001:db8::10"] } };
  }
  if (kind === "tcp" && target.endsWith(":7001")) {
    return {
      ...base,
      status: "failed",
      error: { code: "tcp.timeout" },
      duration_ms: 5003,
      data: { sent: 1, succeeded: 0, rtt_min_ms: null, rtt_avg_ms: null, rtt_max_ms: null, attempts: [] },
    };
  }
  if (kind === "tcp") {
    return {
      ...base,
      status: "ok",
      duration_ms: 141,
      data: { sent: 3, succeeded: 3, rtt_min_ms: 41.2, rtt_avg_ms: 44.0, rtt_max_ms: 48.9, attempts: [] },
    };
  }
  return { ...base, status: "unsupported", error: { code: "task.not_implemented" }, duration_ms: 0 };
}

export async function run(request: RunRequest, locale: string, onProgress: (e: ProgressEvent) => void): Promise<Report> {
  const preview = "preset" in request ? PRESET_PREVIEW : DEMO_PREVIEW;
  const vpn = demoVpn && !("preset" in request);
  const startedAt = Date.now();
  const results: TaskResult[] = [];
  for (const task of preview.tasks) {
    onProgress({ type: "task_started", index: task.index });
    await sleep(task.kind === "tcp" ? 700 : 350);
    const result = fakeResult(task.kind, task.target, task.index, Date.now());
    if (vpn && task.kind === "dns") result.data = { addresses: ["198.18.0.12"] };
    results.push(result);
    onProgress({ type: "task_finished", result });
  }
  return {
    v: 1,
    config_id: preview.config_id,
    preset_id: preview.preset_id,
    issuer_id: preview.issuer?.id ?? null,
    started_at: startedAt,
    finished_at: Date.now(),
    client: { app: "npp-client", app_version: "0.1.0", core_version: "demo", platform: "unknown", os_version: null, locale },
    environment: {
      network_type: "unknown",
      carrier: null,
      proxy: vpn ? "vpn" : "unknown",
      proxy_signals: vpn ? ["placeholder_address"] : [],
      public_ip: null,
    },
    results,
  };
}

/** Same layout as npp_core::summary::render. */
export async function summary(report: Report, preview: Preview, _locale: string): Promise<string> {
  const lines = [t("summary.heading"), ""];
  if (report.config_id) lines.push(`${t("summary.config")}: ${report.config_id}`);
  if (preview.issuer) lines.push(`${t("summary.requester")}: ${pick(preview.issuer.name)}`);
  lines.push(`${t("summary.time")}: ${new Date(report.started_at).toISOString().slice(0, 19).replace("T", " ")}`);
  lines.push(`${t("env.platform")}: ${report.client.platform} ${report.client.os_version ?? ""}`.trimEnd());
  lines.push(`${t("env.network_type")}: ${t(`env.${report.environment.network_type}`)}`);
  lines.push(`${t("env.proxy")}: ${t(`env.${report.environment.proxy}`)}`);
  if (report.environment.proxy === "vpn") lines.push("", t("result.proxy_vpn_note"));
  if (report.environment.proxy === "system_proxy") lines.push("", t("result.proxy_system_note"));
  lines.push("", `${t("summary.results")}:`);
  for (const r of report.results) {
    const problem = r.error ? ` (${errorText(r.error.code)})` : "";
    lines.push(`- ${taskName(r.kind)} ${r.target}: ${t(`status.${r.status}`)}${problem}`);
  }
  lines.push("", t("summary.attachment"));
  return lines.join("\n");
}
