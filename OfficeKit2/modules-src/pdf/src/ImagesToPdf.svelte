<script lang="ts">
  import Icon from "../../_shared/Icon.svelte";
  import { onDestroy, onMount } from "svelte";
  import { addUnique, pickSources, type Source } from "../../_shared/files";
  import { extOf, msg } from "../../_shared/format";
  import { saveOne } from "../../_shared/output";
  import { moveItem, sortable } from "../../_shared/sortable";
  import { convertInWorker, disposePool } from "../../_shared/img/imagePool";
  import { getOrientation } from "../../_shared/img/jpegExif";
  import { loadPrefs, savePrefs } from "../../_shared/prefs";
  import { imagesToPdf, type PdfImage } from "./lib/pdfOps";
  import { IMAGE_EXTS, isImage, plural } from "./lib/pdfIO";
  import Result from "./Result.svelte";

  let { incoming, onconsumed }: { incoming: Source[]; onconsumed: () => void } = $props();

  let files = $state.raw<Source[]>([]);
  let busy = $state(false);
  let out = $state<string[]>([]);
  let progress = $state(0);
  let error = $state("");
  let opts = $state({ pageSize: "A4" as "A4" | "Letter" | "fit", orientation: "portrait" as "portrait" | "landscape" | "auto", margin: 10 });
  let loaded = $state(false);

  onMount(() => { loadPrefs("images2pdf", opts).then((p) => { opts = p; loaded = true; }); });
  onDestroy(disposePool);
  $effect(() => { const v = $state.snapshot(opts); if (loaded) savePrefs("images2pdf", v); });

  function add(list: Source[]) {
    files = addUnique(files, list.filter((s) => isImage(s.name)));
    out = [];
  }
  async function pick() { add(await pickSources("Pictures", IMAGE_EXTS)); }
  $effect(() => { if (incoming.length) { const p = [...incoming]; onconsumed(); add(p); } });

  const move = (from: number, to: number) => (files = moveItem(files, from, to));

  /** JPEG/PNG go straight in; anything else (or a rotated phone photo) is converted first. */
  async function prepare(s: Source): Promise<PdfImage> {
    const ext = extOf(s.name);
    const bytes = await s.read();
    if (ext === "png") return { bytes, kind: "png" };
    if ((ext === "jpg" || ext === "jpeg") && getOrientation(bytes) === 1) return { bytes, kind: "jpg" };
    const asPng = ["webp", "gif", "bmp"].includes(ext);
    const copy = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
    const r = await convertInWorker(0, copy, ext, {
      format: asPng ? "png" : "jpg", quality: 92, strip: true, resize: "none", percent: 100, maxW: 0, maxH: 0, exactW: 0, exactH: 0, lock: true,
    });
    if (!r.ok) throw new Error(`${s.name}: ${r.error}`);
    return { bytes: r.bytes, kind: asPng ? "png" : "jpg" };
  }

  async function run() {
    busy = true; out = []; progress = 0; error = "";
    try {
      const images: PdfImage[] = [];
      for (const f of files) { images.push(await prepare(f)); progress = images.length / files.length; }
      const bytes = await imagesToPdf(images, { pageSize: opts.pageSize, orientation: opts.orientation, marginMm: opts.margin });
      const name = await saveOne("pictures.pdf", "PDF", "pdf", bytes);
      if (name) out = [name];
    } catch (e) { error = msg(e); } finally { busy = false; }
  }
</script>

<div class="col" style="min-height:0;flex:1">
  <div class="row">
    <button onclick={pick} disabled={busy}>Add pictures…</button>
    <span class="muted small">JPG, PNG, WebP, BMP, GIF, HEIC. Drag rows to set the page order</span>
    {#if files.length}<button class="ghost right" onclick={() => { files = []; out = []; }}>Clear</button>{/if}
  </div>

  <div class="layout" style="grid-template-columns:1fr 250px">
    {#if !files.length}
      <div class="dropzone">Drop pictures or a folder here to turn them into one PDF.</div>
    {:else}
      <div class="card scroll list" use:sortable={{ item: ".irow", onMove: move }}>
        {#each files as f, i (f.id)}
          <div class="item irow" style="cursor:grab">
            <span class="muted">⠿</span><span class="badge">{i + 1}</span>
            <div class="grow ellipsis" title={f.name}>{f.name}</div>
            <button class="icon ghost" disabled={i === 0} title="Move up" aria-label="Move up" onclick={() => move(i, i - 1)}><Icon name="up" /></button>
            <button class="icon ghost" disabled={i === files.length - 1} title="Move down" aria-label="Move down" onclick={() => move(i, i + 1)}><Icon name="down" /></button>
            <button class="icon ghost" title="Remove" aria-label="Remove" onclick={() => (files = files.filter((x) => x !== f))}><Icon name="x" /></button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="card col">
      <label class="field">Page size
        <select bind:value={opts.pageSize}><option value="A4">A4</option><option value="Letter">Letter</option><option value="fit">Same as the picture</option></select>
      </label>
      <label class="field">Orientation
        <select bind:value={opts.orientation} disabled={opts.pageSize === "fit"}>
          <option value="portrait">Portrait</option><option value="landscape">Landscape</option><option value="auto">Match each picture</option>
        </select>
      </label>
      <label class="field">Margin: {opts.margin} mm<input type="range" min="0" max="30" bind:value={opts.margin} /></label>
    </div>
  </div>

  {#if busy}<div class="progress"><div style="width:{progress * 100}%"></div></div>{/if}
  <div class="row"><button class="primary" disabled={!files.length || busy} onclick={run}>{busy ? "Creating…" : `Create PDF from ${plural(files.length, "picture")}`}</button></div>
  {#if error}<div class="warn-box small err">{error}</div>{/if}
  <Result names={out} />
</div>
