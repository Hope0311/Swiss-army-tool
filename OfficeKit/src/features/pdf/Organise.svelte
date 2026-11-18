<script lang="ts">
  import { onDestroy } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import RotateCcw from "lucide-svelte/icons/rotate-ccw";
  import RotateCw from "lucide-svelte/icons/rotate-cw";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Undo2 from "lucide-svelte/icons/undo-2";
  import { fail } from "../../lib/ui.svelte";
  import { openPdf, closePdf } from "../../lib/pdfRender";
  import { extractPages } from "../../lib/pdfOps";
  import { saveNextTo, type Loaded } from "../../lib/pdfIO";
  import { moveItem, sortable } from "../../lib/sortable";
  import PdfPick from "./PdfPick.svelte";
  import PdfResult from "./PdfResult.svelte";
  import Thumb from "./Thumb.svelte";

  let { incoming, onconsumed }: { incoming: string[]; onconsumed: () => void } = $props();

  interface Cell { idx: number; rot: number; del: boolean }
  let src = $state<Loaded | null>(null);
  let doc = $state<PDFDocumentProxy | null>(null);
  let cells = $state<Cell[]>([]);
  let busy = $state(false);
  let out = $state<string[]>([]);

  async function loaded(l: Loaded) {
    out = [];
    await closePdf(doc);
    doc = null;
    cells = Array.from({ length: l.pages }, (_, i) => ({ idx: i, rot: 0, del: false }));
    try { doc = await openPdf(l.bytes); } catch (e) { fail("Couldn't preview this PDF's pages."); }
  }
  onDestroy(() => { closePdf(doc); });

  const kept = $derived(cells.filter((c) => !c.del));
  const changed = $derived(cells.some((c, i) => c.idx !== i || c.rot || c.del));
  const rotate = (c: Cell, d: number) => (c.rot = (((c.rot + d) % 360) + 360) % 360);
  const move = (from: number, to: number) => (cells = moveItem(cells, from, to));

  async function save() {
    if (!src) return;
    busy = true;
    try {
      const bytes = await extractPages(src.bytes, kept.map((c) => ({ index: c.idx, rotate: c.rot })));
      out = [await saveNextTo(src.path, "_edited.pdf", bytes)];
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src onloaded={loaded} {incoming} {onconsumed} />

  {#if src && doc}
    <div class="muted small">Drag pages to reorder. Use the buttons under a page to rotate or remove it.</div>
    <div class="card scroll grid" use:sortable={{ item: ".cell", onMove: move }}>
      {#each cells as c (c.idx)}
        <div class="cell" class:del={c.del}>
          <div class="pg"><Thumb {doc} index={c.idx} rot={c.rot} /></div>
          <div class="row" style="justify-content:center">
            <span class="badge">{c.idx + 1}</span>
            <button class="icon ghost" title="Rotate left" onclick={() => rotate(c, -90)}><RotateCcw size={14} /></button>
            <button class="icon ghost" title="Rotate right" onclick={() => rotate(c, 90)}><RotateCw size={14} /></button>
            <button class="icon ghost" title={c.del ? "Keep this page" : "Remove this page"} onclick={() => (c.del = !c.del)}>
              {#if c.del}<Undo2 size={14} />{:else}<Trash2 size={14} />{/if}
            </button>
          </div>
        </div>
      {/each}
    </div>
    <div class="row">
      <button class="primary" disabled={busy || !kept.length || !changed} onclick={save}>{busy ? "Saving…" : `Save ${kept.length} page${kept.length === 1 ? "" : "s"} as a new PDF`}</button>
      {#if !changed}<span class="muted small">Make a change first.</span>{:else if !kept.length}<span class="small" style="color:var(--danger)">Keep at least one page.</span>{/if}
      {#if changed}<button class="ghost right" onclick={() => (cells = cells.map((_, i) => ({ idx: i, rot: 0, del: false })))}>Reset</button>{/if}
    </div>
    <PdfResult paths={out} />
  {:else if src}
    <div class="muted">Preparing pages…</div>
  {/if}
</div>

<style>
  .grid { flex: 1; min-height: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: 12px; align-content: start; }
  .cell { padding: 8px; border: 1px solid var(--border); border-radius: 8px; cursor: grab; background: var(--panel); display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .cell.del { opacity: 0.4; }
  .pg { pointer-events: none; }
  :global(.cell.drag-over) { outline: 2px solid var(--accent); }
  :global(.cell.dragging) { opacity: 0.5; }
</style>
