<script lang="ts">
  import Icon from "../../_shared/Icon.svelte";
  import { onMount } from "svelte";
  import { pickSources, type Source } from "../../_shared/files";
  import { cleanName, extOf, fmtSize, msg, pct, stemOf } from "../../_shared/format";
  import { Cancelled, chooseFolder, outputFolder, saveToFolder } from "../../_shared/output";
  import { convertInWorker, disposePool, poolSize } from "../../_shared/img/imagePool";
  import type { JobOpts } from "../../_shared/img/imageWorker";
  import { loadPrefs, savePrefs } from "../../_shared/prefs";

  interface Item {
    src: Source;
    status: "queued" | "working" | "done" | "error";
    saved?: string;
    after?: number;
    dims?: string;
    error?: string;
  }
  const DEFAULTS: JobOpts = { format: "jpg", quality: 85, resize: "none", percent: 50, maxW: 1920, maxH: 1080, exactW: 1920, exactH: 1080, lock: true, strip: true };

  let { busy = $bindable(false) }: { busy?: boolean } = $props();
  let items = $state<Item[]>([]);
  let opts = $state<JobOpts>({ ...DEFAULTS });
  let loaded = $state(false);
  let cancel = false;
  let message = $state("");

  const EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];
  const pending = $derived(items.filter((i) => i.status !== "done"));
  const done = $derived(items.filter((i) => i.status === "done" || i.status === "error").length);
  const totalBefore = $derived(items.filter((i) => i.status === "done").reduce((a, i) => a + i.src.size, 0));
  const totalAfter = $derived(items.filter((i) => i.status === "done").reduce((a, i) => a + (i.after ?? 0), 0));

  onMount(() => {
    loadPrefs("convert", DEFAULTS).then((p) => {
      opts = p;
      loaded = true;
    });
    return () => {
      cancel = true;
      disposePool();
    };
  });
  $effect(() => {
    const snapshot = $state.snapshot(opts);
    if (loaded) savePrefs("convert", snapshot);
  });

  export function add(files: Source[]) {
    message = "";
    const have = new Set(items.map((i) => i.src.id));
    for (const f of files) {
      if (have.has(f.id)) continue;
      have.add(f.id);
      items.push({ src: f, status: "queued" });
    }
  }
  async function pick() {
    try {
      add(await pickSources("Pictures", EXTS));
    } catch (e) {
      message = `Couldn't open the picture chooser: ${msg(e)}`;
    }
  }

  async function pickFolder() {
    try {
      await chooseFolder();
    } catch (e) {
      message = `Couldn't open the folder chooser: ${msg(e)}`;
    }
  }

  async function run() {
    const todo = pending;
    if (!todo.length) return;
    message = "";
    // ask for the folder once, up front, so a batch never shows several dialogs
    try {
      if (!$outputFolder && !(await chooseFolder())) return;
    } catch (e) {
      message = `Couldn't open the folder chooser: ${msg(e)}`;
      return;
    }
    busy = true;
    cancel = false;
    todo.forEach((i) => {
      i.status = "queued";
      i.error = undefined;
    });
    const o = $state.snapshot(opts);
    let cursor = 0;
    const lane = async (slot: number) => {
      while (!cancel) {
        const it = todo[cursor++];
        if (!it) return;
        it.status = "working";
        try {
          const bytes = await it.src.read();
          const r = await convertInWorker(slot, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer, extOf(it.src.name), o);
          if (!r.ok) throw new Error(r.error);
          it.saved = await saveToFolder(cleanName(`${stemOf(it.src.name)}_converted.${o.format}`), r.bytes);
          it.after = r.bytes.byteLength;
          it.dims = `${r.w}×${r.h}`;
          it.status = "done";
        } catch (e) {
          if (e instanceof Cancelled) cancel = true;
          it.status = e instanceof Cancelled ? "queued" : "error";
          if (!(e instanceof Cancelled)) it.error = msg(e);
        }
      }
    };
    try {
      await Promise.all(Array.from({ length: await poolSize() }, (_, i) => lane(i)));
    } catch (e) {
      cancel = true;
      todo.forEach((i) => { if (i.status === "working" || i.status === "queued") { i.status = "error"; i.error = msg(e); } });
    } finally {
      busy = false;
    }
    const ok_ = items.filter((i) => i.status === "done").length;
    const bad = items.filter((i) => i.status === "error").length;
    message = cancel ? "Stopped." : bad ? `${ok_} converted, ${bad} failed.` : `Converted ${ok_} picture${ok_ === 1 ? "" : "s"}.`;
  }
</script>

