<script lang="ts">
  import { onMount, tick, type Component } from "svelte";
    import { dropFiles, type Source } from "../../_shared/files";
  import { isImage, isPdf } from "./lib/pdfIO";
  import ImagesToPdf from "./ImagesToPdf.svelte";
  import Merge from "./Merge.svelte";
  import Organise from "./Organise.svelte";
  import PdfToExcel from "./PdfToExcel.svelte";
  import PdfToImages from "./PdfToImages.svelte";
  import Reduce from "./Reduce.svelte";
  import Split from "./Split.svelte";

  type Tab = "merge" | "organise" | "split" | "images2pdf" | "pdf2images" | "pdf2excel" | "reduce";
  const TABS: { id: Tab; label: string; comp: Component<any> }[] = [
    { id: "merge", label: "Merge", comp: Merge },
    { id: "organise", label: "Organise pages", comp: Organise },
    { id: "split", label: "Split / extract", comp: Split },
    { id: "images2pdf", label: "Pictures to PDF", comp: ImagesToPdf },
    { id: "pdf2images", label: "PDF to pictures", comp: PdfToImages },
    { id: "pdf2excel", label: "PDF to Excel", comp: PdfToExcel },
    { id: "reduce", label: "Reduce size", comp: Reduce },
  ];

  let tab = $state<Tab>("merge");
  // tell OfficeKit the page has drawn (it shows the module and starts its timers from this)
  onMount(() => { tick().then(() => ok.ready()); });
  let incoming = $state<Source[]>([]);
  let hover = $state(false);
  let note = $state("");
  const Active = $derived(TABS.find((t) => t.id === tab)!.comp);

  // Files dropped on the page go to the tool that fits them.
  function dropped(files: Source[]) {
    note = "";
    const pdfs = files.filter((f) => isPdf(f.name));
    const pics = files.filter((f) => isImage(f.name));
    if (!pdfs.length && pics.length) tab = "images2pdf";
    else if (pdfs.length > 1 && tab !== "merge") tab = "merge";
    else if (pdfs.length === 1 && tab === "images2pdf") tab = "organise";
    incoming = tab === "images2pdf" ? pics : pdfs;
  }
</script>

<div class="page" use:dropFiles={{ exts: ["pdf", "png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"], onFiles: dropped, onHover: (o) => (hover = o), onNone: () => (note = "Drop PDF files, or pictures to turn into a PDF.") }}>
  <div class="head">
    <h1>PDF tools</h1>
    <span class="muted small">Everything happens on this computer. Your originals are never changed.</span>
  </div>
  <div class="tabs">
    {#each TABS as t}<button class:on={tab === t.id} onclick={() => { tab = t.id; note = ""; }}>{t.label}</button>{/each}
  </div>
  {#if note}<div class="warn-box small">{note}</div>{/if}
  <div class="body scroll">
    {#key tab}<Active {incoming} onconsumed={() => (incoming = [])} />{/key}
  </div>
  {#if hover}<div class="drop-over">Drop PDFs or pictures here</div>{/if}
</div>
