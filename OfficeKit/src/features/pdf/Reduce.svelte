<script lang="ts">
  import { onDestroy } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import { fmtSize } from "../../lib/ipc";
  import { db, saveSettings } from "../../lib/data.svelte";
  import { fail, toast } from "../../lib/ui.svelte";
  import { canvasToBytes, closePdf, openPdf, renderPage } from "../../lib/pdfRender";
  import { pdfFromJpegPages } from "../../lib/pdfOps";
  import { saveNextTo, type Loaded } from "../../lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import PdfResult from "./PdfResult.svelte";

  let { incoming, onconsumed }: { incoming: string[]; onconsumed: () => void } = $props();

  let src = $state<Loaded | null>(null);
  let doc: PDFDocumentProxy | null = null;
  let busy = $state(false);
  let progress = $state(0);
  let out = $state<string[]>([]);
  let after = $state(0);
  let note = $state("");

  async function loaded() { out = []; note = ""; await closePdf(doc); doc = null; }
  onDestroy(() => { closePdf(doc); });

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => { JSON.stringify([db.settings.pdf.reduceDpi, db.settings.pdf.reduceQuality]); clearTimeout(timer); timer = setTimeout(() => saveSettings().catch(() => {}), 600); });

  async function run() {
    if (!src) return;
    busy = true; out = []; note = ""; progress = 0;
    try {
      doc ??= await openPdf(src.bytes);
      const canvas = document.createElement("canvas");
      const pages: { jpeg: Uint8Array; wPt: number; hPt: number }[] = [];
      for (let i = 1; i <= src.pages; i++) {
        const page = await doc.getPage(i);
        const vp = page.getViewport({ scale: 1 });
        await renderPage(page, db.settings.pdf.reduceDpi / 72, canvas);
        pages.push({ jpeg: await canvasToBytes(canvas, "image/jpeg", db.settings.pdf.reduceQuality), wPt: vp.width, hPt: vp.height });
        page.cleanup();
        progress = i / src.pages;
      }
      canvas.width = canvas.height = 1;
      const bytes = await pdfFromJpegPages(pages);
      after = bytes.byteLength;
      if (bytes.byteLength >= src.bytes.byteLength) {
        note = `The reduced copy (${fmtSize(after)}) isn't smaller than the original (${fmtSize(src.bytes.byteLength)}), so nothing was saved. Try a lower detail or quality.`;
        toast("That didn't make it smaller — nothing saved.", { error: true });
      } else {
        out = [await saveNextTo(src.path, "_reduced.pdf", bytes)];
        note = `${fmtSize(src.bytes.byteLength)} → ${fmtSize(after)} (${Math.round(100 - (100 * after) / src.bytes.byteLength)}% smaller)`;
      }
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src onloaded={loaded} {incoming} {onconsumed} />
  {#if src}
    <div class="warn-box"><strong>Heads up:</strong> this turns every page into a picture. The file gets smaller, but <strong>text can no longer be selected, searched or copied</strong>. Your original is never changed.</div>
    <div class="card col">
      <label class="field" style="max-width:320px">Page detail
        <select bind:value={db.settings.pdf.reduceDpi}>
          <option value={72}>72 DPI — smallest, blurry when zoomed</option><option value={96}>96 DPI</option>
          <option value={110}>110 DPI — good for screens</option><option value={150}>150 DPI — good for printing</option>
        </select>
      </label>
      <label class="field" style="max-width:320px">Picture quality: {Math.round(db.settings.pdf.reduceQuality * 100)}%
        <input type="range" min="0.3" max="0.95" step="0.05" bind:value={db.settings.pdf.reduceQuality} />
      </label>
    </div>
    {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
    <div class="row"><button class="primary" disabled={busy} onclick={run}>{busy ? "Working…" : "Make a smaller copy"}</button></div>
    {#if note && !out.length}<div class="warn-box small">{note}</div>{/if}
    <PdfResult paths={out} {note} />
  {/if}
</div>
