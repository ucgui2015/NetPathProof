// The boundary between the UI and the Rust core.
// Inside Tauri the calls go to src-tauri. In a plain browser a demo backend answers, so the UI can be
// developed and reviewed on any machine without building the native app.

import type { AppInfo, Preview, ProgressEvent, Report, RunRequest } from "./types";

export interface Backend {
  /** True when answers are made up. The UI shows a notice. */
  readonly demo: boolean;
  info(): Promise<AppInfo>;
  /** Decrypts and verifies a check code or link. Rejects with an AppError. */
  inspect(input: string): Promise<Preview>;
  inspectPreset(id: string): Promise<Preview>;
  run(request: RunRequest, locale: string, onProgress: (e: ProgressEvent) => void): Promise<Report>;
  /** Plain-text summary for the mail body, in the given locale. */
  summary(report: Report, preview: Preview, locale: string): Promise<string>;
  /** Saves the report as a JSON file and returns where it went. */
  saveReport(report: Report): Promise<string>;
  openMail(to: string, subject: string, body: string): Promise<void>;
}

function mailto(to: string, subject: string, body: string): string {
  return `mailto:${encodeURIComponent(to)}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
}

async function tauriBackend(): Promise<Backend> {
  const { invoke, Channel } = await import("@tauri-apps/api/core");
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  return {
    demo: false,
    info: () => invoke<AppInfo>("app_info"),
    inspect: (input) => invoke<Preview>("inspect", { input }),
    inspectPreset: (id) => invoke<Preview>("inspect_preset", { id }),
    run: (request, locale, onProgress) => {
      const channel = new Channel<ProgressEvent>();
      channel.onmessage = onProgress;
      return invoke<Report>("run_check", { request, locale, onProgress: channel });
    },
    summary: (report, preview, locale) => invoke<string>("render_summary", { report, preview, locale }),
    saveReport: (report) => invoke<string>("save_report", { report }),
    // TODO(platform): mailto cannot carry an attachment. Desktop should open a draft with the file attached,
    // mobile should use the system share sheet. Until then the summary goes in the body and the file is saved separately.
    openMail: (to, subject, body) => openUrl(mailto(to, subject, body)),
  };
}

async function demoBackend(): Promise<Backend> {
  const demo = await import("./demo");
  return {
    demo: true,
    info: demo.info,
    inspect: demo.inspect,
    inspectPreset: demo.inspectPreset,
    run: demo.run,
    summary: demo.summary,
    saveReport: async (report) => {
      const name = `netpathproof-report-${report.started_at}.json`;
      const url = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2)], { type: "application/json" }));
      const a = document.createElement("a");
      a.href = url;
      a.download = name;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      return name;
    },
    openMail: async (to, subject, body) => {
      window.location.href = mailto(to, subject, body);
    },
  };
}

let cached: Promise<Backend> | null = null;

export function backend(): Promise<Backend> {
  cached ??= "__TAURI_INTERNALS__" in window ? tauriBackend() : demoBackend();
  return cached;
}
