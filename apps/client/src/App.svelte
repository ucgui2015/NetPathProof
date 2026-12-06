<script lang="ts">
  import { backend } from "./lib/backend";
  import { i18n, t } from "./lib/i18n.svelte";
  import { isAppError } from "./lib/types";
  import type { AppInfo, Preview, Report, RunRequest, TaskResult } from "./lib/types";
  import Consent from "./screens/Consent.svelte";
  import Home from "./screens/Home.svelte";
  import Result from "./screens/Result.svelte";
  import Running from "./screens/Running.svelte";
  import Settings from "./screens/Settings.svelte";

  type Screen = "home" | "consent" | "running" | "result" | "settings";

  let screen = $state<Screen>("home");

  // Every screen starts at the top. Without this the result opens scrolled to where the consent button was.
  $effect(() => {
    void screen;
    window.scrollTo(0, 0);
  });
  let busy = $state(false);
  let errorCode = $state<string | null>(null);
  let preview = $state<Preview | null>(null);
  let request = $state<RunRequest | null>(null);
  let results = $state<Record<number, TaskResult>>({});
  let current = $state<number | null>(null);
  let report = $state<Report | null>(null);
  let info = $state<AppInfo | null>(null);
  let demo = $state(false);

  backend().then(async (b) => {
    demo = b.demo;
    info = await b.info();
  });

  // The document follows the locale, so the whole page flips for right-to-left languages.
  $effect(() => {
    document.documentElement.lang = i18n.locale;
    document.documentElement.dir = i18n.dir;
  });

  async function load(next: RunRequest) {
    busy = true;
    errorCode = null;
    try {
      const b = await backend();
      preview = "preset" in next ? await b.inspectPreset(next.preset) : await b.inspect(next.input);
      request = next;
      screen = "consent";
    } catch (e) {
      errorCode = isAppError(e) ? e.code : "unknown";
    } finally {
      busy = false;
    }
  }

  async function start() {
    if (!request || !preview) return;
    results = {};
    current = null;
    screen = "running";
    try {
      const b = await backend();
      report = await b.run(request, i18n.locale, (e) => {
        if (e.type === "task_started") current = e.index;
        else results[e.result.index] = e.result;
      });
      screen = "result";
    } catch (e) {
      errorCode = isAppError(e) ? e.code : "unknown";
      screen = "home";
    }
  }

  function home() {
    screen = "home";
    preview = null;
    request = null;
    report = null;
    errorCode = null;
  }
</script>

<header class="topbar">
  {#if screen === "home"}
    <div>
      <h1>{t("app.name")}</h1>
      <p class="muted">{t("app.tagline")}</p>
    </div>
    <button class="link" type="button" onclick={() => (screen = "settings")}>{t("nav.settings")}</button>
  {:else if screen === "settings" || screen === "consent"}
    <button class="link" type="button" onclick={home}><span class="mirror" aria-hidden="true">←</span> {t("nav.back")}</button>
  {/if}
</header>

{#if demo}
  <p class="notice" role="note" lang="en" dir="ltr">Demo data. No real check runs in the browser preview.</p>
{/if}

<main>
  {#if screen === "home"}
    <Home {busy} {errorCode} onsubmit={(input) => load({ input })} onbasic={() => load({ preset: "global-basic" })} />
  {:else if screen === "consent" && preview}
    <Consent {preview} onagree={start} oncancel={home} />
  {:else if screen === "running" && preview}
    <Running {preview} {results} {current} />
  {:else if screen === "result" && preview && report}
    <Result {preview} {report} ondone={home} />
  {:else if screen === "settings"}
    <Settings {info} />
  {/if}
</main>
