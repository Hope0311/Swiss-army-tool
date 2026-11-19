<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import X from "lucide-svelte/icons/x";
  import { api, baseName, dirName, extOf, fmtSize, joinPath, msg, stemOf } from "../lib/ipc";
  import { db, saveSettings } from "../lib/data.svelte";
  import { drops, takeDrop, toast, fail } from "../lib/ui.svelte";
  import Binarize from "./Binarize.svelte";
  import { convertInWorker, disposePool, poolSize } from "../lib/imagePool";

  const EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];
  interface Item { path: string; name: string; before: number; status: "queued" | "working" | "done" | "error"; out?: string; after?: number; error?: string; dims?: string }

  let items = $state<Item[]>([]);
  let mode = $state<"convert" | "binarize">("convert");
  let running = $state(false);
  let cancel = false;
  const s = db.settings;

  const done = $derived(items.filter((i) => i.status === "done" || i.status === "error").length);
  const totalBefore = $derived(items.filter((i) => i.status === "done").reduce((a, i) => a + i.before, 0));
  const totalAfter = $derived(items.filter((i) => i.status === "done").reduce((a, i) => a + (i.after ?? 0), 0));

  // Remember the last-used settings.
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    JSON.stringify(db.settings.image);
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => saveSettings().catch(() => {}), 500);
  });

  async function add(paths: string[]) {
    const files = await api.expandPaths(paths, EXTS);
    if (!files.length) { toast("No pictures found there. Supported: PNG, JPG, WebP, BMP, GIF, HEIC.", { error: true }); return; }
    const have = new Set(items.map((i) => i.path));
    for (const p of files) if (!have.has(p)) items.push({ path: p, name: baseName(p), before: 0, status: "queued" });
  }
  async function pickFiles() {
    const r = await open({ multiple: true, filters: [{ name: "Pictures", extensions: EXTS }] });
    if (Array.isArray(r)) add(r);
  }
  async function pickFolder() {
    const r = await open({ directory: true });
    if (typeof r === "string") add([r]);
  }
  async function pickOut() {
    const r = await open({ directory: true, title: "Save converted pictures in…" });
    if (typeof r === "string") db.settings.image.toFolder = r;
  }

  $effect(() => { if (mode !== "convert") return; void drops.nonce; const p = takeDrop(); if (p) add(p); });
  onMount(() => () => { cancel = true; disposePool(); });

  async function run() {
    const todo = items.filter((i) => i.status !== "done");
    if (!todo.length) return;
    running = true; cancel = false;
    todo.forEach((i) => { i.status = "queued"; i.error = undefined; });
    const o = $state.snapshot(db.settings.image);
    const lanes = poolSize();
    let cursor = 0;
    const lane = async (slot: number) => {
      while (!cancel) {
        const it = todo[cursor++];
        if (!it) return;
        it.status = "working";
        try {
          const bytes = await api.readFile(it.path);
          it.before = bytes.byteLength;
          const r = await convertInWorker(slot, bytes, extOf(it.path), o);
          if (!r.ok) throw new Error(r.error);
          const dir = o.toFolder || dirName(it.path);
          const target = await api.uniquePath(joinPath(dir, `${stemOf(it.path)}_converted.${o.format}`));
          it.out = await api.writeFile(target, r.bytes);
          it.after = r.bytes.byteLength;
          it.dims = `${r.w}×${r.h}`;
          it.status = "done";
        } catch (e) { it.status = "error"; it.error = msg(e); }
      }
    };
    await Promise.all(Array.from({ length: lanes }, (_, i) => lane(i)));
    running = false;
    const ok = items.filter((i) => i.status === "done").length;
    const bad = items.filter((i) => i.status === "error").length;
    if (cancel) toast("Stopped.");
    else toast(bad ? `${ok} converted, ${bad} failed.` : `Converted ${ok} picture${ok === 1 ? "" : "s"}.`, { error: bad > 0 });
  }
  const pct = (a: number, b: number) => (b ? `${a <= b ? "−" : "+"}${Math.abs(Math.round(100 - (100 * a) / b))}%` : "");
</script>

