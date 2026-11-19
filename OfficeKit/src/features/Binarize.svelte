<script lang="ts">
  // Images ▸ Binarize: colour → pure black & white, with Otsu auto threshold, manual slider, invert and dither.
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import X from "lucide-svelte/icons/x";
  import { api, baseName, dirName, fmtSize, joinPath, msg, stemOf } from "../lib/ipc";
  import { db, saveSettings } from "../lib/data.svelte";
  import { drops, takeDrop, toast, fail } from "../lib/ui.svelte";
  import { binarize, encodeBmp, histogram, otsu, toGray, toRgba } from "../lib/binarize";

  const EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
  interface Item {
    path: string; name: string; status: "queued" | "working" | "done" | "error";
    out?: string; after?: number; error?: string; override?: number; menu?: boolean; thumb?: string; used?: number;
  }
  interface Decoded { w: number; h: number; gray: Uint8Array; otsu: number }

  let items = $state<Item[]>([]);
  let running = $state(false);
  let cancel = false;
  let selected = $state<Item | null>(null);
  const b = db.settings.binarize;

  // Remember last-used settings.
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    JSON.stringify(db.settings.binarize);
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => saveSettings().catch(() => {}), 500);
  });

  const done = $derived(items.filter((i) => i.status === "done" || i.status === "error").length);

  async function decode(path: string, maxSide = 0): Promise<Decoded> {
    const bytes = await api.readFile(path);
    let bmp: ImageBitmap;
    try { bmp = await createImageBitmap(new Blob([bytes])); } catch { throw new Error("This picture couldn't be opened (is it damaged?)."); }
    let w = bmp.width, h = bmp.height;
    if (maxSide && Math.max(w, h) > maxSide) { const f = maxSide / Math.max(w, h); w = Math.max(1, Math.round(w * f)); h = Math.max(1, Math.round(h * f)); }
    const c = new OffscreenCanvas(w, h);
    const ctx = c.getContext("2d")!;
    ctx.fillStyle = "white"; ctx.fillRect(0, 0, w, h);
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(bmp, 0, 0, w, h);
    bmp.close();
    const gray = toGray(ctx.getImageData(0, 0, w, h).data);
    return { w, h, gray, otsu: otsu(histogram(gray)) };
  }

  const thresholdFor = (d: Decoded, it?: Item) => it?.override ?? (b.mode === "auto" ? d.otsu : b.threshold);

  async function add(paths: string[]) {
    const files = await api.expandPaths(paths, EXTS);
    if (!files.length) { toast("No pictures found there. Supported: PNG, JPG, WebP, BMP, GIF.", { error: true }); return; }
    const have = new Set(items.map((i) => i.path));
    for (const p of files) if (!have.has(p)) items.push({ path: p, name: baseName(p), status: "queued" });
    if (!selected && items.length) select(items[0]);
    makeThumbs();
  }
  async function pickFiles() { const r = await open({ multiple: true, filters: [{ name: "Pictures", extensions: EXTS }] }); if (Array.isArray(r)) add(r); }
  async function pickFolder() { const r = await open({ directory: true }); if (typeof r === "string") add([r]); }
  async function pickOut() { const r = await open({ directory: true, title: "Save black & white pictures in…" }); if (typeof r === "string") b.toFolder = r; }

  $effect(() => { void drops.nonce; const p = takeDrop(); if (p) add(p); });

  // ---- thumbnails (small decoded copies, kept so the grid can re-threshold cheaply) ----
  const small = new Map<string, Decoded>();
  let thumbBusy = false;
  async function makeThumbs() {
    if (thumbBusy) return; thumbBusy = true;
    try {
      for (const it of items.slice()) {
        if (small.has(it.path)) continue;
        try { small.set(it.path, await decode(it.path, 220)); } catch (e) { it.status = "error"; it.error = msg(e); continue; }
        paintThumb(it);
        await new Promise((r) => setTimeout(r));
      }
    } finally { thumbBusy = false; }
  }
  function render(d: Decoded, thr: number): ImageData {
    const bw = binarize(d.gray, d.w, d.h, { threshold: thr, invert: b.invert, dither: b.dither });
    return new ImageData(toRgba(bw) as Uint8ClampedArray<ArrayBuffer>, d.w, d.h);
  }
  function paintThumb(it: Item) {
    const d = small.get(it.path); if (!d) return;
    const c = document.createElement("canvas"); c.width = d.w; c.height = d.h;
    c.getContext("2d")!.putImageData(render(d, thresholdFor(d, it)), 0, 0);
    it.thumb = c.toDataURL();
  }
  let thumbTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    // Re-threshold the grid when any setting changes.
    void b.mode; void b.threshold; void b.invert; void b.dither;
    clearTimeout(thumbTimer);
    thumbTimer = setTimeout(() => items.forEach(paintThumb), 80);
  });

  // ---- large preview ----
  let full = $state.raw<Decoded | null>(null);
  let origCanvas = $state<HTMLCanvasElement>();
  let bwCanvas = $state<HTMLCanvasElement>();
  let previewNote = $state("");
  let suggested = $state<number | null>(null);
  let zoom = $state(1), panX = $state(0), panY = $state(0);
  let previewToken = 0;

  async function select(it: Item) {
    selected = it;
    const tok = ++previewToken;
    previewNote = "Loading…"; full = null;
    try {
      const d = await decode(it.path, 2400);
      if (tok !== previewToken) return;
      full = d; suggested = d.otsu;
      zoom = 1; panX = 0; panY = 0;
      if (origCanvas) {
        origCanvas.width = d.w; origCanvas.height = d.h;
        const id = new ImageData(d.w, d.h);
        for (let i = 0; i < d.gray.length; i++) { id.data[i * 4] = id.data[i * 4 + 1] = id.data[i * 4 + 2] = d.gray[i]; id.data[i * 4 + 3] = 255; }
        origCanvas.getContext("2d")!.putImageData(id, 0, 0);
      }
      previewNote = "";
      drawBw();
    } catch (e) { if (tok === previewToken) previewNote = msg(e); }
  }
  let drawTimer: ReturnType<typeof setTimeout> | undefined;
  function drawBw() {
    if (!full || !bwCanvas) return;
    bwCanvas.width = full.w; bwCanvas.height = full.h;
    bwCanvas.getContext("2d")!.putImageData(render(full, thresholdFor(full, selected ?? undefined)), 0, 0);
  }
  $effect(() => {
    void b.mode; void b.threshold; void b.invert; void b.dither; void selected?.override;
    clearTimeout(drawTimer);
    drawTimer = setTimeout(drawBw, 50); // debounce so the slider stays smooth
  });

  const sliderValue = $derived(b.mode === "auto" ? (suggested ?? b.threshold) : b.threshold);
  function wheel(e: WheelEvent) { e.preventDefault(); zoom = Math.min(16, Math.max(0.2, zoom * (e.deltaY < 0 ? 1.15 : 1 / 1.15))); }
  let drag: { x: number; y: number } | null = null;
  const down = (e: PointerEvent) => { drag = { x: e.clientX - panX, y: e.clientY - panY }; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); };
  const move = (e: PointerEvent) => { if (drag) { panX = e.clientX - drag.x; panY = e.clientY - drag.y; } };
  const up = () => { drag = null; };

  onMount(() => { b.mode = "auto"; return () => { cancel = true; small.clear(); }; }); // always start on auto

  // ---- batch ----
  async function encode(bw: Uint8Array, w: number, h: number): Promise<{ bytes: Uint8Array; ext: string }> {
    if (b.format === "bmp" || b.format === "bmp1") return { bytes: encodeBmp(bw, w, h, b.format === "bmp1"), ext: "bmp" };
    const c = new OffscreenCanvas(w, h);
    c.getContext("2d")!.putImageData(new ImageData(toRgba(bw) as Uint8ClampedArray<ArrayBuffer>, w, h), 0, 0);
    const mime = { png: "image/png", jpg: "image/jpeg", webp: "image/webp" }[b.format];
    const blob = await c.convertToBlob({ type: mime, quality: 0.95 });
    return { bytes: new Uint8Array(await blob.arrayBuffer()), ext: b.format };
  }

  async function run() {
    const todo = items.filter((i) => i.status !== "done");
    if (!todo.length) return;
    running = true; cancel = false;
    todo.forEach((i) => { i.status = "queued"; i.error = undefined; });
    for (const it of todo) {
      if (cancel) break;
      it.status = "working";
      try {
        const d = await decode(it.path);
        const thr = thresholdFor(d, it);
        const bw = binarize(d.gray, d.w, d.h, { threshold: thr, invert: b.invert, dither: b.dither });
        const { bytes, ext } = await encode(bw, d.w, d.h);
        const dir = b.toFolder || dirName(it.path);
        const target = await api.uniquePath(joinPath(dir, `${stemOf(it.path)}_bw.${ext}`));
        it.out = await api.writeFile(target, bytes);
        it.after = bytes.byteLength; it.used = thr; it.status = "done";
      } catch (e) { it.status = "error"; it.error = msg(e); }
      await new Promise((r) => setTimeout(r)); // let the UI breathe between pictures
    }
    running = false;
    const ok = items.filter((i) => i.status === "done").length;
    const bad = items.filter((i) => i.status === "error").length;
    if (cancel) toast("Stopped.");
    else toast(bad ? `${ok} converted, ${bad} failed.` : `Saved ${ok} black & white picture${ok === 1 ? "" : "s"}.`, { error: bad > 0 });
  }
  const pending = $derived(items.filter((i) => i.status !== "done").length);
