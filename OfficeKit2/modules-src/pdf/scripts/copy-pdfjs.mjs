// Copies the pdf.js runtime data (fonts, cmaps, wasm) into public/ so PDFs render fully offline.
import { cpSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "node_modules", "pdfjs-dist");
const to = join(root, "public", "pdfjs");
if (!existsSync(from)) { console.error("pdfjs-dist is not installed; run npm install"); process.exit(1); }
for (const d of ["standard_fonts", "cmaps", "wasm", "iccs"]) {
  if (existsSync(join(from, d))) { mkdirSync(join(to, d), { recursive: true }); cpSync(join(from, d), join(to, d), { recursive: true }); }
}
console.log("pdf.js assets copied to public/pdfjs");
