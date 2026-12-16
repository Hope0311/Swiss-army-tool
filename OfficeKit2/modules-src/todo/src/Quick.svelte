<script lang="ts">
  // The Ctrl+Alt+D pop-up: one box, shows what was understood, Enter adds the task, Esc closes.
  import { onMount, tick } from "svelte";
  import { errMsg } from "../../_shared/data";
  import { describeUnderstood, parseQuickAdd } from "./lib/model";
  import { add } from "./lib/store";

  let text = $state("");
  let remind = $state(false);
  let flash = $state("");
  let error = $state("");
  let box: HTMLInputElement | undefined = $state();
  let busy = false;

  const understood = $derived(parseQuickAdd(text));

  async function save() {
    if (busy || !text.trim()) return;
    busy = true;
    error = "";
    try {
      const t = await add(text, remind);
      if (t) {
        flash = t.due ? `Added: ${t.title} (${describeUnderstood(understood).toLowerCase()})` : `Added: ${t.title}`;
        text = "";
        remind = false;
        setTimeout(() => ok.ui.close().catch(() => {}), 700);
      }
    } catch (e) {
      error = errMsg(e, "Couldn't add the task.");
    } finally {
      busy = false;
    }
  }

  async function shown() {
    flash = "";
    error = "";
    await tick();
    box?.focus();
  }

  onMount(() => {
    ok.ready();
    box?.focus();
    const onVis = () => !document.hidden && shown();
    window.addEventListener("focus", shown);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.removeEventListener("focus", shown);
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

<div class="wrap">
  {#if flash}
    <div class="flash" id="flash">{flash}</div>
  {:else}
    <h3>Add a task</h3>
    <input id="quick-input" bind:this={box} type="text" bind:value={text} placeholder="e.g. “send report fri”" autocomplete="off" onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), save())} />
    <div class="row small">
      {#if text.trim()}
        <span class="badge primary" id="understood">{describeUnderstood(understood)}</span>
        {#if understood.time}<label class="check"><input type="checkbox" bind:checked={remind} /> Remind me</label>{/if}
        <span class="right muted"><kbd>Enter</kbd> adds</span>
      {:else}
        <span class="muted">Dates in plain English are understood. <kbd>Enter</kbd> adds, <kbd>Esc</kbd> closes.</span>
      {/if}
    </div>
    {#if error}<div class="small err">{error}</div>{/if}
  {/if}
</div>

<style>
  .wrap {
    height: 100vh;
    padding: 14px 16px;
    background: var(--ok-panel);
    display: flex;
    flex-direction: column;
    gap: var(--ok-s2);
  }
  h3 {
    margin: 0;
  }
  .flash {
    margin: auto;
    font-size: 15px;
    font-weight: 600;
    color: var(--ok-success);
    text-align: center;
  }
  .err {
    color: var(--ok-danger);
  }
</style>
