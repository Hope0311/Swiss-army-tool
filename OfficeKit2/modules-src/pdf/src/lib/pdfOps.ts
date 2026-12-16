// PDF editing helpers (pdf-lib, lazy-loaded). Page-range parsing is pure and unit-tested.

export type RangeResult = { ok: true; pages: number[] } | { ok: false; error: string };

/** "1-3, 5, 8-10" -> zero-based page indexes. Order is kept; out-of-range input is rejected with a plain message. */
export function parseRanges(spec: string, pageCount: number): RangeResult {
  const parts = spec.split(/[,;\s]+/).filter(Boolean);
  if (!parts.length) return { ok: false, error: "Type the pages you want, for example 1-3, 5, 8-10." };
  const pages: number[] = [];
  for (const part of parts) {
    const m = part.match(/^(\d+)(?:\s*[-–]\s*(\d+))?$/);
    if (!m) return { ok: false, error: `“${part}” isn't a page or range. Use numbers like 5 or 3-7.` };
    const a = Number(m[1]);
    const b = m[2] ? Number(m[2]) : a;
    if (a < 1 || b < 1) return { ok: false, error: "Page numbers start at 1." };
    if (a > pageCount || b > pageCount) return { ok: false, error: `This PDF has only ${pageCount} page${pageCount === 1 ? "" : "s"}.` };
    if (b < a) return { ok: false, error: `“${part}” goes backwards. Write it as ${b}-${a}.` };
    for (let p = a; p <= b; p++) pages.push(p - 1);
  }
  return { ok: true, pages };
}

/** Each comma-separated range becomes its own group (for "one file per range"). */
export function parseRangeGroups(spec: string, pageCount: number): { ok: true; groups: number[][] } | { ok: false; error: string } {
  const parts = spec.split(/[,;]+/).map((s) => s.trim()).filter(Boolean);
  const groups: number[][] = [];
  for (const p of parts) {
    const r = parseRanges(p, pageCount);
    if (!r.ok) return r;
    groups.push(r.pages);
  }
  if (!groups.length) return { ok: false, error: "Type the pages you want, for example 1-3, 5, 8-10." };
  return { ok: true, groups };
}

export function chunkPages(pageCount: number, n: number): number[][] {
  const size = Math.max(1, Math.floor(n));
  const out: number[][] = [];
  for (let i = 0; i < pageCount; i += size) out.push(Array.from({ length: Math.min(size, pageCount - i) }, (_, k) => i + k));
  return out;
}

export const singlePages = (pageCount: number): number[][] => Array.from({ length: pageCount }, (_, i) => [i]);

/** "report_pages_1-3" style label for a group of zero-based pages. */
export function groupLabel(g: number[]): string {
  if (g.length === 1) return `page_${g[0] + 1}`;
  const contiguous = g.every((p, i) => i === 0 || p === g[i - 1] + 1);
  return contiguous ? `pages_${g[0] + 1}-${g[g.length - 1] + 1}` : `pages_${g.map((p) => p + 1).join("_")}`;
}

// ---------------------------------------------------------------- pdf-lib wrappers

const lib = () => import("pdf-lib");

export class PdfError extends Error {}

export async function loadDoc(bytes: ArrayBuffer | Uint8Array) {
  const { PDFDocument } = await lib();
  try {
    return await PDFDocument.load(bytes);
  } catch (e) {
    const m = e instanceof Error ? e.message : "";
    if (/encrypt/i.test(m)) throw new PdfError("This PDF is password-protected. Remove the password first, then try again.");
    throw new PdfError("This file couldn't be read as a PDF (it may be damaged).");
  }
}

export async function pageCountOf(bytes: ArrayBuffer | Uint8Array): Promise<number> {
  return (await loadDoc(bytes)).getPageCount();
}

export async function mergePdfs(files: (ArrayBuffer | Uint8Array)[]): Promise<Uint8Array> {
  const { PDFDocument } = await lib();
  const out = await PDFDocument.create();
  for (const f of files) {
    const src = await loadDoc(f);
    const pages = await out.copyPages(src, src.getPageIndices());
    pages.forEach((p) => out.addPage(p));
  }
  return out.save();
}

/** Build a PDF from selected pages of one source, with optional extra rotation per output page. */
export async function extractPages(bytes: ArrayBuffer | Uint8Array, pages: { index: number; rotate?: number }[]): Promise<Uint8Array> {
  const { PDFDocument, degrees } = await lib();
  const src = await loadDoc(bytes);
  const out = await PDFDocument.create();
  const copies = await out.copyPages(src, pages.map((p) => p.index));
  copies.forEach((page, i) => {
    const extra = pages[i].rotate ?? 0;
    if (extra) page.setRotation(degrees((((page.getRotation().angle + extra) % 360) + 360) % 360));
    out.addPage(page);
  });
  return out.save();
}

export interface ImagePdfOpts {
  pageSize: "A4" | "Letter" | "fit";
  orientation: "portrait" | "landscape" | "auto";
  marginMm: number;
}
export interface PdfImage { bytes: Uint8Array; kind: "jpg" | "png" }

const PAGE: Record<"A4" | "Letter", [number, number]> = { A4: [595.28, 841.89], Letter: [612, 792] };
const MM = 72 / 25.4;

/** Pure layout: where an image of (iw x ih) goes on its page. */
export function layoutImage(iw: number, ih: number, o: ImagePdfOpts): { pw: number; ph: number; x: number; y: number; w: number; h: number } {
  const m = Math.max(0, o.marginMm) * MM;
  if (o.pageSize === "fit") {
    const w = iw * 0.75, h = ih * 0.75; // 96 dpi pixels -> points
    return { pw: w + 2 * m, ph: h + 2 * m, x: m, y: m, w, h };
  }
  let [pw, ph] = PAGE[o.pageSize];
  const landscape = o.orientation === "landscape" || (o.orientation === "auto" && iw > ih);
  if (landscape) [pw, ph] = [ph, pw];
  const aw = Math.max(1, pw - 2 * m), ah = Math.max(1, ph - 2 * m);
  const f = Math.min(aw / iw, ah / ih);
  const w = iw * f, h = ih * f;
  return { pw, ph, x: (pw - w) / 2, y: (ph - h) / 2, w, h };
}

export async function imagesToPdf(images: PdfImage[], o: ImagePdfOpts): Promise<Uint8Array> {
  const { PDFDocument } = await lib();
  const out = await PDFDocument.create();
  for (const im of images) {
    const emb = im.kind === "png" ? await out.embedPng(im.bytes) : await out.embedJpg(im.bytes);
    const l = layoutImage(emb.width, emb.height, o);
    const page = out.addPage([l.pw, l.ph]);
    page.drawImage(emb, { x: l.x, y: l.y, width: l.w, height: l.h });
  }
  return out.save();
}

/** Rebuild a PDF out of already-rendered page images (used by "Reduce size"). */
export async function pdfFromJpegPages(pages: { jpeg: Uint8Array; wPt: number; hPt: number }[]): Promise<Uint8Array> {
  const { PDFDocument } = await lib();
  const out = await PDFDocument.create();
  for (const p of pages) {
    const img = await out.embedJpg(p.jpeg);
    const page = out.addPage([p.wPt, p.hPt]);
    page.drawImage(img, { x: 0, y: 0, width: p.wPt, height: p.hPt });
  }
  return out.save();
}
