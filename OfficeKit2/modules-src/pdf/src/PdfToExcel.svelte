<script lang="ts">
  import { onDestroy } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import type { Source } from "../../_shared/files";
  import { msg, stemOf } from "../../_shared/format";
  import { saveOne } from "../../_shared/output";
  import { closePdf, openPdf } from "./lib/pdfRender";
  import { parseRanges } from "./lib/pdfOps";
  import type { Loaded } from "./lib/pdfIO";
  import { pageToRows, type TextItem } from "./lib/pdfTables";
  import { buildXlsx, type Sheet } from "./lib/xlsx";
  import PdfPick from "./PdfPick.svelte";
  import Result from "./Result.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  let src = $state.raw<Loaded | null>(null);
  let doc: PDFDocumentProxy | null = null;
  let all = $state(true);
  let spec = $state("");
  let layout = $state<"sheets" | "one">("sheets");
  let busy = $state(false);
  let progress = $state(0);
  let out = $state<string[]>([]);
  let note = $state("");
  let error = $state("");

  async function onloaded() { out = []; note = ""; error = ""; await closePdf(doc); doc = null; }
  onDestroy(() => { closePdf(doc); });

  const sel = $derived(!src ? null : all ? { ok: true as const, pages: Array.from({ length: src.pages }, (_, i) => i) } : parseRanges(spec, src.pages));

  async function run() {
    if (!src || !sel?.ok) return;
    busy = true; out = []; note = ""; error = ""; progress = 0;
    try {
      doc ??= await openPdf(src.bytes);
      const sheets: Sheet[] = [];
      const merged: Sheet = { name: "All pages", rows: [] };
      let empty = 0;
      for (const [n, p] of sel.pages.entries()) {
        const page = await doc.getPage(p + 1);
        const tc = await page.getTextContent();
        const items: TextItem[] = [];
        for (const it of tc.items) {
          if (!("str" in it)) continue;
          items.push({ str: it.str, x: it.transform[4], y: it.transform[5], w: it.width, h: it.height || Math.abs(it.transform[3]) });
        }
        const rows = pageToRows(items);
        if (!rows.length) empty++;
        if (layout === "sheets") sheets.push({ name: `Page ${p + 1}`, rows });
        else { if (merged.rows.length && rows.length) merged.rows.push([]); merged.rows.push(...rows); }
        page.cleanup();
        progress = (n + 1) / sel.pages.length;
      }
      if (empty === sel.pages.length) {
        note = "No text found. This looks like a scanned PDF (a picture of a page), which can't be turned into a spreadsheet without text recognition.";
        return;
      }
      const book = buildXlsx(layout === "sheets" ? sheets : [merged]);
      const name = await saveOne(`${stemOf(src.name)}.xlsx`, "Excel workbook", "xlsx", book);
      if (name) out = [name];
      if (empty) note = `${empty} page${empty === 1 ? " had" : "s had"} no text and ${empty === 1 ? "was" : "were"} left empty.`;
    } catch (e) { error = msg(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src {onloaded} {incoming} {onconsumed} />
  {#if src}
    <div class="card col">
      <label class="check"><input type="radio" bind:group={layout} value="sheets" /> One sheet per page</label>
      <label class="check"><input type="radio" bind:group={layout} value="one" /> Everything on one sheet</label>
      <label class="check"><input type="radio" bind:group={all} value={true} /> All {src.pages} pages</label>
      <label class="check"><input type="radio" bind:group={all} value={false} /> Only these pages:
        <input type="text" bind:value={spec} placeholder="1-3, 5" style="max-width:200px" onfocus={() => (all = false)} /></label>
      {#if sel && !sel.ok && spec.trim()}<div class="small err">{sel.error}</div>{/if}
      <span class="muted small">Works best on PDFs made from Word, Excel or a website. Columns are worked out from how the text lines up, so check the result.</span>
    </div>
    {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
    <div class="row"><button class="primary" disabled={busy || !sel?.ok} onclick={run}>{busy ? "Converting…" : "Convert to Excel"}</button></div>
    {#if note && !out.length}<div class="warn-box small">{note}</div>{/if}
    {#if error}<div class="warn-box small err">{error}</div>{/if}
    <Result names={out} {note} />
  {/if}
</div>
