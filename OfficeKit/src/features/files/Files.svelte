<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import FolderPlus from "lucide-svelte/icons/folder-plus";
  import RefreshCw from "lucide-svelte/icons/refresh-cw";
  import X from "lucide-svelte/icons/x";
  import FolderOpen from "lucide-svelte/icons/folder-open";
  import Undo2 from "lucide-svelte/icons/undo-2";
  import { listen } from "@tauri-apps/api/event";
  import { api, baseName, type IndexedFile } from "../../lib/ipc";
  import { db, savePins } from "../../lib/data.svelte";
  import { nav, toast, fail } from "../../lib/ui.svelte";
  import { fmtWhen, highlight } from "../../lib/util";
  import Tidy from "./Tidy.svelte";
  import Rename from "./Rename.svelte";

  let tab = $state<"find" | "tidy" | "rename">((["find", "tidy", "rename"] as const).find((t) => t === nav.params.id) ?? "find");
  let q = $state("");
  let sel = $state(0);
  let hits = $state<IndexedFile[]>([]);
  let recent = $state<IndexedFile[]>([]);
  let status = $state({ count: 0, indexing: false });
  let undoLabel = $state<string | null>(null);
  let inputEl: HTMLInputElement | undefined = $state();

  async function refreshStatus() {
    status = await api.indexStatus();
    recent = await api.recentFiles(15);
    undoLabel = await api.undoPeek();
  }
  async function runSearch() {
    hits = q.trim() ? await api.searchFiles(q.trim(), 50) : [];
    sel = 0;
  }
  let t: ReturnType<typeof setTimeout> | undefined;
  $effect(() => { void q; clearTimeout(t); t = setTimeout(() => runSearch().catch(() => {}), 80); });

  onMount(() => {
    refreshStatus().catch(() => {});
    inputEl?.focus();
    let un: (() => void) | undefined;
    listen("index-updated", () => { refreshStatus(); runSearch(); }).then((f) => (un = f));
    return () => un?.();
  });

  async function addFolder() {
    const p = await open({ directory: true, title: "Pin a folder" });
    if (typeof p !== "string") return;
    if (db.pins.folders.includes(p)) { toast("That folder is already pinned."); return; }
    db.pins.folders.push(p);
    await savePins().catch(fail);
    await api.reindex();
    status.indexing = true;
  }
  async function unpin(f: string) {
    db.pins.folders = db.pins.folders.filter((x) => x !== f);
    await savePins().catch(fail);
    await api.reindex();
  }
  async function undo() {
    try { toast(await api.undoMoves()); undoLabel = await api.undoPeek(); } catch (e) { fail(e); }
  }
  function onkey(e: KeyboardEvent) {
    if (tab !== "find" || (e.target as HTMLElement) !== inputEl) return;
    if (e.key === "ArrowDown") { e.preventDefault(); sel = Math.min(sel + 1, hits.length - 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sel = Math.max(sel - 1, 0); }
    else if (e.key === "Enter" && hits[sel]) { e.preventDefault(); (e.shiftKey ? api.reveal(hits[sel].path) : api.open(hits[sel].path)).catch(fail); }
  }
  const afterMove = async () => { undoLabel = await api.undoPeek(); api.reindex(); };
</script>

<div class="page">
  <div class="page-head">
    <h1>Files</h1>
    <div class="tabs">
      <button class:on={tab === "find"} onclick={() => (tab = "find")}>Folders &amp; quick find</button>
      <button class:on={tab === "tidy"} onclick={() => (tab = "tidy")}>Tidy a folder</button>
      <button class:on={tab === "rename"} onclick={() => (tab = "rename")}>Bulk rename</button>
    </div>
    {#if undoLabel}<button class="right" onclick={undo}><Undo2 size={14} /> Undo “{undoLabel}”</button>{/if}
  </div>

  {#if tab === "find"}
    <div class="two">
      <section class="card col" style="min-height:0">
        <div class="row"><h2 style="margin:0">Pinned folders</h2><button class="right primary" onclick={addFolder}><FolderPlus size={15} /> Pin a folder</button></div>
        <div class="scroll list">
          {#each db.pins.folders as f (f)}
            <div class="item" role="button" tabindex="0" onclick={() => api.open(f).catch(fail)} onkeydown={(e) => e.key === "Enter" && api.open(f).catch(fail)}>
              <FolderOpen size={17} />
              <div class="grow"><div class="ellipsis"><strong>{baseName(f) || f}</strong></div><div class="muted small ellipsis">{f}</div></div>
              <button class="icon ghost" title="Unpin" onclick={(e) => { e.stopPropagation(); unpin(f); }}><X size={15} /></button>
            </div>
          {:else}
            <div class="empty"><strong>No pinned folders yet</strong>Pin the folders you use every day (Documents, a OneDrive or SharePoint folder…) to open and search them in one step.</div>
          {/each}
        </div>
      </section>

      <section class="card col" style="min-height:0">
        <div class="row">
          <input bind:this={inputEl} type="search" placeholder="Find a file by name in your pinned folders…" bind:value={q} onkeydown={onkey} />
          <button class="icon" title="Re-scan pinned folders" onclick={async () => { await api.reindex(); status.indexing = true; }}><RefreshCw size={15} class={status.indexing ? "spin" : ""} /></button>
        </div>
        <div class="muted small">{status.indexing ? "Scanning…" : `${status.count.toLocaleString()} files indexed`}. <kbd>Enter</kbd> opens, <kbd>Shift+Enter</kbd> shows in folder</div>
        <div class="scroll list">
          {#each q.trim() ? hits : recent as f, i (f.path)}
            <div class="item" class:sel={q.trim() && i === sel} role="button" tabindex="-1" onmousemove={() => (sel = i)}
              onclick={() => api.open(f.path).catch(fail)} onkeydown={() => {}}>
              <div class="grow">
                <div class="ellipsis">{@html highlight(f.name, q)}</div>
                <div class="muted small ellipsis">{f.folder}</div>
              </div>
              <span class="muted small">{fmtWhen(f.mtime)}</span>
              <button class="ghost small" onclick={(e) => { e.stopPropagation(); api.reveal(f.path).catch(fail); }}>Show</button>
            </div>
          {:else}
            <div class="empty">{q.trim() ? "No file with that name." : db.pins.folders.length ? "Nothing indexed yet." : "Pin a folder to search it."}</div>
          {/each}
        </div>
        {#if !q.trim() && recent.length}<div class="muted small">Showing the most recently changed files.</div>{/if}
      </section>
    </div>
  {:else if tab === "tidy"}
    <Tidy onchanged={afterMove} />
  {:else}
    <Rename onchanged={afterMove} />
  {/if}
</div>

<style>
  .two { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.4fr); gap: var(--s-4); }
  :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { :global(.spin) { animation: none; } }
</style>
