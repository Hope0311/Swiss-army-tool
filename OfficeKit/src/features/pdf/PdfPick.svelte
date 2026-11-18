<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { fmtSize } from "../../lib/ipc";
  import { fail } from "../../lib/ui.svelte";
  import { loadPdf, isPdf, type Loaded } from "../../lib/pdfIO";

  let { src = $bindable(), onloaded, incoming, onconsumed }: {
    src: Loaded | null; onloaded?: (l: Loaded) => void; incoming: string[]; onconsumed: () => void;
  } = $props();

  let busy = $state(false);
  async function load(path: string) {
    busy = true;
    try { const l = await loadPdf(path); src = l; onloaded?.(l); } catch (e) { fail(e); } finally { busy = false; }
  }
  async function pick() {
    const p = await open({ filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof p === "string") load(p);
  }
  $effect(() => {
    if (incoming.length) {
      const first = incoming.find(isPdf);
      onconsumed();
      if (first) load(first);
    }
  });
</script>

{#if src}
  <div class="card row">
    <strong class="ellipsis" title={src.path}>{src.name}</strong>
    <span class="muted small">{src.pages} page{src.pages === 1 ? "" : "s"} · {fmtSize(src.bytes.byteLength)}</span>
    <button class="right" onclick={pick} disabled={busy}>Choose another…</button>
  </div>
{:else}
  <div class="dropzone">
    <p style="margin-bottom:10px">{busy ? "Opening…" : "Drop a PDF here, or"}</p>
    <button class="primary" onclick={pick} disabled={busy}>Choose a PDF…</button>
  </div>
{/if}
