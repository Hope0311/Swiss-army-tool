// Runs in a Web Worker so converting big photos never freezes the window.
import { targetSize, type ResizeOpts } from "./imageMath";
import { extractExif, injectExif, resetOrientation } from "./jpegExif";

export interface JobOpts extends ResizeOpts {
  format: "jpg" | "png" | "webp";
  quality: number;
  strip: boolean;
}
export interface JobMsg { id: number; bytes: ArrayBuffer; ext: string; opts: JobOpts }
export type JobResult =
  | { id: number; ok: true; bytes: Uint8Array<ArrayBufferLike>; w: number; h: number }
  | { id: number; ok: false; error: string };

let heif: any = null;
async function decodeHeic(bytes: Uint8Array): Promise<ImageBitmap> {
  if (!heif) {
    // Loaded only when a HEIC/HEIF file is converted.
    const mod = await import("libheif-js/libheif-wasm/libheif-bundle.mjs");
    heif = mod.default();
  }
  const images = new heif.HeifDecoder().decode(bytes);
  if (!images?.length) throw new Error("This HEIC file couldn't be read.");
  const img = images[0];
  const w = img.get_width(), h = img.get_height();
  const data = new ImageData(w, h);
  await new Promise<void>((res, rej) => img.display(data, (r: unknown) => (r ? res() : rej(new Error("This HEIC file couldn't be decoded.")))));
  return createImageBitmap(data);
}

const MIME = { jpg: "image/jpeg", png: "image/png", webp: "image/webp" } as const;

async function convert(m: JobMsg): Promise<{ bytes: Uint8Array; w: number; h: number }> {
  const src = new Uint8Array(m.bytes);
  const ext = m.ext.toLowerCase();
  let bmp: ImageBitmap;
  try {
    bmp = ext === "heic" || ext === "heif" ? await decodeHeic(src) : await createImageBitmap(new Blob([src]));
  } catch (e) {
    throw e instanceof Error && /HEIC/.test(e.message) ? e : new Error("This picture couldn't be opened (is it damaged?).");
  }
  const { w, h } = targetSize(bmp.width, bmp.height, m.opts);
  const canvas = new OffscreenCanvas(w, h);
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Couldn't prepare the image.");
  if (m.opts.format === "jpg") { ctx.fillStyle = "#ffffff"; ctx.fillRect(0, 0, w, h); }
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(bmp, 0, 0, w, h);
  bmp.close();
  const blob = await canvas.convertToBlob({ type: MIME[m.opts.format], quality: Math.min(1, Math.max(0.05, m.opts.quality / 100)) });
  let out: Uint8Array<ArrayBufferLike> = new Uint8Array(await blob.arrayBuffer());
  if (!m.opts.strip && m.opts.format === "jpg" && (ext === "jpg" || ext === "jpeg")) {
    const exif = extractExif(src);
    if (exif) out = injectExif(out, resetOrientation(exif));
  }
  return { bytes: out, w, h };
}

self.onmessage = async (e: MessageEvent<JobMsg>) => {
  const id = e.data.id;
  try {
    const r = await convert(e.data);
    (self as unknown as Worker).postMessage({ id, ok: true, ...r } satisfies JobResult, [r.bytes.buffer as ArrayBuffer]);
  } catch (err) {
    (self as unknown as Worker).postMessage({ id, ok: false, error: err instanceof Error ? err.message : String(err) } satisfies JobResult);
  }
};
