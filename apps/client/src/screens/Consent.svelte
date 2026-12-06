<script lang="ts">
  import { formatTime, pick, t, taskName } from "../lib/i18n.svelte";
  import type { Preview } from "../lib/types";

  interface Props {
    preview: Preview;
    onagree: () => void;
    oncancel: () => void;
  }
  let { preview, onagree, oncancel }: Props = $props();
</script>

<h1>{t("consent.title")}</h1>

{#if preview.issuer}
  <section class="card stack">
    <div>
      <div class="field-label">{t("consent.requester")}</div>
      <div><strong>{pick(preview.issuer.name)}</strong></div>
    </div>
    {#if preview.purpose}
      <div>
        <div class="field-label">{t("consent.purpose")}</div>
        <div>{pick(preview.purpose)}</div>
      </div>
    {/if}
    {#if preview.expires_at}
      <div>
        <div class="field-label">{t("consent.expires")}</div>
        <div>{formatTime(preview.expires_at)}</div>
      </div>
    {/if}
  </section>
{/if}

<section class="card">
  <div class="field-label">{t("consent.tests")}</div>
  <ul class="rows">
    {#each preview.tasks as task (task.index)}
      <li>
        <div class="main">
          <div>{taskName(task.kind)}</div>
          <div class="tech muted">{task.target}</div>
        </div>
      </li>
    {/each}
  </ul>
</section>

<section class="card stack">
  <div class="field-label">{t("consent.data_title")}</div>
  <ul class="bullets">
    <li>{t("consent.data_results")}</li>
    <li>{t("consent.data_env")}</li>
    <li>{t("consent.data_device")}</li>
    <li>{t("consent.data_none")}</li>
  </ul>
  {#if preview.report_email}
    <div>
      <div class="field-label">{t("consent.recipient")}</div>
      <div class="tech">{preview.report_email}</div>
    </div>
    <p class="muted">{t("consent.recipient_note")}</p>
  {:else}
    <p class="muted">{t("result.local_only")}</p>
  {/if}
</section>

<p class="notice card">{t("consent.safety")}</p>

<div class="stack" style:margin-block-start="16px">
  <button class="primary" type="button" onclick={onagree}>{t("consent.agree")}</button>
  <button type="button" onclick={oncancel}>{t("consent.cancel")}</button>
</div>
