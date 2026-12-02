<script lang="ts">
  import { onDestroy } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import { msg, stemOf } from "../../_shared/format";
  import type { Source } from "../../_shared/files";
  import { saveOne } from "../../_shared/output";
  import { moveItem, sortable } from "../../_shared/sortable";
  import { closePdf, openPdf } from "./lib/pdfRender";
  import { extractPages } from "./lib/pdfOps";
  import type { Loaded } from "./lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import Result from "./Result.svelte";
  import Thumb from "./Thumb.svelte";
  import Icon from "../../_shared/Icon.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  interface Cell { idx: number; rot: number; del: boolean }
  let src = $state.raw<Loaded | null>(null);
  let doc = $state.raw<PDFDocumentProxy | null>(null);
  let cells = $state<Cell[]>([]);
  let busy = $state(false);
  let out = $state<string[]>([]);
  let error = $state("");

  async function loaded(l: Loaded) {
    out = [];
    error = "";
    await closePdf(doc);
    doc = null;
    cells = Array.from({ length: l.pages }, (_, i) => ({ idx: i, rot: 0, del: false }));
    try { doc = await openPdf(l.bytes); } catch { error = "Couldn't preview this PDF's pages."; }
  }
  onDestroy(() => { closePdf(doc); });

  const kept = $derived(cells.filter((c) => !c.del));
  const changed = $derived(cells.some((c, i) => c.idx !== i || c.rot || c.del));
  const rotate = (c: Cell, d: number) => (c.rot = (((c.rot + d) % 360) + 360) % 360);
  const move = (from: number, to: number) => (cells = moveItem(cells, from, to));

  async function save() {
    if (!src) return;
    busy = true;
    error = "";
    try {
      const bytes = await extractPages(src.bytes, kept.map((c) => ({ index: c.idx, rotate: c.rot })));
      const name = await saveOne(`${stemOf(src.name)}_edited.pdf`, "PDF", "pdf", bytes);
      if (name) out = [name];
    } catch (e) { error = msg(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src onloaded={loaded} {incoming} {onconsumed} />

  {#if src && doc}
    <div class="muted small">Drag pages to reorder, or use the arrow buttons. The other buttons rotate or remove a page.</div>
    <div class="card scroll pgrid" use:sortable={{ item: ".pcell", onMove: move }}>
      {#each cells as c, i (c.idx)}
        <div class="pcell" class:del={c.del}>
          <div style="pointer-events:none"><Thumb {doc} index={c.idx} rot={c.rot} /></div>
          <div class="row" style="justify-content:center">
            <span class="badge">{c.idx + 1}</span>
            <button class="icon ghost" title="Move earlier" aria-label="Move page {c.idx + 1} earlier" disabled={i === 0} onclick={() => move(i, i - 1)}><Icon name="left" /></button>
            <button class="icon ghost" title="Move later" aria-label="Move page {c.idx + 1} later" disabled={i === cells.length - 1} onclick={() => move(i, i + 1)}><Icon name="right" /></button>
            <button class="icon ghost" title="Rotate left" aria-label="Rotate page {c.idx + 1} left" onclick={() => rotate(c, -90)}><Icon name="rotate-left" /></button>
            <button class="icon ghost" title="Rotate right" aria-label="Rotate page {c.idx + 1} right" onclick={() => rotate(c, 90)}><Icon name="rotate-right" /></button>
            <button class="icon ghost" title={c.del ? "Keep this page" : "Remove this page"} aria-label={c.del ? `Keep page ${c.idx + 1}` : `Remove page ${c.idx + 1}`} onclick={() => (c.del = !c.del)}><Icon name={c.del ? "undo" : "trash"} /></button>
          </div>
        </div>
      {/each}
    </div>
    <div class="row">
      <button class="primary" disabled={busy || !kept.length || !changed} onclick={save}>{busy ? "Saving…" : `Save ${kept.length} page${kept.length === 1 ? "" : "s"} as a new PDF`}</button>
      {#if !changed}<span class="muted small">Make a change first.</span>{:else if !kept.length}<span class="small err">Keep at least one page.</span>{/if}
      {#if changed}<button class="ghost right" onclick={() => (cells = cells.map((_, i) => ({ idx: i, rot: 0, del: false })))}>Reset</button>{/if}
    </div>
    {#if error}<div class="warn-box small err">{error}</div>{/if}
    <Result names={out} />
  {:else if src}
    <div class="muted">{error || "Preparing pages…"}</div>
  {/if}
</div>
