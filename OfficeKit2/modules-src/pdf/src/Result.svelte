<script lang="ts">
  import { outputFolder } from "../../_shared/output";
  let { names, note = "", inFolder = false }: { names: string[]; note?: string; inFolder?: boolean } = $props();
</script>

{#if names.length}
  <div class="done-box">
    <strong>✔ Saved{names.length > 1 ? ` ${names.length} files` : ""}{inFolder && $outputFolder ? ` in the folder “${$outputFolder.name}”` : ""}</strong>
    {#if note}<span class="muted small">{note}</span>{/if}
    {#each names.slice(0, 6) as n}<div class="ellipsis small" title={n}>{n}</div>{/each}
    {#if names.length > 6}<span class="muted small">…and {names.length - 6} more.</span>{/if}
  </div>
{/if}
