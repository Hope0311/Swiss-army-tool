<script lang="ts" module>
  // One page renders at a time so the window stays responsive on big PDFs.
  let chain: Promise<unknown> = Promise.resolve();
  const enqueue = (fn: () => Promise<void>) => (chain = chain.then(fn, fn));
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import type { PDFDocumentProxy } from "pdfjs-dist";
  import { renderPage } from "./lib/pdfRender";

  let { doc, index, rot = 0, size = 150 }: { doc: PDFDocumentProxy; index: number; rot?: number; size?: number } = $props();
  let canvas: HTMLCanvasElement | undefined = $state();
  let host: HTMLDivElement | undefined = $state();
  let ready = $state(false);
  let failed = $state(false);
  let cw = $state(0), ch = $state(0);

  const fit = $derived(rot % 180 && cw && ch ? Math.min(1, size / ch, size / cw) : 1);

  onMount(() => {
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        io.disconnect();
        enqueue(async () => {
          try {
            const page = await doc.getPage(index + 1);
            const base = page.getViewport({ scale: 1 });
            await renderPage(page, Math.min(2, (size * (window.devicePixelRatio || 1)) / Math.max(base.width, base.height)), canvas!);
            page.cleanup();
            ready = true;
          } catch {
            failed = true;
          }
        });
      },
      { rootMargin: "300px" },
    );
    io.observe(host!);
    return () => io.disconnect();
  });
</script>

<div class="th" bind:this={host} style="width:{size}px;height:{size}px">
  {#if failed}<span class="muted small">Can’t preview</span>{:else if !ready}<span class="muted small">…</span>{/if}
  <canvas aria-hidden="true" bind:this={canvas} bind:clientWidth={cw} bind:clientHeight={ch}
    style="max-width:{size}px;max-height:{size}px;transform:rotate({rot}deg) scale({fit});display:{ready ? 'block' : 'none'}"></canvas>
</div>

<style>
  .th { display: grid; place-items: center; overflow: hidden; background: var(--ok-panel-2); border-radius: var(--ok-radius); }
  canvas { box-shadow: 0 1px 4px rgba(0, 0, 0, 0.3); transition: transform 0.15s; pointer-events: none; background: #fff; }
</style>
