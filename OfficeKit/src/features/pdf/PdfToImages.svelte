<script lang="ts">
  import { onDestroy } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import { api, joinPath, stemOf } from "../../lib/ipc";
  import { db, saveSettings } from "../../lib/data.svelte";
  import { fail, toast } from "../../lib/ui.svelte";
  import { canvasToBytes, closePdf, openPdf, renderPage } from "../../lib/pdfRender";
  import { parseRanges } from "../../lib/pdfOps";
  import { outputDir, type Loaded } from "../../lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import PdfResult from "./PdfResult.svelte";

  let { incoming, onconsumed }: { incoming: string[]; onconsumed: () => void } = $props();

  let src = $state<Loaded | null>(null);
  let doc: PDFDocumentProxy | null = null;
  let all = $state(true);
  let spec = $state("");
  let busy = $state(false);
  let progress = $state(0);
  let out = $state<string[]>([]);

  async function loaded() { out = []; await closePdf(doc); doc = null; }
  onDestroy(() => { closePdf(doc); });

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => { JSON.stringify([db.settings.pdf.dpi, db.settings.pdf.format]); clearTimeout(timer); timer = setTimeout(() => saveSettings().catch(() => {}), 600); });

  const sel = $derived(!src ? null : all ? { ok: true as const, pages: Array.from({ length: src.pages }, (_, i) => i) } : parseRanges(spec, src.pages));

  async function run() {
    if (!src || !sel?.ok) return;
    busy = true; out = []; progress = 0;
    try {
      doc ??= await openPdf(src.bytes);
      const dir = joinPath(outputDir(src.path), `${stemOf(src.path)}_images`);
      const ext = db.settings.pdf.format === "jpg" ? "jpg" : "png";
      const scale = db.settings.pdf.dpi / 72;
      const canvas = document.createElement("canvas");
      const digits = String(src.pages).length;
      const made: string[] = [];
      for (const [n, p] of sel.pages.entries()) {
        const page = await doc.getPage(p + 1);
        await renderPage(page, scale, canvas);
        const bytes = await canvasToBytes(canvas, ext === "jpg" ? "image/jpeg" : "image/png", 0.92);
        const target = await api.uniquePath(joinPath(dir, `${stemOf(src.path)}_page_${String(p + 1).padStart(digits, "0")}.${ext}`));
        made.push(await api.writeFile(target, bytes));
        page.cleanup();
        progress = (n + 1) / sel.pages.length;
      }
      canvas.width = canvas.height = 1;
      out = made;
      toast(`Saved ${made.length} picture${made.length === 1 ? "" : "s"}.`);
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src onloaded={loaded} {incoming} {onconsumed} />
  {#if src}
    <div class="card col">
      <div class="row wrap">
        <label class="field" style="width:150px">Picture type
          <select bind:value={db.settings.pdf.format}><option value="png">PNG (sharpest)</option><option value="jpg">JPG (smaller)</option></select>
        </label>
        <label class="field" style="width:190px">Detail (DPI)
          <select bind:value={db.settings.pdf.dpi}>
            <option value={72}>72 — screen, small</option><option value={100}>100</option><option value={150}>150 — good for reading</option>
            <option value={200}>200</option><option value={300}>300 — print quality</option><option value={600}>600 — very large</option>
          </select>
        </label>
      </div>
      <label class="check"><input type="radio" bind:group={all} value={true} /> All {src.pages} pages</label>
      <label class="check"><input type="radio" bind:group={all} value={false} /> Only these pages:
        <input type="text" bind:value={spec} placeholder="1-3, 5" style="max-width:200px" onfocus={() => (all = false)} /></label>
      {#if sel && !sel.ok && spec.trim()}<div class="small" style="color:var(--danger)">{sel.error}</div>{/if}
      <span class="muted small">Pictures go in a new folder called “{stemOf(src.path)}_images”.</span>
    </div>
    {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
    <div class="row"><button class="primary" disabled={busy || !sel?.ok} onclick={run}>{busy ? "Saving…" : `Save ${sel?.ok ? sel.pages.length : ""} picture${sel?.ok && sel.pages.length === 1 ? "" : "s"}`}</button></div>
    {#if out.length}
      <div class="card row" style="border-color:var(--ok)">
        <strong>✔ Saved {out.length} picture{out.length === 1 ? "" : "s"}</strong>
        <button class="right" onclick={() => api.reveal(out[0]).catch(fail)}>Show in folder</button>
      </div>
    {/if}
  {/if}
</div>
