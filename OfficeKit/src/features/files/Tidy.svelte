<script lang="ts">
  import Folder from "lucide-svelte/icons/folder";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, joinPath, baseName } from "../../lib/ipc";
  import { db } from "../../lib/data.svelte";
  import { toast, fail } from "../../lib/ui.svelte";
  import { tidyPreview, type TidyMove, type TidyMode } from "../../lib/fileOps";

  let { onchanged }: { onchanged: () => void } = $props();

  let folder = $state("");
  let mode = $state<TidyMode>("type");
  let moves = $state<TidyMove[]>([]);
  let scanned = $state(false);
  let busy = $state(false);

  const SKIP = /^(\.|~\$|desktop\.ini$|thumbs\.db$)|\.(crdownload|part|tmp|download|officekit-tmp)$/i;

  async function pick() {
    const p = await open({ directory: true, title: "Folder to tidy" });
    if (typeof p === "string") { folder = p; preview(); }
  }
  async function preview() {
    moves = []; scanned = false;
    if (!folder) return;
    try {
      const entries = await api.listDir(folder);
      const files = entries.filter((e) => !e.isDir && !SKIP.test(e.name));
      const dirs = new Map<string, string[]>();
      await Promise.all(
        [...new Set(tidyPreview(files, mode).map((m) => m.toDir))].map(async (d) => {
          if (entries.some((e) => e.isDir && e.name.toLowerCase() === d.toLowerCase())) {
            const real = entries.find((e) => e.isDir && e.name.toLowerCase() === d.toLowerCase())!.name;
            dirs.set(d, (await api.listDir(joinPath(folder, real)).catch(() => [])).map((x) => x.name));
          }
        }),
      );
      moves = tidyPreview(files, mode, (d) => dirs.get(d) ?? []);
      scanned = true;
    } catch (e) { fail(e); }
  }
  $effect(() => { void mode; if (folder) preview(); });

  const groups = $derived.by(() => {
    const m = new Map<string, TidyMove[]>();
    for (const x of moves) m.set(x.toDir, [...(m.get(x.toDir) ?? []), x]);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });

  async function apply() {
    busy = true;
    try {
      const n = await api.applyMoves(`Tidy ${baseName(folder)}`, moves.map((m) => ({ from: joinPath(folder, m.from), to: joinPath(joinPath(folder, m.toDir), m.to) })));
      toast(`Moved ${n} files into folders.`, { action: { label: "Undo", run: () => api.undoMoves().then((m) => { toast(m); onchanged(); preview(); }).catch(fail) } });
      onchanged();
      await preview();
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="flex:1;min-height:0">
  <div class="card row wrap">
    <button onclick={pick}>{folder ? "Change folder…" : "Choose a folder…"}</button>
    {#each db.pins.folders as f}<button class="chip" class:on={folder === f} onclick={() => { folder = f; preview(); }}>{baseName(f)}</button>{/each}
    <span class="right row">
      <label class="check"><input type="radio" bind:group={mode} value="type" /> By type</label>
      <label class="check"><input type="radio" bind:group={mode} value="month" /> By month</label>
    </span>
  </div>
  {#if folder}<div class="muted small ellipsis">{folder}</div>{/if}

  <div class="card scroll grow">
    {#if !folder}
      <div class="empty"><strong>Tidy up a messy folder</strong>Choose a folder like Downloads. You’ll see exactly what would move <em>before</em> anything changes, and you can undo it.</div>
    {:else if scanned && !moves.length}
      <div class="empty"><strong>Nothing to tidy.</strong>This folder has no loose files.</div>
    {:else}
      {#each groups as [dir, list]}
        <h3 class="grp"><Folder size={15} /> {dir} <span class="badge">{list.length}</span></h3>
        {#each list.slice(0, 40) as m}
          <div class="small ellipsis">{m.from}{m.to !== m.from ? ` (to ${m.to})` : ""}</div>
        {/each}
        {#if list.length > 40}<div class="muted small">…and {list.length - 40} more</div>{/if}
      {/each}
    {/if}
  </div>

  <div class="row">
    <button class="primary" disabled={!moves.length || busy} onclick={apply}>Move {moves.length} file{moves.length === 1 ? "" : "s"}</button>
    <span class="muted small">Files are only moved into new sub-folders. Nothing is deleted or overwritten.</span>
  </div>
</div>

<style>
  .grp { display: flex; align-items: center; gap: var(--s-2); margin: var(--s-3) 0 var(--s-1); }
</style>
