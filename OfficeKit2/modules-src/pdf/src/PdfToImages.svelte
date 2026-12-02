<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import type { Source } from "../../_shared/files";
  import { cleanName, msg, stemOf } from "../../_shared/format";
  import { Cancelled, chooseFolder, outputFolder, saveToFolder } from "../../_shared/output";
  import { loadPrefs, savePrefs } from "../../_shared/prefs";
  import { canvasToBytes, closePdf, openPdf, renderPage } from "./lib/pdfRender";
  import { parseRanges } from "./lib/pdfOps";
  import { plural, type Loaded } from "./lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import Result from "./Result.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  let src = $state.raw<Loaded | null>(null);
  let doc: PDFDocumentProxy | null = null;
  let all = $state(true);
  let spec = $state("");
  let busy = $state(false);
  let progress = $state(0);
  let out = $state<string[]>([]);
  let error = $state("");
  let opts = $state({ dpi: 150, format: "png" as "png" | "jpg" });
  let loaded = $state(false);

  async function onloaded() { out = []; error = ""; await closePdf(doc); doc = null; }
  onMount(() => { loadPrefs("pdf2images", opts).then((p) => { opts = p; loaded = true; }); });
  onDestroy(() => { closePdf(doc); });
  $effect(() => { const v = $state.snapshot(opts); if (loaded) savePrefs("pdf2images", v); });

  const sel = $derived(!src ? null : all ? { ok: true as const, pages: Array.from({ length: src.pages }, (_, i) => i) } : parseRanges(spec, src.pages));

  async function run() {
    if (!src || !sel?.ok) return;
    error = "";
    if (!$outputFolder && !(await chooseFolder())) return;
    busy = true; out = []; progress = 0;
    try {
      doc ??= await openPdf(src.bytes);
      const ext = opts.format === "jpg" ? "jpg" : "png";
      const scale = opts.dpi / 72;
      const canvas = document.createElement("canvas");
      const digits = String(src.pages).length;
      const stem = stemOf(src.name);
      const made: string[] = [];
      for (const [n, p] of sel.pages.entries()) {
        const page = await doc.getPage(p + 1);
        await renderPage(page, scale, canvas);
        const bytes = await canvasToBytes(canvas, ext === "jpg" ? "image/jpeg" : "image/png", 0.92);
        made.push(await saveToFolder(cleanName(`${stem}_page_${String(p + 1).padStart(digits, "0")}.${ext}`), bytes));
        page.cleanup();
        progress = (n + 1) / sel.pages.length;
      }
      canvas.width = canvas.height = 1;
      out = made;
    } catch (e) {
      if (!(e instanceof Cancelled)) error = msg(e);
    } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src {onloaded} {incoming} {onconsumed} />
  {#if src}
    <div class="card col">
      <div class="row wrap">
        <label class="field" style="width:150px">Picture type
          <select bind:value={opts.format}><option value="png">PNG (sharpest)</option><option value="jpg">JPG (smaller)</option></select>
        </label>
        <label class="field" style="width:190px">Detail (DPI)
          <select bind:value={opts.dpi}>
            <option value={72}>72, screen, small</option><option value={100}>100</option><option value={150}>150, good for reading</option>
            <option value={200}>200</option><option value={300}>300, print quality</option><option value={600}>600, very large</option>
          </select>
        </label>
      </div>
      <label class="check"><input type="radio" bind:group={all} value={true} /> All {src.pages} pages</label>
      <label class="check"><input type="radio" bind:group={all} value={false} /> Only these pages:
        <input type="text" bind:value={spec} placeholder="1-3, 5" style="max-width:200px" onfocus={() => (all = false)} /></label>
      {#if sel && !sel.ok && spec.trim()}<div class="small err">{sel.error}</div>{/if}
      <div class="row">
        <span class="muted small">Pictures are saved in a folder you choose, as “{stemOf(src.name)}_page_1.{opts.format}” and so on:</span>
        <span class="ellipsis" title={$outputFolder?.name}>{$outputFolder ? $outputFolder.name : "none chosen yet"}</span>
        <button onclick={chooseFolder} disabled={busy}>{$outputFolder ? "Change…" : "Choose…"}</button>
      </div>
    </div>
    {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
    <div class="row"><button class="primary" disabled={busy || !sel?.ok} onclick={run}>{busy ? "Saving…" : `Save ${sel?.ok ? plural(sel.pages.length, "picture") : "pictures"}`}</button></div>
    {#if error}<div class="warn-box small err">{error}</div>{/if}
    <Result names={out} inFolder />
  {/if}
</div>
