<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import ArrowUp from "lucide-svelte/icons/arrow-up";
  import ArrowDown from "lucide-svelte/icons/arrow-down";
  import X from "lucide-svelte/icons/x";
  import GripVertical from "lucide-svelte/icons/grip-vertical";
  import { api, baseName, extOf, fmtSize } from "../../lib/ipc";
  import { db, saveSettings } from "../../lib/data.svelte";
  import { fail } from "../../lib/ui.svelte";
  import { imagesToPdf, type PdfImage } from "../../lib/pdfOps";
  import { getOrientation } from "../../lib/jpegExif";
  import { saveNextTo, IMAGE_EXTS } from "../../lib/pdfIO";
  import { convertInWorker, disposePool } from "../../lib/imagePool";
  import { moveItem, sortable } from "../../lib/sortable";
  import PdfResult from "./PdfResult.svelte";
  import { onDestroy } from "svelte";

  let { incoming, onconsumed }: { incoming: string[]; onconsumed: () => void } = $props();

  let files = $state<{ path: string; name: string }[]>([]);
  let busy = $state(false);
  let out = $state<string[]>([]);
  let progress = $state(0);

  async function add(paths: string[]) {
    const list = await api.expandPaths(paths, IMAGE_EXTS);
    const have = new Set(files.map((f) => f.path));
    for (const p of list) if (!have.has(p)) files.push({ path: p, name: baseName(p) });
    out = [];
  }
  async function pick() {
    const r = await open({ multiple: true, filters: [{ name: "Pictures", extensions: IMAGE_EXTS }] });
    if (Array.isArray(r)) add(r);
  }
  $effect(() => { if (incoming.length) { const p = [...incoming]; onconsumed(); add(p); } });
  onDestroy(disposePool);

  const move = (from: number, to: number) => (files = moveItem(files, from, to));
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => { JSON.stringify([db.settings.pdf.pageSize, db.settings.pdf.orientation, db.settings.pdf.margin]); clearTimeout(timer); timer = setTimeout(() => saveSettings().catch(() => {}), 600); });

  /** JPEG/PNG go straight in; anything else (or a rotated phone photo) is converted first. */
  async function prepare(path: string): Promise<PdfImage> {
    const ext = extOf(path);
    const bytes = await api.readFile(path);
    if (ext === "png") return { bytes: new Uint8Array(bytes), kind: "png" };
    if ((ext === "jpg" || ext === "jpeg") && getOrientation(new Uint8Array(bytes)) === 1) return { bytes: new Uint8Array(bytes), kind: "jpg" };
    const asPng = ["webp", "gif", "bmp"].includes(ext);
    const r = await convertInWorker(0, bytes, ext, {
      format: asPng ? "png" : "jpg", quality: 92, strip: true, resize: "none", percent: 100, maxW: 0, maxH: 0, exactW: 0, exactH: 0, lock: true,
    });
    if (!r.ok) throw new Error(`${baseName(path)}: ${r.error}`);
    return { bytes: r.bytes, kind: asPng ? "png" : "jpg" };
  }

  async function run() {
    busy = true; out = []; progress = 0;
    try {
      const images: PdfImage[] = [];
      for (const f of files) { images.push(await prepare(f.path)); progress = images.length / files.length; }
      const bytes = await imagesToPdf(images, {
        pageSize: db.settings.pdf.pageSize, orientation: db.settings.pdf.orientation, marginMm: db.settings.pdf.margin,
      });
      out = [await saveNextTo(files[0].path, "_images.pdf", bytes)];
    } catch (e) { fail(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <div class="row">
    <button onclick={pick} disabled={busy}>Add pictures…</button>
    <span class="muted small">JPG, PNG, WebP, BMP, GIF, HEIC · drag rows to set the page order</span>
    {#if files.length}<button class="ghost right" onclick={() => { files = []; out = []; }}>Clear</button>{/if}
  </div>

  <div class="layout">
    {#if !files.length}
      <div class="dropzone" style="display:grid;place-items:center">Drop pictures or a folder here to turn them into one PDF.</div>
    {:else}
      <div class="card scroll list" use:sortable={{ item: ".irow", onMove: move }}>
        {#each files as f, i (f.path)}
          <div class="item irow" style="cursor:grab">
            <GripVertical size={16} /><span class="badge">{i + 1}</span>
            <div class="grow ellipsis" title={f.path}>{f.name}</div>
            <button class="icon ghost" disabled={i === 0} onclick={() => move(i, i - 1)}><ArrowUp size={15} /></button>
            <button class="icon ghost" disabled={i === files.length - 1} onclick={() => move(i, i + 1)}><ArrowDown size={15} /></button>
            <button class="icon ghost" onclick={() => (files = files.filter((x) => x !== f))}><X size={15} /></button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="card col">
      <label class="field">Page size
        <select bind:value={db.settings.pdf.pageSize}>
          <option value="A4">A4</option><option value="Letter">Letter</option><option value="fit">Same as the picture</option>
        </select>
      </label>
      <label class="field">Orientation
        <select bind:value={db.settings.pdf.orientation} disabled={db.settings.pdf.pageSize === "fit"}>
          <option value="portrait">Portrait</option><option value="landscape">Landscape</option><option value="auto">Match each picture</option>
        </select>
      </label>
      <label class="field">Margin: {db.settings.pdf.margin} mm<input type="range" min="0" max="30" bind:value={db.settings.pdf.margin} /></label>
    </div>
  </div>

  {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
  <div class="row"><button class="primary" disabled={!files.length || busy} onclick={run}>{busy ? "Creating…" : `Create PDF from ${files.length} picture${files.length === 1 ? "" : "s"}`}</button></div>
  <PdfResult paths={out} />
</div>

<style>
  .layout { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 250px; gap: 12px; }
  :global(.irow.drag-over) { outline: 2px solid var(--accent); }
  :global(.irow.dragging) { opacity: 0.5; }
</style>
