<script lang="ts">
  // The Ctrl+Alt+R pop-up: one box, a live preview, Enter saves, Esc closes (OfficeKit closes pop-ups on Esc itself).
  import { onMount, tick } from "svelte";
  import ReminderInput from "./ReminderInput.svelte";

  let flash = $state("");
  let input: ReminderInput | undefined = $state();

  function saved(message: string) {
    flash = message;
    ok.broadcast("reminders.changed", {}).catch(() => {});
    setTimeout(() => ok.ui.close().catch(() => {}), 700);
  }

  /** The pop-up window is reused, so every time it appears: a clean box with the cursor in it. */
  async function shown() {
    flash = "";
    await tick();
    input?.focus();
  }

  onMount(() => {
    ok.ready();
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
    <h3 class="head">New reminder</h3>
    <ReminderInput bind:this={input} compact onsaved={saved} />
  {/if}
</div>

<style>
  .wrap {
    height: 100vh;
    background: var(--ok-panel);
    display: flex;
    flex-direction: column;
  }
  .head {
    padding: 14px 16px 0;
    margin: 0;
  }
  .flash {
    margin: auto;
    font-size: 16px;
    font-weight: 600;
    color: var(--ok-success);
  }
</style>
