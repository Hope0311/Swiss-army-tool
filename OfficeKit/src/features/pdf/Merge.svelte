<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import ArrowUp from "lucide-svelte/icons/arrow-up";
  import ArrowDown from "lucide-svelte/icons/arrow-down";
  import X from "lucide-svelte/icons/x";
  import GripVertical from "lucide-svelte/icons/grip-vertical";
  import { fmtSize } from "../../lib/ipc";
  import { fail } from "../../lib/ui.svelte";
  import { mergePdfs } from "../../lib/pdfOps";
  import { loadPdf, saveNextTo, isPdf, type Loaded } from "../../lib/pdfIO";
  import { moveItem, sortable } from "../../lib/sortable";
  import PdfResult from "./PdfResult.svelte";

  let { incoming, onconsumed }: { incoming: string[]; onconsumed: () => void } = $props();

  let files = $state<Loaded[]>([]);
  let busy = $state(false);
  let out = $state<string[]>([]);

  async function add(paths: string[]) {
    busy = true;
    for (const p of paths.filter(isPdf)) {
      try { files.push(await loadPdf(p)); } catch (e) { fail(`${p.split(/[\\/]/).pop()}: ${e instanceof Error ? e.message : e}`); }
    }
    busy = false;
    out = [];
  }
  async function pick() {
    const r = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (Array.isArray(r)) add(r);
  }
  $effect(() => { if (incoming.length) { const p = [...incoming]; onconsumed(); add(p); } });

  const move = (from: number, to: number) => (files = moveItem(files, from, to));
  const total = $derived(files.reduce((a, f) => a + f.pages, 0));

  async function run() {
    busy = true;
    try {
      const bytes = await mergePdfs(files.map((f) => f.bytes));
      out = [await saveNextTo(files[0].path, "_merged.pdf", bytes)];
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <div class="row">
    <button onclick={pick} disabled={busy}>Add PDFs…</button>
    <span class="muted small">Drag the rows (or use the arrows) to set the order.</span>
    {#if files.length}<button class="ghost right" onclick={() => { files = []; out = []; }}>Clear</button>{/if}
  </div>

  {#if !files.length}
    <div class="dropzone">Drop two or more PDFs here to combine them into one.</div>
  {:else}
    <div class="card scroll list" use:sortable={{ item: ".mrow", onMove: move }}>
      {#each files as f, i (f.path)}
        <div class="item mrow" style="cursor:grab">
          <GripVertical size={16} />
          <span class="badge">{i + 1}</span>
          <div class="grow"><div class="ellipsis" title={f.path}>{f.name}</div><div class="muted small">{f.pages} pages · {fmtSize(f.bytes.byteLength)}</div></div>
          <button class="icon ghost" disabled={i === 0} onclick={() => move(i, i - 1)} title="Move up"><ArrowUp size={15} /></button>
          <button class="icon ghost" disabled={i === files.length - 1} onclick={() => move(i, i + 1)} title="Move down"><ArrowDown size={15} /></button>
          <button class="icon ghost" onclick={() => (files = files.filter((x) => x !== f))} title="Remove"><X size={15} /></button>
        </div>
      {/each}
    </div>
  {/if}

  <div class="row">
    <button class="primary" disabled={files.length < 2 || busy} onclick={run}>{busy ? "Working…" : `Merge ${files.length} PDFs (${total} pages)`}</button>
    {#if files.length === 1}<span class="muted small">Add at least one more PDF.</span>{/if}
  </div>
  <PdfResult paths={out} />
</div>

<style>
  :global(.mrow.drag-over) { outline: 2px solid var(--accent); }
  :global(.mrow.dragging) { opacity: 0.5; }
</style>
