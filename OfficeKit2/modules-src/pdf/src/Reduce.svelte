<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import type { Source } from "../../_shared/files";
  import { fmtSize, msg, stemOf } from "../../_shared/format";
  import { saveOne } from "../../_shared/output";
  import { loadPrefs, savePrefs } from "../../_shared/prefs";
  import { canvasToBytes, closePdf, openPdf, renderPage } from "./lib/pdfRender";
  import { pdfFromJpegPages } from "./lib/pdfOps";
  import type { Loaded } from "./lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import Result from "./Result.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  let src = $state.raw<Loaded | null>(null);
  let doc: PDFDocumentProxy | null = null;
  let busy = $state(false);
  let progress = $state(0);
  let out = $state<string[]>([]);
  let note = $state("");
  let error = $state("");
  let opts = $state({ dpi: 110, quality: 0.6 });
  let loaded = $state(false);

  async function onloaded() { out = []; note = ""; error = ""; await closePdf(doc); doc = null; }
  onMount(() => { loadPrefs("reduce", opts).then((p) => { opts = p; loaded = true; }); });
  onDestroy(() => { closePdf(doc); });
  $effect(() => { const v = $state.snapshot(opts); if (loaded) savePrefs("reduce", v); });

  async function run() {
    if (!src) return;
    busy = true; out = []; note = ""; error = ""; progress = 0;
    try {
      doc ??= await openPdf(src.bytes);
      const canvas = document.createElement("canvas");
      const pages: { jpeg: Uint8Array; wPt: number; hPt: number }[] = [];
      for (let i = 1; i <= src.pages; i++) {
        const page = await doc.getPage(i);
        const vp = page.getViewport({ scale: 1 });
        await renderPage(page, opts.dpi / 72, canvas);
        pages.push({ jpeg: await canvasToBytes(canvas, "image/jpeg", opts.quality), wPt: vp.width, hPt: vp.height });
        page.cleanup();
        progress = i / src.pages;
      }
      canvas.width = canvas.height = 1;
      const bytes = await pdfFromJpegPages(pages);
      const before = src.bytes.byteLength;
      if (bytes.byteLength >= before) {
        note = `The reduced copy (${fmtSize(bytes.byteLength)}) isn't smaller than the original (${fmtSize(before)}), so nothing was saved. Try a lower detail or quality.`;
      } else {
        const name = await saveOne(`${stemOf(src.name)}_reduced.pdf`, "PDF", "pdf", bytes);
        note = `${fmtSize(before)} to ${fmtSize(bytes.byteLength)} (${Math.round(100 - (100 * bytes.byteLength) / before)}% smaller)`;
        if (name) out = [name];
      }
    } catch (e) { error = msg(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src {onloaded} {incoming} {onconsumed} />
  {#if src}
    <div class="warn-box"><strong>Heads up:</strong> this turns every page into a picture. The file gets smaller, but <strong>text can no longer be selected, searched or copied</strong>. Your original is never changed.</div>
    <div class="card col">
      <label class="field" style="max-width:320px">Page detail
        <select bind:value={opts.dpi}>
          <option value={72}>72 DPI, smallest, blurry when zoomed</option><option value={96}>96 DPI</option>
          <option value={110}>110 DPI, good for screens</option><option value={150}>150 DPI, good for printing</option>
        </select>
      </label>
      <label class="field" style="max-width:320px">Picture quality: {Math.round(opts.quality * 100)}%
        <input type="range" min="0.3" max="0.95" step="0.05" bind:value={opts.quality} />
      </label>
    </div>
    {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
    <div class="row"><button class="primary" disabled={busy} onclick={run}>{busy ? "Working…" : "Make a smaller copy"}</button></div>
    {#if note && !out.length}<div class="warn-box small">{note}</div>{/if}
    {#if error}<div class="warn-box small err">{error}</div>{/if}
    <Result names={out} {note} />
  {/if}
</div>
