<script lang="ts">
  import { onMount } from "svelte";
  import Search from "lucide-svelte/icons/search";
  import Pin from "lucide-svelte/icons/pin";
  import Folder from "lucide-svelte/icons/folder";
  import { api, baseName, type IndexedFile } from "../lib/ipc";
  import { db } from "../lib/data.svelte";
  import { go, fail } from "../lib/ui.svelte";
  import { isOn } from "../lib/modules";
  import { every, fmtClock, fmtWhen, noteTitle } from "../lib/util";

  let now = $state(Date.now());
  let q = $state("");
  let recent = $state<IndexedFile[]>([]);

  onMount(() => {
    const stop = every(1000, () => (now = Date.now()));
    const load = () => api.recentFiles(6).then((r) => (recent = r)).catch(() => {});
    load();
    return stop;
  });

  const upcoming = $derived(db.reminders.filter((r) => !r.done).sort((a, b) => a.due - b.due).slice(0, 5));
  const running = $derived(db.timers.filter((t) => t.state !== "finished"));
  const pinnedNotes = $derived(db.notes.filter((n) => !n.trashed && db.notesMeta.pinned.includes(n.file)));
  const left = (t: (typeof db.timers)[number]) =>
    t.kind === "stopwatch" ? (t.state === "running" ? t.elapsedMs + now - t.startedAt : t.elapsedMs) : t.state === "running" ? t.endAt - now : t.remainingMs;

  function search() {
    try { localStorage.setItem("palette-prefill", q); } catch { /* ignore */ }
    api.showPopup("palette").catch(fail);
    q = "";
  }
  const greeting = $derived(new Date(now).getHours() < 12 ? "Good morning" : new Date(now).getHours() < 18 ? "Good afternoon" : "Good evening");
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>{greeting}</h1>
      <div class="muted">{new Date(now).toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long", year: "numeric" })}</div>
    </div>
    <div class="right row">
      {#if isOn(db.settings.disabledModules, "notes")}<button onclick={() => api.showPopup("quicknote")}>New note</button>{/if}
      {#if isOn(db.settings.disabledModules, "reminders")}
        <button onclick={() => api.showPopup("qreminder")}>New reminder</button>
        <button onclick={() => api.createTimer("", 10).catch(fail)}>10-min timer</button>
      {/if}
    </div>
  </div>

  <div class="searchbox">
    <Search size={17} />
    <input type="text" placeholder="Search contacts, templates, notes, files…   (or press {db.settings.hotkeys.palette} anywhere)" bind:value={q}
      onkeydown={(e) => e.key === "Enter" && search()} oninput={() => { if (q.length === 1) search(); }} />
  </div>

  <div class="grid scroll">
    {#if isOn(db.settings.disabledModules, "reminders")}
    <section class="card">
      <h2>Coming up</h2>
      {#each upcoming as r (r.id)}
        <div class="line"><span class="grow ellipsis">{r.text}</span><span class="small" class:late={r.due < now}>{fmtWhen(r.due, now)}</span></div>
      {:else}<p class="muted">No reminders. Press <kbd>{db.settings.hotkeys.qreminder}</kbd> to add one.</p>{/each}
      <button class="ghost" onclick={() => go("reminders")}>See all reminders</button>
    </section>

    <section class="card">
      <h2>Timers</h2>
      {#each running as t (t.id)}
        <div class="line"><span class="grow ellipsis">{t.label || (t.kind === "stopwatch" ? "Stopwatch" : "Timer")}{t.state === "paused" ? " (paused)" : ""}</span><strong class="mono">{fmtClock(left(t))}</strong></div>
      {:else}<p class="muted">None running.</p>{/each}
      <button class="ghost" onclick={() => go("reminders")}>See timers</button>
    </section>
    {/if}

    {#if isOn(db.settings.disabledModules, "notes")}
    <section class="card">
      <h2>Pinned notes</h2>
      {#each pinnedNotes as n (n.file)}
        <button class="line linkbtn" onclick={() => go("notes", { id: n.file })}><Pin size={13} /><span class="ellipsis">{noteTitle(n.content)}</span></button>
      {:else}<p class="muted">Pin a note in Notes and it shows up here.</p>{/each}
    </section>
    {/if}

    {#if isOn(db.settings.disabledModules, "files")}
    <section class="card">
      <h2>Pinned folders</h2>
      {#each db.pins.folders as f (f)}
        <button class="line linkbtn" onclick={() => api.open(f).catch(fail)} title={f}><Folder size={14} /><span class="ellipsis">{baseName(f) || f}</span></button>
      {:else}<p class="muted">Add folders in Files for one-click access.</p>{/each}
      <button class="ghost" onclick={() => go("files")}>Manage folders</button>
    </section>
    {/if}

    {#if recent.length}
      <section class="card wide">
        <h2>Recently changed files</h2>
        {#each recent as f (f.path)}
          <button class="line linkbtn" onclick={() => api.open(f.path).catch(fail)} title={f.path}>
            <span class="ellipsis grow">{f.name}</span><span class="muted small">{fmtWhen(f.mtime, now)}</span>
          </button>
        {/each}
      </section>
    {/if}
  </div>
</div>

<style>
  .searchbox { display: flex; align-items: center; gap: var(--s-3); padding: 0 var(--s-4); background: var(--panel); border: 1px solid var(--border-strong); border-radius: 12px; color: var(--muted); box-shadow: var(--shadow-card); transition: border-color var(--dur-micro) var(--ease), box-shadow var(--dur-short) var(--ease); }
  .searchbox:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); color: var(--accent); }
  .searchbox input { border: none; box-shadow: none !important; background: transparent; padding: var(--s-3) 0; font-size: var(--t-lg); }
  .grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s-4); align-content: start; }
  .wide { grid-column: 1 / -1; }
  .card { display: flex; flex-direction: column; gap: 4px; }
  .line { display: flex; align-items: center; gap: var(--s-2); padding: var(--s-1) 2px; }
  .linkbtn { width: 100%; justify-content: flex-start; border: none; background: transparent; padding: var(--s-1) var(--s-2); border-radius: var(--s-2); }
  .mono { font-variant-numeric: tabular-nums; }
  .late { color: var(--danger); }
  .card > .ghost { align-self: flex-start; margin-top: 4px; }
</style>
