<script lang="ts">
  import { toasts, confirmState, answer } from "../lib/ui.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast" class:error={t.error}>
      <span>{t.text}</span>
      {#if t.action}<button onclick={() => { t.action?.run(); toasts.splice(toasts.indexOf(t), 1); }}>{t.action.label}</button>{/if}
    </div>
  {/each}
</div>

{#if confirmState.open}
  <div class="modal-back" role="presentation">
    <div class="modal" role="alertdialog" aria-modal="true" tabindex="-1"
      onkeydown={(e) => { if (e.key === "Escape") answer(false); if (e.key === "Enter") answer(true); }}>
      <p>{confirmState.text}</p>
      <div class="row" style="justify-content:flex-end">
        <button onclick={() => answer(false)}>Cancel</button>
        <!-- svelte-ignore a11y_autofocus -->
        <button class="primary" autofocus onclick={() => answer(true)}>{confirmState.ok}</button>
      </div>
    </div>
  </div>
{/if}
