<script lang="ts">
  import { msg, stemOf } from "../../_shared/format";
  import type { Source } from "../../_shared/files";
  import { Cancelled, chooseFolder, outputFolder, saveOne, saveToFolder } from "../../_shared/output";
  import { chunkPages, extractPages, groupLabel, parseRangeGroups, parseRanges, singlePages } from "./lib/pdfOps";
  import type { Loaded } from "./lib/pdfIO";
  import PdfPick from "./PdfPick.svelte";
  import Result from "./Result.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  type Mode = "extract" | "ranges" | "every" | "each";
  let src = $state.raw<Loaded | null>(null);
  let mode = $state<Mode>("extract");
  let spec = $state("");
  let every = $state(5);
  let busy = $state(false);
  let out = $state<string[]>([]);
  let error = $state("");

  /** What will be created: groups of zero-based pages plus the file-name suffix for each. */
  const plan = $derived.by<{ ok: true; files: { pages: number[]; suffix: string }[] } | { ok: false; error: string; empty?: boolean }>(() => {
    if (!src) return { ok: false, error: "", empty: true };
    const n = src.pages;
    if (mode === "each") return { ok: true, files: singlePages(n).map((g) => ({ pages: g, suffix: `_${groupLabel(g)}.pdf` })) };
    if (mode === "every") {
      if (!(every >= 1)) return { ok: false, error: "Enter how many pages per file." };
      return { ok: true, files: chunkPages(n, every).map((g) => ({ pages: g, suffix: `_${groupLabel(g)}.pdf` })) };
    }
    if (!spec.trim()) return { ok: false, error: "", empty: true };
    if (mode === "extract") {
      const r = parseRanges(spec, n);
      return r.ok ? { ok: true, files: [{ pages: r.pages, suffix: "_extract.pdf" }] } : r;
    }
    const r = parseRangeGroups(spec, n);
    return r.ok ? { ok: true, files: r.groups.map((g) => ({ pages: g, suffix: `_${groupLabel(g)}.pdf` })) } : r;
  });

  async function run() {
    if (!src || !plan.ok) return;
    error = "";
    const stem = stemOf(src.name);
    const files = plan.files;
    const several = files.length > 1;
    if (several && !$outputFolder && !(await chooseFolder())) return;
    busy = true;
    out = [];
    try {
      const made: string[] = [];
      for (const f of files) {
        const bytes = await extractPages(src.bytes, f.pages.map((index) => ({ index })));
        if (several) made.push(await saveToFolder(stem + f.suffix, bytes));
        else {
          const name = await saveOne(stem + f.suffix, "PDF", "pdf", bytes);
          if (name) made.push(name);
        }
      }
      out = made;
    } catch (e) {
      if (!(e instanceof Cancelled)) error = msg(e);
    } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <PdfPick bind:src onloaded={() => (out = [])} {incoming} {onconsumed} />
  {#if src}
    <div class="card col">
      <label class="check"><input type="radio" bind:group={mode} value="extract" /> <span><strong>Extract pages</strong> into one new PDF</span></label>
      <label class="check"><input type="radio" bind:group={mode} value="ranges" /> <span><strong>Split by ranges</strong>: one PDF per range</span></label>
      <label class="check"><input type="radio" bind:group={mode} value="every" /> <span><strong>Every N pages</strong>: a new PDF each time</span></label>
      <label class="check"><input type="radio" bind:group={mode} value="each" /> <span><strong>One PDF per page</strong></span></label>

      {#if mode === "extract" || mode === "ranges"}
        <label class="field">Pages (of {src.pages})
          <input type="text" bind:value={spec} placeholder="1-3, 5, 8-10" />
        </label>
      {:else if mode === "every"}
        <label class="field" style="max-width:200px">Pages per file<input type="number" min="1" max={src.pages} bind:value={every} /></label>
      {/if}

      {#if plan.ok}
        <div class="muted small">
          Will create {plan.files.length} file{plan.files.length === 1 ? "" : "s"}:
          {plan.files.slice(0, 4).map((f) => stemOf(src!.name) + f.suffix).join(", ")}{plan.files.length > 4 ? ` …+${plan.files.length - 4} more` : ""}
        </div>
        {#if plan.files.length > 1}
          <div class="row">
            <span class="muted small">They are saved together in a folder you choose:</span>
            <span class="ellipsis" title={$outputFolder?.name}>{$outputFolder ? $outputFolder.name : "none chosen yet"}</span>
            <button onclick={chooseFolder} disabled={busy}>{$outputFolder ? "Change…" : "Choose…"}</button>
          </div>
        {/if}
      {:else if plan.error}<div class="small err">{plan.error}</div>{/if}
    </div>
    <div class="row"><button class="primary" disabled={!plan.ok || busy} onclick={run}>{busy ? "Working…" : plan.ok && plan.files.length > 1 ? `Create ${plan.files.length} PDFs` : "Create PDF"}</button></div>
    {#if error}<div class="warn-box small err">{error}</div>{/if}
    <Result names={out} inFolder={out.length > 1} />
  {/if}
</div>
