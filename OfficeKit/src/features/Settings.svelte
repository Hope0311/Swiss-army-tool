<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, msg } from "../lib/ipc";
  import { db, saveSettings, loadAll, DEFAULT_HOTKEYS } from "../lib/data.svelte";
  import { ask, toast, fail } from "../lib/ui.svelte";
  import { accelFromEvent } from "../lib/util";
  import { formatDate } from "../lib/templateEngine";
  import { MODULES, isOn } from "../lib/modules";

  function toggleModule(key: string, on: boolean) {
    const set = new Set(db.settings.disabledModules);
    if (on) set.delete(key); else set.add(key);
    db.settings.disabledModules = [...set];
    save();
    api.applyHotkeys($state.snapshot(db.settings.hotkeys), $state.snapshot(db.settings.disabledModules))
      .then((e) => (hotkeyErrors = e)).catch(fail);
  }

  let dataDir = $state("");
  let portable = $state(false);
  let autostart = $state(false);
  let backups = $state<string[]>([]);
  let restoreName = $state("");
  let capturing = $state<string | null>(null);
  let hotkeyErrors = $state<Record<string, string>>({});

  const HOTKEY_MODULE: Record<string, string> = { quicknote: "notes", templates: "templates", qreminder: "reminders" };
  const NAMES: Record<string, string> = {
    palette: "Quick Search", quicknote: "Quick Note", templates: "Reply templates", qreminder: "Quick Reminder",
  };
  const DATE_FORMATS = ["D MMM YYYY", "DD/MM/YYYY", "MM/DD/YYYY", "YYYY-MM-DD", "DD.MM.YYYY"];

  async function refresh() {
    const b = await api.bootstrap();
    dataDir = b.dataDir; portable = b.portable;
    autostart = await api.autostartGet();
    backups = await api.backups();
    restoreName = backups[0] ?? "";
    hotkeyErrors = await api.hotkeyStatus();
  }
  onMount(() => { refresh().catch(fail); });

  const save = () => saveSettings().catch(fail);

  async function setAutostart() {
    try { await api.autostartSet(autostart); toast(autostart ? "OfficeKit will start with Windows." : "Won't start with Windows."); }
    catch (e) { autostart = !autostart; fail(e); }
  }

  async function changeDir() {
    const p = await open({ directory: true, title: "Choose the OfficeKit data folder" });
    if (typeof p !== "string") return;
    try {
      await api.setDataDir(p);
      await loadAll();
      await refresh();
      toast("Data folder changed. Your existing data was copied across.");
    } catch (e) { fail(e); }
  }

  async function backupNow() {
    try { const n = await api.backupNow(); backups = await api.backups(); toast(`Backup saved: ${n}`); } catch (e) { fail(e); }
  }
  async function restore() {
    if (!restoreName) return;
    if (!(await ask(`Replace your current contacts, templates, reminders and settings with the backup “${restoreName}”? Your current data is kept in its own backup first.`, "Restore"))) return;
    try { const n = await api.restoreBackup(restoreName); await loadAll(); await refresh(); toast(`Restored ${n} files.`); } catch (e) { fail(e); }
  }

  // Hotkeys
  async function applyHotkeys(changed?: string, previous?: string) {
    const errs = await api.applyHotkeys($state.snapshot(db.settings.hotkeys), $state.snapshot(db.settings.disabledModules));
    hotkeyErrors = errs;
    if (changed && errs[changed]) {
      toast(errs[changed], { error: true, ms: 9000 });
      if (previous) { db.settings.hotkeys[changed] = previous; hotkeyErrors = await api.applyHotkeys($state.snapshot(db.settings.hotkeys), $state.snapshot(db.settings.disabledModules)); }
    } else if (changed) {
      await save();
      toast(`${NAMES[changed]} is now ${db.settings.hotkeys[changed]}.`);
    }
  }
  function onCapture(e: KeyboardEvent) {
    if (!capturing) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === "Escape") { capturing = null; return; }
    const a = accelFromEvent(e);
    if (!a) return;
    if (!/^(Ctrl|Alt|Shift|Super)\+/.test(a) || a.startsWith("Shift+") && !/Ctrl|Alt|Super/.test(a)) {
      toast("Include Ctrl, Alt or Windows in the shortcut so it doesn't interfere with typing.", { error: true });
      return;
    }
    const action = capturing;
    const prev = db.settings.hotkeys[action];
    capturing = null;
    const clash = Object.entries(db.settings.hotkeys).find(([k, v]) => k !== action && v.toLowerCase() === a.toLowerCase());
    if (clash) { toast(`${a} is already used for ${NAMES[clash[0]]}.`, { error: true }); return; }
    db.settings.hotkeys[action] = a;
    applyHotkeys(action, prev).catch((err) => { db.settings.hotkeys[action] = prev; fail(msg(err)); });
  }
  async function resetHotkey(k: string) {
    const prev = db.settings.hotkeys[k];
    db.settings.hotkeys[k] = DEFAULT_HOTKEYS[k];
    await applyHotkeys(k, prev);
  }
</script>

<svelte:window onkeydown={onCapture} />

