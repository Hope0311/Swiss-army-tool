// Generates sdk/ok.d.ts (the types module authors use) straight from sdk/ok.ts, so they can never drift apart.
// Run with: npm run build:types
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tmp = mkdtempSync(join(tmpdir(), "ok-dts-"));
try {
  const tsc = join(root, "node_modules", "typescript", "bin", "tsc");
  execFileSync(process.execPath, [tsc, join(root, "sdk", "ok.ts"), "--ignoreConfig", "--declaration", "--emitDeclarationOnly", "--outDir", tmp, "--target", "es2020", "--lib", "es2020,dom", "--skipLibCheck"], { stdio: "inherit" });
  const raw = readFileSync(join(tmp, "ok.d.ts"), "utf8").replace(/\r\n/g, "\n");
  // keep the public shapes only: the small type aliases and the `ok` object
  const keepTypes = raw.split("\n").join("\n").match(/^type (CoreError|Handler|Bytes|FileFilter|Repeat|ScheduleJob) = [\s\S]*?;\n(?=type|declare)/gm) ?? [];
  const okStart = raw.indexOf("declare const ok: {");
  if (okStart < 0) throw new Error("couldn't find `ok` in the generated types");
  const okBlock = raw.slice(okStart, raw.indexOf("\n};", okStart) + 3);
  const out =
    "// OfficeKit module SDK types (API 1). GENERATED from core/sdk/ok.ts by `npm run build:types`: don't edit by hand.\n" +
    "// Add to your tsconfig \"include\", or reference it:  /// <reference path=\"./ok.d.ts\" />\n\n" +
    keepTypes.join("\n").replace(/^type /gm, "type ") + "\n" +
    okBlock.replace("declare const ok:", "declare const ok:") + "\n\n" +
    "interface Window { readonly ok: typeof ok }\n";
  writeFileSync(join(root, "sdk", "ok.d.ts"), out.replace(/\n{3,}/g, "\n\n"));
  console.log("wrote sdk/ok.d.ts");
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
