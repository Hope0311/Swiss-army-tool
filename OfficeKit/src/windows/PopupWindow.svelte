<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { db, loadAll, startSync } from "../lib/data.svelte";
  import { applyTheme } from "../lib/util";
  import type { PopupMode } from "../lib/ipc";
  import Overlays from "../components/Overlays.svelte";
  import QuickNote from "../features/popups/QuickNote.svelte";
  import TemplatePicker from "../features/popups/TemplatePicker.svelte";
  import QuickReminder from "../features/popups/QuickReminder.svelte";
  import Palette from "../features/popups/Palette.svelte";

  let mode = $state<PopupMode | "">("");
  let nonce = $state(0);

  $effect(() => applyTheme(db.settings.theme));

  onMount(() => {
    let un: (() => void) | undefined;
    (async () => {
      await loadAll();
      await startSync();
      un = await listen<PopupMode>("popup-mode", (e) => {
        mode = e.payload;
        nonce++;
      });
    })();
    return () => un?.();
  });
</script>

<div class="frame">
  {#key nonce}
    {#if mode === "quicknote"}<QuickNote />
    {:else if mode === "templates"}<TemplatePicker />
    {:else if mode === "qreminder"}<QuickReminder />
    {:else if mode === "palette"}<Palette />{/if}
  {/key}
</div>
<Overlays />

<style>
  .frame { height: 100%; background: var(--panel); border: 1px solid var(--border); border-radius: 12px; overflow: hidden; display: flex; flex-direction: column; }
</style>
