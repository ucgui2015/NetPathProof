<script lang="ts">
  import { backend } from "../lib/backend";
  import { errorText, i18n, t, taskName } from "../lib/i18n.svelte";
  import type { Preview, Report, TaskResult } from "../lib/types";

  interface Props {
    preview: Preview;
    report: Report;
    ondone: () => void;
  }
  let { preview, report, ondone }: Props = $props();

  const ok = $derived(report.results.filter((r) => r.status === "ok").length);
  const failed = $derived(report.results.filter((r) => r.status === "failed").length);
  const other = $derived(report.results.length - ok - failed);
  // Observed read-only. "vpn" means the probes measured the tunnel, so "no problems" would mislead.
  const proxy = $derived(report.environment.proxy);

  let copied = $state(false);
  let savedTo = $state<string | null>(null);
  let actionError = $state(false);

  function detail(r: TaskResult): string | null {
    const d = r.data;
    if (!d) return null;
    if (r.kind === "dns" && Array.isArray(d.addresses)) return (d.addresses as string[]).join(", ");
    if (r.kind === "tcp" && typeof d.rtt_avg_ms === "number") return `${d.succeeded}/${d.sent} · ${d.rtt_avg_ms.toFixed(1)} ms`;
    if (r.kind === "tcp") return `${d.succeeded}/${d.sent}`;
    return null;
  }

  async function act(fn: () => Promise<void>) {
    actionError = false;
    try {
      await fn();
    } catch {
      actionError = true;
    }
  }

  const summaryText = async () => (await backend()).summary(report, preview, i18n.locale);

  const send = () =>
    act(async () => {
      const b = await backend();
      await b.openMail(preview.report_email!, `${t("summary.heading")} ${report.config_id ?? ""}`.trim(), await summaryText());
    });

  const save = () =>
    act(async () => {
      savedTo = await (await backend()).saveReport(report);
    });

  const copy = () =>
    act(async () => {
      await navigator.clipboard.writeText(await summaryText());
      copied = true;
      setTimeout(() => (copied = false), 2000);
    });
</script>

<h1>{t("result.title")}</h1>

<section class="card stack">
  {#if failed > 0}
    <h2 class="badge failed" style:font-size="1.1rem">{t("result.has_problems")}</h2>
  {:else if proxy === "vpn"}
    <h2 class="badge" style:font-size="1.1rem" style:white-space="normal">{t("result.proxy_headline")}</h2>
  {:else}
    <h2 class="badge ok" style:font-size="1.1rem">{t("result.all_ok")}</h2>
  {/if}
  <p class="muted">{t("result.counts", { ok, failed, other })}</p>
  {#if proxy === "vpn"}
    <p class="notice" role="status">{t("result.proxy_vpn_note")}</p>
  {:else if proxy === "system_proxy"}
    <p class="muted">{t("result.proxy_system_note")}</p>
  {/if}
</section>

<section class="card">
  <ul class="rows">
    {#each report.results as r (r.index)}
      <li>
        <div class="main">
          <div>{taskName(r.kind)}</div>
          <div class="tech muted">{r.target}</div>
          {#if r.error}
            <div class="muted">{errorText(r.error.code)}</div>
          {:else if detail(r)}
            <div class="tech muted">{detail(r)}</div>
          {/if}
        </div>
        <span class="badge {r.status}">{t(`status.${r.status}`)}</span>
      </li>
    {/each}
  </ul>
</section>

<section class="card stack">
  {#if preview.report_email}
    <button class="primary" type="button" onclick={send}>{t("result.send_email")}</button>
    <p class="muted">{t("result.send_note")}</p>
    <div>
      <div class="field-label">{t("consent.recipient")}</div>
      <div class="tech">{preview.report_email}</div>
    </div>
  {:else}
    <p class="muted">{t("result.local_only")}</p>
  {/if}
  <button type="button" onclick={save}>{t("result.export")}</button>
  {#if savedTo}
    <p class="tech muted">{savedTo}</p>
  {/if}
  <button type="button" onclick={copy}>{copied ? t("result.copied") : t("result.copy")}</button>
  {#if actionError}
    <p class="error" role="alert">{t("error.unknown")}</p>
  {/if}
</section>

<div style:margin-block-start="16px">
  <button type="button" onclick={ondone}>{t("result.done")}</button>
</div>
