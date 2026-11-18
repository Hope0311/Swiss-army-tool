<script lang="ts">
  import { api, baseName } from "../../lib/ipc";
  import { fail } from "../../lib/ui.svelte";
  let { paths, isFolder = false, note = "" }: { paths: string[]; isFolder?: boolean; note?: string } = $props();
</script>

{#if paths.length}
  <div class="card res">
    <strong>✔ Saved{paths.length > 1 ? ` ${paths.length} files` : ""}</strong>
    {#if note}<span class="muted small">{note}</span>{/if}
    {#each paths.slice(0, 6) as p}
      <div class="row">
        <span class="grow ellipsis" title={p}>{baseName(p)}</span>
        <button onclick={() => api.open(p).catch(fail)}>Open</button>
        <button onclick={() => api.reveal(p).catch(fail)}>Show in folder</button>
      </div>
    {/each}
    {#if paths.length > 6}<span class="muted small">…and {paths.length - 6} more in the same folder.</span>{/if}
  </div>
{/if}

<style>
  .res { display: flex; flex-direction: column; gap: 8px; border-color: var(--ok); }
</style>