<div class="page">
  <div class="page-head">
    <h1>{mode === "convert" ? "Image converter" : "Black & white"}</h1>
    <div class="row">
      <button class="chip" class:on={mode === "convert"} disabled={running} onclick={() => (mode = "convert")}>Convert</button>
      <button class="chip" class:on={mode === "binarize"} disabled={running} onclick={() => (mode = "binarize")}>Binarize</button>
    </div>
    {#if mode === "convert"}
    <span class="muted small">Reads PNG, JPG, WebP, BMP, GIF and HEIC. Saves PNG, JPG or WebP.</span>
    <div class="right row">
      <button onclick={pickFiles}>Add pictures…</button>
      <button onclick={pickFolder}>Add a folder…</button>
      {#if items.length && !running}<button class="ghost" onclick={() => (items = [])}>Clear list</button>{/if}
    </div>
    {/if}
  </div>

  {#if mode === "binarize"}
    <Binarize />
  {:else}
  <div class="layout">
    <section class="col" style="min-height:0">
      {#if !items.length}
        <div class="dropzone grow" style="display:grid;place-items:center">
          <div><strong style="font-size:16px;color:var(--text)">Drop pictures or a whole folder here</strong><br />or use “Add pictures…” above. HEIC photos from iPhones work too.</div>
        </div>
      {:else}
        {#if running || done}
          <div class="progress"><div style="width:{(100 * done) / items.length}%"></div></div>
        {/if}
        <div class="card scroll grow">
          <table>
            <thead><tr><th>Picture</th><th>Before</th><th>After</th><th></th></tr></thead>
            <tbody>
              {#each items as it (it.path)}
                <tr>
                  <td class="ellipsis" style="max-width:260px" title={it.path}>{it.name}</td>
                  <td>{it.before ? fmtSize(it.before) : "none"}</td>
                  <td>
                    {#if it.status === "done"}{fmtSize(it.after ?? 0)} <span class="muted small">{pct(it.after ?? 0, it.before)}, {it.dims}</span>
                    {:else if it.status === "working"}Working…
                    {:else if it.status === "error"}<span class="badge bad" title={it.error}>{it.error}</span>
                    {:else}<span class="muted">Waiting</span>{/if}
                  </td>
                  <td style="white-space:nowrap">
                    {#if it.out}<button class="ghost small" onclick={() => api.open(it.out!).catch(fail)}>Open</button><button class="ghost small" onclick={() => api.reveal(it.out!).catch(fail)}>Show in folder</button>
                    {:else if !running}<button class="icon ghost" title="Remove" onclick={() => (items = items.filter((x) => x !== it))}><X size={14} /></button>{/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if totalBefore}<div class="muted">Total: {fmtSize(totalBefore)} down to <strong style="color:var(--text)">{fmtSize(totalAfter)}</strong> ({pct(totalAfter, totalBefore)})</div>{/if}
      {/if}
    </section>

    <aside class="card col opts scroll">
      <h2>Convert to</h2>
      <div class="row">
        {#each [["jpg", "JPG"], ["png", "PNG"], ["webp", "WebP"]] as [v, l]}
          <button class="chip" class:on={s.image.format === v} onclick={() => (db.settings.image.format = v as "jpg")}>{l}</button>
        {/each}
      </div>
      {#if db.settings.image.format !== "png"}
        <label class="field">Quality: {db.settings.image.quality}%
          <input type="range" min="30" max="100" bind:value={db.settings.image.quality} />
        </label>
      {/if}

      <h2>Size</h2>
      <select bind:value={db.settings.image.resize}>
        <option value="none">Keep original size</option>
        <option value="percent">Scale by percentage</option>
        <option value="max">Limit width / height</option>
        <option value="exact">Exact size</option>
      </select>
      {#if db.settings.image.resize === "percent"}
        <label class="field">Percent<input type="number" min="1" max="400" bind:value={db.settings.image.percent} /></label>
      {:else if db.settings.image.resize === "max"}
        <div class="row"><label class="field grow">Max width<input type="number" min="0" bind:value={db.settings.image.maxW} /></label>
          <label class="field grow">Max height<input type="number" min="0" bind:value={db.settings.image.maxH} /></label></div>
        <span class="muted small">Pictures are shrunk to fit; smaller ones aren't enlarged. 0 = no limit.</span>
      {:else if db.settings.image.resize === "exact"}
        <div class="row"><label class="field grow">Width<input type="number" min="1" bind:value={db.settings.image.exactW} /></label>
          <label class="field grow">Height<input type="number" min="1" bind:value={db.settings.image.exactH} /></label></div>
        <label class="check"><input type="checkbox" bind:checked={db.settings.image.lock} /> Keep proportions (fit inside)</label>
      {/if}

      <label class="check"><input type="checkbox" bind:checked={db.settings.image.strip} /> Remove camera info &amp; location (metadata)</label>
      {#if !db.settings.image.strip}<span class="muted small">Camera info is only kept when a JPG stays a JPG.</span>{/if}

      <h2>Save to</h2>
      <label class="check"><input type="radio" checked={!db.settings.image.toFolder} onchange={() => (db.settings.image.toFolder = "")} /> Next to the originals</label>
      <label class="check"><input type="radio" checked={!!db.settings.image.toFolder} onchange={pickOut} /> A folder I choose</label>
      {#if db.settings.image.toFolder}<div class="muted small ellipsis" title={db.settings.image.toFolder}>{db.settings.image.toFolder}</div>{/if}
      <span class="muted small">Files get “_converted” added to their name; nothing is overwritten.</span>

      <div class="row" style="margin-top:auto">
        {#if running}<button class="danger" onclick={() => (cancel = true)}>Stop</button>
        {:else}<button class="primary grow" disabled={!items.some((i) => i.status !== "done")} onclick={run}>
          Convert {items.filter((i) => i.status !== "done").length || ""} picture{items.filter((i) => i.status !== "done").length === 1 ? "" : "s"}</button>{/if}
      </div>
    </aside>
  </div>
  {/if}
</div>

<style>
  .layout { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 312px; gap: var(--s-4); }
  .opts { gap: var(--s-3); min-height: 0; }
  .opts h2 { margin: var(--s-2) 0 0; }
  .grow { flex: 1; min-height: 0; }
</style>
