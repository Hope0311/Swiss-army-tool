<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "../lib/ipc";
  import { db, DEFAULT_HOTKEYS } from "../lib/data.svelte";
  import { fail } from "../lib/ui.svelte";

  let { ondone }: { ondone: () => void } = $props();
  let dir = $state("");
  let portable = $state(false);
  let autostart = $state(true);
  let busy = $state(false);

  $effect(() => { api.bootstrap().then((b) => { dir = b.dataDir; portable = b.portable; }); });

  async function pick() {
    const p = await open({ directory: true, title: "Choose where OfficeKit keeps your data" });
    if (typeof p === "string") dir = p;
  }
  async function start() {
    busy = true;
    try {
      const b = await api.bootstrap();
      if (dir && dir !== b.dataDir) await api.setDataDir(dir);
      await api.autostartSet(autostart).catch(() => {});
      await api.completeFirstRun();
      ondone();
    } catch (e) { fail(e); busy = false; }
  }
  const names: Record<string, string> = { palette: "Search everything", quicknote: "Quick note", templates: "Reply templates", qreminder: "Quick reminder" };
</script>

<div class="wrap">
  <div class="card box">
    <h1>Welcome to OfficeKit</h1>
    <p class="muted">Everything stays on this computer. Two quick choices, then you're done.</p>

    <section>
      <h3>Where should your data live?</h3>
      <p class="muted small">Plain files you can see and back up.{portable ? " (Portable mode: using the OfficeKit-data folder next to the program.)" : ""}</p>
      <div class="row">
        <input class="grow" type="text" value={dir} readonly />
        <button onclick={pick} disabled={portable}>Change…</button>
      </div>
    </section>

    <label class="check"><input type="checkbox" bind:checked={autostart} /> Start OfficeKit with Windows (quietly, in the tray)</label>

    <section>
      <h3>Shortcuts that work anywhere</h3>
      <div class="keys">
        {#each Object.entries(DEFAULT_HOTKEYS) as [k, v]}
          <span>{names[k]}</span><kbd>{db.settings.hotkeys[k] ?? v}</kbd>
        {/each}
      </div>
      <p class="muted small">You can change these later in Settings.</p>
    </section>

    <button class="primary" onclick={start} disabled={busy}>Get started</button>
  </div>
</div>

<style>
  .wrap { height: 100%; display: grid; place-items: center; padding: 20px; }
  .box { width: min(560px, 100%); display: flex; flex-direction: column; gap: 18px; padding: 28px; }
  section { display: flex; flex-direction: column; gap: 8px; }
  .keys { display: grid; grid-template-columns: 1fr auto; gap: 6px 16px; align-items: center; }
</style>