<div class="row">
  <button onclick={pick} disabled={busy}>Add pictures…</button>
  <span class="muted small">PNG, JPG, WebP, BMP, GIF and HEIC (iPhone photos). You can also drop pictures or a whole folder here.</span>
  {#if items.length && !busy}<button class="ghost right" onclick={() => (items = [])}>Clear list</button>{/if}
</div>

<div class="layout">
  <section class="col" style="min-height:0">
    {#if !items.length}
      <div class="dropzone grow"><div><strong>Drop pictures or a whole folder here</strong>or use “Add pictures…” above.</div></div>
    {:else}
      {#if busy || done}<div class="progress"><div style="width:{(100 * done) / items.length}%"></div></div>{/if}
      <div class="card scroll grow">
        <table>
          <thead><tr><th>Picture</th><th>Before</th><th>After</th><th></th></tr></thead>
          <tbody>
            {#each items as it (it.src.id)}
              <tr>
                <td class="ellipsis" style="max-width:240px" title={it.src.name}>{it.src.name}</td>
                <td>{fmtSize(it.src.size)}</td>
                <td>
                  {#if it.status === "done"}{fmtSize(it.after ?? 0)} <span class="muted small">{pct(it.after ?? 0, it.src.size)}, {it.dims}</span><div class="muted small ellipsis" title={it.saved}>Saved as {it.saved}</div>
                  {:else if it.status === "working"}Working…
                  {:else if it.status === "error"}<span class="badge danger" title={it.error}>{it.error}</span>
                  {:else}<span class="muted">Waiting</span>{/if}
                </td>
                <td style="white-space:nowrap">
                  {#if !busy && it.status !== "done"}<button class="icon ghost" title="Remove" aria-label="Remove picture" onclick={() => (items = items.filter((x) => x !== it))}><Icon name="x" /></button>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if totalBefore}<div class="muted">Total: {fmtSize(totalBefore)} down to <strong style="color:var(--ok-text)">{fmtSize(totalAfter)}</strong> ({pct(totalAfter, totalBefore)})</div>{/if}
    {/if}
    {#if message}<div class="done-box small">{message}{#if $outputFolder} Files are in the folder “{$outputFolder.name}”.{/if}</div>{/if}
  </section>

  <aside class="card opts">
    <h2>Convert to</h2>
    <div class="row">
      {#each [["jpg", "JPG"], ["png", "PNG"], ["webp", "WebP"]] as [v, l]}
        <button class="chip" class:on={opts.format === v} onclick={() => (opts.format = v as "jpg")}>{l}</button>
      {/each}
    </div>
    {#if opts.format !== "png"}
      <label class="field">Quality: {opts.quality}%<input type="range" min="30" max="100" bind:value={opts.quality} /></label>
    {/if}

    <h2>Size</h2>
    <select bind:value={opts.resize}>
      <option value="none">Keep original size</option>
      <option value="percent">Scale by percentage</option>
      <option value="max">Limit width / height</option>
      <option value="exact">Exact size</option>
    </select>
    {#if opts.resize === "percent"}
      <label class="field">Percent<input type="number" min="1" max="400" bind:value={opts.percent} /></label>
    {:else if opts.resize === "max"}
      <div class="row">
        <label class="field grow">Max width<input type="number" min="0" bind:value={opts.maxW} /></label>
        <label class="field grow">Max height<input type="number" min="0" bind:value={opts.maxH} /></label>
      </div>
      <span class="muted small">Pictures are shrunk to fit; smaller ones aren't enlarged. 0 = no limit.</span>
    {:else if opts.resize === "exact"}
      <div class="row">
        <label class="field grow">Width<input type="number" min="1" bind:value={opts.exactW} /></label>
        <label class="field grow">Height<input type="number" min="1" bind:value={opts.exactH} /></label>
      </div>
      <label class="check"><input type="checkbox" bind:checked={opts.lock} /> Keep proportions (fit inside)</label>
    {/if}

    <label class="check"><input type="checkbox" bind:checked={opts.strip} /> Remove camera info &amp; location (metadata)</label>
    {#if !opts.strip}<span class="muted small">Camera info is only kept when a JPG stays a JPG.</span>{/if}

    <h2>Save to</h2>
    <div class="row">
      <span class="grow ellipsis" title={$outputFolder?.name}>{$outputFolder ? $outputFolder.name : "No folder chosen yet"}</span>
      <button onclick={pickFolder} disabled={busy}>{$outputFolder ? "Change…" : "Choose…"}</button>
    </div>
    <span class="muted small">Files get “_converted” added to their name; nothing is overwritten.</span>

    <div class="row" style="margin-top:auto">
      {#if busy}<button class="danger" onclick={() => (cancel = true)}>Stop</button>
      {:else}<button class="primary grow" disabled={!pending.length} onclick={run}>Convert {pending.length || ""} picture{pending.length === 1 ? "" : "s"}</button>{/if}
    </div>
  </aside>
</div>