<div class="page">
  <div class="page-head"><h1>Settings</h1></div>
  <div class="scroll col" style="gap:14px;padding-right:6px">

    <section class="card col">
      <h2>General</h2>
      <label class="field" style="max-width:260px">Theme
        <select bind:value={db.settings.theme} onchange={save}>
          <option value="system">Follow Windows</option><option value="light">Light</option><option value="dark">Dark</option>
        </select>
      </label>
      <label class="check"><input type="checkbox" bind:checked={db.settings.closeToTray} onchange={save} /> Closing the window keeps OfficeKit running in the tray (so reminders still work)</label>
      <label class="check"><input type="checkbox" bind:checked={autostart} onchange={setAutostart} /> Start with Windows</label>
      <label class="check"><input type="checkbox" bind:checked={db.settings.sound} onchange={save} /> Play a gentle sound for reminders and timers</label>
      <label class="check"><input type="checkbox" bind:checked={db.settings.richCopy} onchange={save} /> Copy templates as rich text (keeps line breaks when pasting into Outlook)</label>
      <label class="field" style="max-width:260px">Date format for templates
        <select bind:value={db.settings.dateFormat} onchange={save}>
          {#each DATE_FORMATS as f}<option value={f}>{formatDate(new Date(), f)}  ({f})</option>{/each}
        </select>
      </label>
    </section>

    <section class="card col">
      <h2>Features</h2>
      <p class="muted small">Switch off what you don't use. A hidden feature is never loaded, so it adds nothing to start-up time. Your data is kept and comes back if you switch it on again.</p>
      {#each MODULES as m (m.key)}
        <label class="check" style:margin-left={m.parent ? "26px" : "0"} style:opacity={m.parent && !isOn(db.settings.disabledModules, m.parent) ? 0.5 : 1}>
          <input type="checkbox" checked={isOn(db.settings.disabledModules, m.key)}
            disabled={!!m.parent && !isOn(db.settings.disabledModules, m.parent)}
            onchange={(e) => toggleModule(m.key, e.currentTarget.checked)} />
          <span><strong>{m.label}</strong> <span class="muted small">— {m.blurb}</span></span>
        </label>
      {/each}
    </section>

    <section class="card col">
      <h2>Shortcuts that work anywhere</h2>
      {#each Object.keys(NAMES).filter((k) => !HOTKEY_MODULE[k] || isOn(db.settings.disabledModules, HOTKEY_MODULE[k])) as k}
        <div class="row">
          <span style="width:170px">{NAMES[k]}</span>
          <button onclick={() => (capturing = k)} class:primary={capturing === k} style="min-width:190px">
            {capturing === k ? "Press the new keys… (Esc cancels)" : db.settings.hotkeys[k]}
          </button>
          <button class="ghost" onclick={() => resetHotkey(k)} disabled={db.settings.hotkeys[k] === DEFAULT_HOTKEYS[k]}>Reset</button>
          {#if hotkeyErrors[k]}<span class="small" style="color:var(--danger)">{hotkeyErrors[k]}</span>{/if}
        </div>
      {/each}
      <p class="muted small">Click a shortcut, then press the keys you want. If another program already owns them, you'll be told and the old shortcut stays.</p>
    </section>

    <section class="card col">
      <h2>Your data</h2>
      <p class="muted small">Plain JSON and Markdown files you can see, copy and back up yourself.</p>
      <div class="row"><input type="text" class="grow" readonly value={dataDir} />
        <button onclick={() => api.open(dataDir).catch(fail)}>Open folder</button>
        <button onclick={changeDir} disabled={portable}>Change…</button></div>
      {#if portable}<p class="small muted">Portable mode: using the “OfficeKit-data” folder next to the program.</p>{/if}
      <div class="row wrap">
        <button onclick={backupNow}>Back up now</button>
        <span class="muted small">A backup is also made automatically each day (last 7 kept).</span>
      </div>
      <div class="row">
        <select bind:value={restoreName} style="max-width:300px">
          {#each backups as b}<option value={b}>{b}</option>{:else}<option value="">No backups yet</option>{/each}
        </select>
        <button onclick={restore} disabled={!restoreName}>Restore from backup…</button>
      </div>
    </section>

    <section class="card col">
      <h2>Default output folders</h2>
      <p class="muted small">Leave empty to save next to the original file.</p>
      {#each [["PDF tools", "pdf"], ["Image converter", "image"], ["Image black & white", "binarize"]] as [label, key]}
        <div class="row">
          <span style="width:140px">{label}</span>
          <input type="text" class="grow" readonly value={(db.settings as any)[key].toFolder || "Next to the original"} />
          <button onclick={async () => { const p = await open({ directory: true }); if (typeof p === "string") { (db.settings as any)[key].toFolder = p; save(); } }}>Choose…</button>
          <button class="ghost" disabled={!(db.settings as any)[key].toFolder} onclick={() => { (db.settings as any)[key].toFolder = ""; save(); }}>Clear</button>
        </div>
      {/each}
    </section>

    <section class="card col">
      <h2>About</h2>
      <p class="muted small">OfficeKit works completely offline — it never connects to the internet, and has no analytics or updater.</p>
    </section>
  </div>
</div>
