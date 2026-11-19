<script lang="ts">
  import { type Component } from "svelte";
  import { nav, drops, takeDrop } from "../../lib/ui.svelte";
  import { IMAGE_EXTS, isPdf } from "../../lib/pdfIO";
  import Merge from "./Merge.svelte";
  import Organise from "./Organise.svelte";
  import Split from "./Split.svelte";
  import ImagesToPdf from "./ImagesToPdf.svelte";
  import PdfToImages from "./PdfToImages.svelte";
  import Reduce from "./Reduce.svelte";
  import PdfToExcel from "./PdfToExcel.svelte";
  import { db } from "../../lib/data.svelte";
  import { isOn } from "../../lib/modules";

  type Tab = "merge" | "organise" | "split" | "images2pdf" | "pdf2images" | "pdf2excel" | "reduce";
  const ALL_TABS: { id: Tab; label: string; comp: Component<any> }[] = [
    { id: "merge", label: "Merge", comp: Merge },
    { id: "organise", label: "Organise pages", comp: Organise },
    { id: "split", label: "Split / extract", comp: Split },
    { id: "images2pdf", label: "Pictures to PDF", comp: ImagesToPdf },
    { id: "pdf2images", label: "PDF to pictures", comp: PdfToImages },
    { id: "pdf2excel", label: "PDF to Excel", comp: PdfToExcel },
    { id: "reduce", label: "Reduce size", comp: Reduce },
  ];

  const TABS = $derived(ALL_TABS.filter((t) => isOn(db.settings.disabledModules, "pdf." + t.id)));
  const firstTab = (): Tab => ALL_TABS.find((t) => t.id === nav.params.id && isOn(db.settings.disabledModules, "pdf." + t.id))?.id ?? TABS[0]?.id ?? "merge";
  let tab = $state<Tab>(firstTab());
  $effect(() => { if (TABS.length && !TABS.some((t) => t.id === tab)) tab = TABS[0].id; });
  let incoming = $state<string[]>([]);
  const isImage = (p: string) => IMAGE_EXTS.includes((p.match(/\.([^.\\/]+)$/)?.[1] ?? "").toLowerCase());

  // Files dropped on the window or on the sidebar icon.
  $effect(() => {
    void drops.nonce;
    const paths = takeDrop();
    if (!paths) return;
    const pdfs = paths.filter(isPdf);
    const has = (t: Tab) => TABS.some((x) => x.id === t);
    if (pdfs.length === 0 && paths.some((p) => isImage(p) || !/\.[^.\\/]+$/.test(p)) && has("images2pdf")) tab = "images2pdf";
    else if (pdfs.length > 1 && tab !== "merge" && has("merge")) tab = "merge";
    else if (pdfs.length === 1 && tab === "images2pdf" && has("organise")) tab = "organise";
    incoming = paths;
  });

  const Active = $derived(TABS.find((t) => t.id === tab)?.comp);
</script>

<div class="page">
  <div class="page-head"><h1>PDF tools</h1><span class="muted small">Everything happens on this computer. Your originals are never changed.</span></div>
  <div class="tabs">
    {#each TABS as t}<button class:on={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>{/each}
  </div>
  <div class="body scroll">
    {#key tab}
      {#if Active}<Active {incoming} onconsumed={() => (incoming = [])} />{:else}<p class="muted">All PDF tools are switched off. Turn some on in Settings, then Features.</p>{/if}
    {/key}
  </div>
</div>

<style>
  .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .body > :global(*) { flex: 1; }
</style>
