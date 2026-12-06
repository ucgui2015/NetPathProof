<script lang="ts">
  import { i18n, locales, t } from "../lib/i18n.svelte";
  import type { AppInfo } from "../lib/types";

  interface Props {
    info: AppInfo | null;
  }
  let { info }: Props = $props();

  function change(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    i18n.set(value === "" ? null : value);
  }
</script>

<h1>{t("settings.title")}</h1>

<section class="card stack">
  <label class="field-label" for="language">{t("settings.language")}</label>
  <select id="language" value={i18n.override ?? ""} onchange={change}>
    <option value="">{t("settings.language_auto")}</option>
    {#each locales as l (l.code)}
      <!-- Each language is shown in its own name so it can be found from any locale. -->
      <option value={l.code} lang={l.code}>{l.name}</option>
    {/each}
  </select>
</section>

<section class="card stack">
  <h2>{t("settings.about")}</h2>
  <p>{t("settings.open_source")}</p>
  <p>{t("settings.privacy")}</p>
  {#if info}
    <p class="muted">
      {t("settings.version")}: <span class="tech">{info.app_version} · core {info.core_version} · {info.platform}</span>
    </p>
  {/if}
</section>
