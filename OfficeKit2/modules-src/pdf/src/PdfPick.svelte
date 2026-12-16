<script lang="ts">
  import { pickSources, type Source } from "../../_shared/files";
  import { fmtSize, msg } from "../../_shared/format";
  import { isPdf, loadPdf, plural, type Loaded } from "./lib/pdfIO";

  let { src = $bindable(), onloaded, incoming, onconsumed }: {
    src: Loaded | null;
    onloaded?: (l: Loaded) => void;
    incoming: Source[];
    onconsumed: () => void;
  } = $props();

  let busy = $state(false);
  let error = $state("");

  async function load(s: Source) {
    busy = true;
    error = "";
    try {
      const l = await loadPdf(s);
      src = l;
      onloaded?.(l);
    } catch (e) {
      error = `${s.name}: ${msg(e)}`;
    } finally {
      busy = false;
    }
  }
  async function pick() {
    const [first] = await pickSources("PDF", ["pdf"], false);
    if (first) load(first);
  }
  $effect(() => {
    if (incoming.length) {
      const first = incoming.find((s) => isPdf(s.name));
      onconsumed();
      if (first) load(first);
    }
  });
</script>

{#if src}
  <div class="card row">
    <strong class="ellipsis" title={src.name}>{src.name}</strong>
    <span class="muted small">{plural(src.pages, "page")}, {fmtSize(src.bytes.byteLength)}</span>
    <button class="right" onclick={pick} disabled={busy}>Choose another…</button>
  </div>
{:else}
  <div class="dropzone">
    <div>
      <p>{busy ? "Opening…" : "Drop a PDF here, or"}</p>
      <button class="primary" onclick={pick} disabled={busy}>Choose a PDF…</button>
    </div>
  </div>
{/if}
{#if error}<div class="warn-box small err">{error}</div>{/if}
