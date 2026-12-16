import type { Source } from "../../../_shared/files";
import { pageCountOf } from "./pdfOps";

export interface Loaded {
  src: Source;
  name: string;
  bytes: Uint8Array;
  pages: number;
}

export async function loadPdf(src: Source): Promise<Loaded> {
  const bytes = await src.read();
  const pages = await pageCountOf(bytes);
  return { src, name: src.name, bytes, pages };
}

export const isPdf = (name: string) => /\.pdf$/i.test(name);
export const IMAGE_EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];
export const isImage = (name: string) => IMAGE_EXTS.includes((name.match(/\.([^.\\/]+)$/)?.[1] ?? "").toLowerCase());

export const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