</script>

<div class="page-head sub">
  <span class="muted small">Colour → pure black &amp; white. Auto finds the best cutoff for each picture.</span>
  <div class="right row">
    <button onclick={pickFiles}>Add pictures…</button>
    <button onclick={pickFolder}>Add a folder…</button>
    {#if items.length && !running}<button class="ghost" onclick={() => { items = []; selected = null; full = null; small.clear(); }}>Clear list</button>{/if}
  </div>
</div>

<div class="layout">
  <section class="col" style="min-height:0">
    {#if !items.length}
      <div class="dropzone grow" style="display:grid;place-items:center">
        <div><strong style="font-size:16px;color:var(--text)">Drop pictures or a whole folder here</strong><br />or use “Add pictures…” above.</div>
      </div>
    {:else}
      <div class="card preview" role="img" aria-label="Preview"
        onwheel={wheel} onpointerdown={down} onpointermove={move} onpointerup={up}>
        {#if previewNote}<div class="note muted">{previewNote}</div>{/if}
        <div class="pair" style="transform:translate({panX}px,{panY}px) scale({zoom})">
          <figure><canvas bind:this={origCanvas}></canvas><figcaption>Original (grey)</figcaption></figure>
          <figure><canvas bind:this={bwCanvas}></canvas><figcaption>Black &amp; white, cutoff {full ? thresholdFor(full, selected ?? undefined) : "none"}</figcaption></figure>
        </div>
        <div class="zoombar row" role="toolbar" tabindex="-1" onpointerdown={(e) => e.stopPropagation()}>
          <button class="ghost small" onclick={() => (zoom = Math.min(16, zoom * 1.3))}>＋</button>
          <button class="ghost small" onclick={() => (zoom = Math.max(0.2, zoom / 1.3))}>－</button>
          <button class="ghost small" onclick={() => { zoom = 1; panX = 0; panY = 0; }}>Fit</button>
        </div>
      </div>

      {#if running || done}<div class="progress"><div style="width:{(100 * done) / items.length}%"></div></div>{/if}

      <div class="grid scroll">
        {#each items as it (it.path)}
          <div class="tile card" class:sel={selected === it}>
            <button class="thumb" onclick={() => select(it)} title={it.path}>
              {#if it.thumb}<img src={it.thumb} alt={it.name} />{:else}<span class="muted small">…</span>{/if}
            </button>
            <div class="ellipsis small" title={it.name}>{it.name}</div>
            <div class="small muted">
              {#if it.status === "done"}Saved, {fmtSize(it.after ?? 0)}, cutoff {it.used}
              {:else if it.status === "working"}Working…
              {:else if it.status === "error"}<span class="badge bad" title={it.error}>{it.error}</span>
              {:else if it.override !== undefined}Cutoff {it.override} (custom)
              {:else}Waiting{/if}
            </div>
            <div class="row">
              {#if it.out}
                <button class="ghost small" onclick={() => api.open(it.out!).catch(fail)}>Open</button>
                <button class="ghost small" onclick={() => api.reveal(it.out!).catch(fail)}>Folder</button>
              {:else if !running}
                <button class="ghost small" title="Options for this picture" onclick={() => (it.menu = !it.menu)}>…</button>
                <button class="icon ghost" title="Remove" onclick={() => { items = items.filter((x) => x !== it); small.delete(it.path); if (selected === it) selected = null; }}><X size={14} /></button>
              {/if}
            </div>
            {#if it.menu && !running}
              <div class="menu">
                <label class="field">Own cutoff (0–255)
                  <input type="number" min="0" max="255" value={it.override ?? ""} placeholder="use batch setting"
                    oninput={(e) => { const v = (e.currentTarget as HTMLInputElement).value; it.override = v === "" ? undefined : Math.min(255, Math.max(0, Math.round(+v))); paintThumb(it); }} />
                </label>
                <button class="ghost small" onclick={() => { it.override = undefined; paintThumb(it); }}>Use batch setting</button>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <aside class="card col opts scroll">
    <h2>Cutoff</h2>
    <label class="field">Cutoff: {sliderValue}{b.mode === "auto" ? " (auto)" : ""}
      <input type="range" min="0" max="255" value={sliderValue}
        oninput={(e) => { b.threshold = +(e.currentTarget as HTMLInputElement).value; b.mode = "manual"; }} />
    </label>
    {#if b.mode === "auto"}
      <span class="muted small">Starts on the best cutoff for each picture. Move the slider to set your own for the whole batch.</span>
    {:else}
      <button onclick={() => (b.mode = "auto")}>Back to auto{suggested !== null ? ` (${suggested})` : ""}</button>
      <span class="muted small">Your cutoff applies to every picture (except ones with their own). Anything darker than this turns black.</span>
    {/if}
    <label class="check"><input type="checkbox" bind:checked={b.invert} /> Invert (swap black and white)</label>
    <label class="check"><input type="checkbox" bind:checked={b.dither} /> Dither (halftone look, good for printing)</label>

    <h2>Save as</h2>
    <select bind:value={b.format}>
      <option value="png">PNG (recommended)</option>
      <option value="jpg">JPG</option>
      <option value="webp">WebP</option>
      <option value="bmp">BMP (8-bit grey)</option>
      <option value="bmp1">BMP (true 1-bit)</option>
    </select>
    {#if b.format === "bmp1"}<span class="muted small">Some viewers don’t show 1-bit BMPs well.</span>{/if}

    <h2>Save to</h2>
    <label class="check"><input type="radio" checked={!b.toFolder} onchange={() => (b.toFolder = "")} /> Next to the originals</label>
    <label class="check"><input type="radio" checked={!!b.toFolder} onchange={pickOut} /> A folder I choose</label>
    {#if b.toFolder}<div class="muted small ellipsis" title={b.toFolder}>{b.toFolder}</div>{/if}
    <span class="muted small">Files get “_bw” added to their name; nothing is overwritten.</span>

    <div class="row" style="margin-top:auto">
      {#if running}<button class="danger" onclick={() => (cancel = true)}>Stop</button>
      {:else}<button class="primary grow" disabled={!pending} onclick={run}>Make {pending || ""} picture{pending === 1 ? "" : "s"} black &amp; white</button>{/if}
    </div>
  </aside>
</div>

<style>
  .layout { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 312px; gap: var(--s-4); }
  .opts { gap: var(--s-3); min-height: 0; }
  .opts h2 { margin: var(--s-2) 0 0; }
  .grow { flex: 1; min-height: 0; }
  .sub { display: flex; align-items: center; gap: 12px; }
  .preview { position: relative; flex: 1; min-height: 160px; overflow: hidden; cursor: grab; touch-action: none; background: var(--bg-soft, transparent); }
  .pair { display: flex; gap: 12px; height: 100%; width: 100%; padding: 8px; box-sizing: border-box; transform-origin: center; }
  figure { margin: 0; flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: center; gap: 4px; }
  figure canvas { max-width: 100%; max-height: calc(100% - 22px); object-fit: contain; image-rendering: auto; background: var(--sheet); }
  figcaption { font-size: var(--t-xs); color: var(--muted); }
  .note { position: absolute; inset: 0; display: grid; place-items: center; }
  .zoombar { position: absolute; right: 8px; bottom: 8px; gap: 2px; background: var(--panel); border: 1px solid var(--border); border-radius: var(--s-2); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: var(--s-3); max-height: 38%; }
  .tile { padding: 8px; display: flex; flex-direction: column; gap: 4px; }
  .tile.sel { outline: 2px solid var(--accent); }
  .thumb { height: 90px; display: grid; place-items: center; padding: 0; background: var(--sheet); border: 1px solid var(--border); }
  .thumb img { max-width: 100%; max-height: 100%; }
  .menu { display: flex; flex-direction: column; gap: 4px; }
</style>
