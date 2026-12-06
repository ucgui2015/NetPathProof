<script lang="ts">
  import { errorText, t } from "../lib/i18n.svelte";

  interface Props {
    busy: boolean;
    errorCode: string | null;
    onsubmit: (input: string) => void;
    onbasic: () => void;
  }
  let { busy, errorCode, onsubmit, onbasic }: Props = $props();

  let input = $state("");

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (input.trim() !== "") onsubmit(input.trim());
  }
</script>

<form class="card stack" onsubmit={submit}>
  <div>
    <h2>{t("home.code_title")}</h2>
    <p class="muted">{t("home.code_desc")}</p>
  </div>
  <input
    class="tech"
    dir="ltr"
    bind:value={input}
    placeholder={t("home.code_placeholder")}
    aria-label={t("home.code_title")}
    autocomplete="off"
    autocapitalize="characters"
    spellcheck="false"
  />
  {#if errorCode}
    <p class="error" role="alert">{errorText(errorCode)}</p>
  {/if}
  <button class="primary" type="submit" disabled={busy || input.trim() === ""}>{t("home.code_continue")}</button>
</form>

<section class="card stack">
  <div>
    <h2>{t("home.basic_title")}</h2>
    <p class="muted">{t("home.basic_desc")}</p>
  </div>
  <button type="button" disabled={busy} onclick={onbasic}>{t("home.basic_start")}</button>
</section>
