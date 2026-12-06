// Data shapes shared with the Rust core. Field names follow spec/report-v1.md and spec/check-code-v1.md.

export type LocalizedText = Record<string, string>;

export type TaskStatus = "ok" | "failed" | "unsupported" | "skipped";

export interface TaskPreview {
  index: number;
  kind: string;
  target: string;
}

/** What the user sees before agreeing. Everything here comes from the signed configuration. */
export interface Preview {
  config_id: string | null;
  preset_id: string | null;
  issuer: { id: string; name: LocalizedText } | null;
  purpose: LocalizedText | null;
  title: LocalizedText | null;
  report_email: string | null;
  /** Unix seconds. */
  expires_at: number | null;
  tasks: TaskPreview[];
}

export interface TaskError {
  code: string;
  detail?: string;
}

export interface TaskResult {
  index: number;
  kind: string;
  target: string;
  status: TaskStatus;
  error?: TaskError;
  started_at: number;
  duration_ms: number;
  data?: Record<string, unknown>;
}

export interface Report {
  v: 1;
  config_id: string | null;
  preset_id: string | null;
  issuer_id: string | null;
  started_at: number;
  finished_at: number;
  client: {
    app: string;
    app_version: string;
    core_version: string;
    platform: string;
    os_version: string | null;
    locale: string;
  };
  environment: {
    network_type: "wifi" | "cellular" | "ethernet" | "other" | "unknown";
    carrier: string | null;
    proxy: "none" | "system_proxy" | "vpn" | "unknown";
    /** Why `proxy` has its value. Signal names only, never an address. */
    proxy_signals?: string[];
    public_ip: string | null;
  };
  results: TaskResult[];
}

export type ProgressEvent =
  | { type: "task_started"; index: number }
  | { type: "task_finished"; result: TaskResult };

export type RunRequest = { input: string } | { preset: string };

export interface AppInfo {
  app_version: string;
  core_version: string;
  platform: string;
}

/** Errors cross the boundary as a stable code. The UI turns the code into a sentence. */
export interface AppError {
  code: string;
  detail?: string;
}

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && typeof (e as AppError).code === "string";
}
