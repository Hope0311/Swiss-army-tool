import { api, baseName, dirName, stemOf, joinPath } from "./ipc";
import { db } from "./data.svelte";
import { pageCountOf } from "./pdfOps";

export interface Loaded { path: string; name: string; bytes: ArrayBuffer; pages: number }

export async function loadPdf(path: string): Promise<Loaded> {
  const bytes = await api.readFile(path);
  const pages = await pageCountOf(bytes);
  return { path, name: baseName(path), bytes, pages };
}

/** Output folder: the user's default if set, otherwise next to the source file. */
export const outputDir = (sourcePath: string) => db.settings.pdf.toFolder || dirName(sourcePath);

/** Writes bytes next to the source with a suffix, picking a free name so nothing is overwritten. */
export async function saveNextTo(sourcePath: string, suffix: string, bytes: Uint8Array): Promise<string> {
  const target = await api.uniquePath(joinPath(outputDir(sourcePath), `${stemOf(sourcePath)}${suffix}`));
  return api.writeFile(target, bytes);
}

export const isPdf = (p: string) => /\.pdf$/i.test(p);
export const IMAGE_EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];
