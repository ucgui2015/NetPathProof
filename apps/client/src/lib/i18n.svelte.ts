// Locale state and message lookup. The catalogs are the same files the Rust core embeds.
// Rules are described in docs/i18n.md.

import index from "../../../../i18n/locales.json";
import type { LocalizedText } from "./types";

type Catalog = Record<string, string>;

const modules = import.meta.glob("../../../../i18n/locales/*.json", { eager: true, import: "default" }) as Record<
  string,
  Catalog
>;

const catalogs: Record<string, Catalog> = {};
for (const [path, catalog] of Object.entries(modules)) {
  catalogs[path.slice(path.lastIndexOf("/") + 1, -".json".length)] = catalog;
}

export const locales = index.locales as Array<{ code: string; name: string; dir: "ltr" | "rtl" }>;
const DEFAULT = index.default;
const STORAGE_KEY = "npp.locale";

/** Maps a list of BCP 47 tags to a supported locale. Mirrors npp_core::i18n::negotiate. */
export function negotiate(preferred: readonly string[]): string {
  for (const raw of preferred) {
    const tag = raw.toLowerCase();
    const parts = tag.split(/[-_]/);
    const lang = parts[0];
    if (lang === "zh") {
      const traditional = parts.includes("hant") || (!parts.includes("hans") && ["tw", "hk", "mo"].some((r) => parts.includes(r)));
      return traditional ? "zh-Hant" : "zh-Hans";
    }
    const exact = locales.find((l) => l.code.toLowerCase() === tag);
    if (exact) return exact.code;
    const byLang = locales.find((l) => l.code.toLowerCase() === lang);
    if (byLang) return byLang.code;
  }
  return DEFAULT;
}

function loadOverride(): string | null {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    return v && locales.some((l) => l.code === v) ? v : null;
  } catch {
    return null;
  }
}

let override = $state<string | null>(loadOverride());

export const i18n = {
  /** The locale in effect. */
  get locale(): string {
    return override ?? negotiate(navigator.languages ?? [navigator.language]);
  },
  get dir(): "ltr" | "rtl" {
    return locales.find((l) => l.code === this.locale)?.dir ?? "ltr";
  },
  /** The user's explicit choice, or null when following the system. */
  get override(): string | null {
    return override;
  },
  set(code: string | null): void {
    override = code;
    try {
      if (code) localStorage.setItem(STORAGE_KEY, code);
      else localStorage.removeItem(STORAGE_KEY);
    } catch {
      // Storage can be unavailable. The choice then lasts for this session only.
    }
  },
};

/** Looks up a message and fills `{name}` placeholders. Falls back to English, then to the key. */
export function t(key: string, params?: Record<string, string | number>): string {
  const message = catalogs[i18n.locale]?.[key] ?? catalogs[DEFAULT]?.[key] ?? key;
  if (!params) return message;
  return message.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name]) : whole));
}

/** Message for an error code. Unknown codes get the generic message. */
export function errorText(code: string): string {
  const key = `error.${code}`;
  return catalogs[i18n.locale]?.[key] ?? catalogs[DEFAULT]?.[key] ?? t("error.unknown");
}

/** Picks from text supplied by a service provider: user's locale, then English, then anything. */
export function pick(text: LocalizedText | null | undefined): string {
  if (!text) return "";
  const loc = i18n.locale;
  return text[loc] ?? text[loc.split("-")[0]!] ?? text[DEFAULT] ?? Object.values(text)[0] ?? "";
}

/** Name of a task kind. Kinds this build does not know get a generic name. */
export function taskName(kind: string): string {
  const key = `task.${kind}`;
  return catalogs[DEFAULT]?.[key] ? t(key) : t("task.unknown");
}

/** Dates use the user's locale but always Latin digits, see docs/i18n.md section 4. */
export function formatTime(unixSeconds: number): string {
  try {
    return new Intl.DateTimeFormat(i18n.locale, {
      dateStyle: "medium",
      timeStyle: "short",
      numberingSystem: "latn",
    }).format(new Date(unixSeconds * 1000));
  } catch {
    return new Date(unixSeconds * 1000).toISOString();
  }
}
