// pdf.js rendering, loaded only when a PDF tool needs it. The fonts, cmaps and wasm are files inside this module's own
// folder (`pdfjs/`), so PDFs render fully offline.
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import type { PDFDocumentProxy, PDFPageProxy, PDFWorker } from "pdfjs-dist";
import { makeWorker } from "../../../_shared/worker";

let mod: typeof import("pdfjs-dist") | null = null;
let worker: PDFWorker | null = null;

async function pdfjs() {
  if (!mod) {
    const m = await import("pdfjs-dist");
    // the module's page has no origin of its own, so pdf.js can't start its own worker: give it one (see _shared/worker.ts)
    worker = new m.PDFWorker({ port: await makeWorker(workerUrl) } as any);
    mod = m;
  }
  return mod;
}

export const closePdf = (d: PDFDocumentProxy | null) => d?.loadingTask.destroy();

const base = (p: string) => new URL(`./pdfjs/${p}/`, location.href).href;

export async function openPdf(bytes: ArrayBuffer | Uint8Array): Promise<PDFDocumentProxy> {
  const lib = await pdfjs();
  const data = new Uint8Array(bytes).slice(); // pdf.js takes ownership of the buffer
  return lib.getDocument({
    data,
    worker: worker!,
    standardFontDataUrl: base("standard_fonts"),
    cMapUrl: base("cmaps"),
    cMapPacked: true,
    wasmUrl: base("wasm"),
    iccUrl: base("iccs"),
  }).promise;
}

export async function renderPage(page: PDFPageProxy, scale: number, canvas: HTMLCanvasElement, white = true) {
  const vp = page.getViewport({ scale });
  canvas.width = Math.max(1, Math.ceil(vp.width));
  canvas.height = Math.max(1, Math.ceil(vp.height));
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Couldn't prepare the page for drawing.");
  if (white) {
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
  }
  await page.render({ canvas, canvasContext: ctx, viewport: vp }).promise;
}

export const canvasToBytes = (c: HTMLCanvasElement, type: "image/png" | "image/jpeg", quality = 0.9): Promise<Uint8Array> =>
  new Promise((res, rej) => c.toBlob((b) => (b ? b.arrayBuffer().then((a) => res(new Uint8Array(a))) : rej(new Error("Couldn't create the picture."))), type, quality));
