<script lang="ts">
  import { errorText, t, taskName } from "../lib/i18n.svelte";
  import type { Preview, TaskResult } from "../lib/types";

  interface Props {
    preview: Preview;
    results: Record<number, TaskResult>;
    current: number | null;
  }
  let { preview, results, current }: Props = $props();

  const done = $derived(Object.keys(results).length);
  const step = $derived(Math.min(done + 1, preview.tasks.length));

  function state(index: number): string {
    return results[index]?.status ?? (index === current ? "running" : "pending");
  }
</script>

<h1>{t("run.title")}</h1>
<p class="muted" aria-live="polite">{t("run.step", { current: step, total: preview.tasks.length })}</p>
<progress max={preview.tasks.length} value={done} style:width="100%" style:margin-block-start="8px"></progress>

<section class="card">
  <ul class="rows">
    {#each preview.tasks as task (task.index)}
      {@const s = state(task.index)}
      {@const result = results[task.index]}
      <li>
        <div class="main">
          <div>{taskName(task.kind)}</div>
          <div class="tech muted">{task.target}</div>
          {#if result?.error}
            <div class="muted">{errorText(result.error.code)}</div>
          {/if}
        </div>
        <span class="badge {s}">{t(`status.${s}`)}</span>
      </li>
    {/each}
  </ul>
</section>
