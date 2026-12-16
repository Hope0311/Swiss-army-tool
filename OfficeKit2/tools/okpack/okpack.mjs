#!/usr/bin/env node
// okpack: check, build and pack OfficeKit modules.
//
//   okpack check <folder>   Is this module folder valid? Uses the SAME validator as OfficeKit itself
//                           (officekit2-core.exe --check-module), plus checks for inline scripts and internet links.
//   okpack build [dir]      Run the module's Vite build, then check the result.
//   okpack pack  [dir]      Check, then zip the built folder into <id>-<version>.okmod.
//
// "dir" is a module project folder (default: the current folder). Its package.json says where the build goes:
//   "okpack": { "out": "dist" }
// Installing .okmod files and signing come later; for now `pack` only produces the file.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, statSync, writeFileSync, readdirSync, realpathSync } from "node:fs";
import { dirname, join, resolve, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createZip } from "./zip.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);

function flag(name) {
  const i = args.indexOf(name);
  if (i < 0) return undefined;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
}

function die(msg, code = 1) {
  console.error(msg);
  process.exit(code);
}

/** Find officekit2-core.exe: --exe, $OKPACK_EXE, the usual build folders of this repository, then OfficeKit2/release/OfficeKit2.exe. */
export function findExe(explicit) {
  const core = join(here, "..", "..", "core", "src-tauri", "target");
  const candidates = [explicit, process.env.OKPACK_EXE, join(core, "release", "officekit2-core.exe"), join(core, "fast", "officekit2-core.exe"), join(core, "debug", "officekit2-core.exe")].filter(Boolean);
  const found = candidates.filter((p) => existsSync(p));
  if (!found.length) {
    // no build of your own: fall back to the ready-made program committed in OfficeKit2/release
    const shipped = join(here, "..", "..", "release", "OfficeKit2.exe");
    return existsSync(shipped) ? shipped : null;
  }
  // the newest build wins (so a fresh debug build beats an old release one)
  return found.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
}

/** Run the core's validator on a folder. Returns { code, output }. */
export function runCheck(folder, exe) {
  const r = spawnSync(exe, ["--check-module", resolve(folder)], { encoding: "utf8", windowsHide: true });
  if (r.error) die(`Couldn't run OfficeKit's checker (${exe}): ${r.error.message}`);
  return { code: r.status ?? 1, output: (r.stdout || "") + (r.stderr || "") };
}

function needExe(explicit) {
  const exe = findExe(explicit);
  if (!exe) {
    die(
      "okpack needs OfficeKit's program to check modules with the same rules as OfficeKit.\n" +
        "Build it once:   cd OfficeKit2/core   then   npm run tauri build -- --no-bundle\n" +
        "or point okpack at an existing copy:   okpack check <folder> --exe C:\\path\\to\\officekit2-core.exe   (or set OKPACK_EXE)",
    );
  }
  return exe;
}

function projectOut(dir) {
  const pj = join(dir, "package.json");
  if (existsSync(pj)) {
    try {
      const out = JSON.parse(readFileSync(pj, "utf8")).okpack?.out;
      if (out) return resolve(dir, out);
    } catch {
      die(`${pj} isn't valid JSON.`);
    }
  }
  if (existsSync(join(dir, "module.json"))) return resolve(dir); // already a built module folder
  return resolve(dir, "dist");
}

function cmdCheck(folder, exe) {
  // no folder given: check this project's build output (package.json "okpack.out")
  if (!folder && existsSync("package.json")) folder = projectOut(resolve("."));
  if (!folder) die("Usage: okpack check <module folder>", 2);
  const { code, output } = runCheck(folder, needExe(exe));
  process.stdout.write(output);
  process.exitCode = code;
}

function cmdBuild(dir, exe) {
  dir = resolve(dir || ".");
  const e = needExe(exe);
  console.log(`Building ${dir} …`);
  // run the project's own Vite (installed in the project's node_modules)
  const vite = join(dir, "node_modules", "vite", "bin", "vite.js");
  if (!existsSync(vite)) die("Vite isn't installed in this project yet. Run  npm install  first.");
  const b = spawnSync(process.execPath, [vite, "build"], { cwd: dir, stdio: "inherit" });
  if (b.status !== 0) die("The build failed (see above).");
  const out = projectOut(dir);
  console.log(`\nChecking ${out} …`);
  const { code, output } = runCheck(out, e);
  process.stdout.write(output);
  process.exitCode = code;
}

function cmdPack(dir, exe, outDir) {
  dir = resolve(dir || ".");
  const out = projectOut(dir);
  if (!existsSync(join(out, "module.json"))) die(`There is no built module in ${out}. Run  okpack build  first.`);
  const { code, output } = runCheck(out, needExe(exe));
  process.stdout.write(output);
  if (code !== 0) die("\nNot packing: fix the problems above first.");
  const m = JSON.parse(readFileSync(join(out, "module.json"), "utf8").replace(/^\uFEFF/, ""));
  const files = [];
  (function walk(d) {
    for (const name of readdirSync(d).sort()) {
      if (name === "node_modules" || name.startsWith(".") || name.endsWith(".map")) continue;
      const p = join(d, name);
      if (statSync(p).isDirectory()) walk(p);
      else files.push({ name: relative(out, p).split(sep).join("/"), data: readFileSync(p) });
    }
  })(out);
  const target = resolve(outDir || dir, `${m.id}-${m.version}.okmod`);
  writeFileSync(target, createZip(files));
  console.log(`\nPacked ${files.length} files into ${target}`);
  console.log("(Installing .okmod files comes in a later OfficeKit version. For now copy the folder into the modules folder.)");
}

function help() {
  console.log(`okpack: check, build and pack OfficeKit modules

  okpack check [folder]   validate a module folder with OfficeKit's own rules (default: this project's build output)
  okpack build [dir]      build the project with Vite, then check the result
  okpack pack  [dir]      check, then make <id>-<version>.okmod (a zip of the built folder)

  options:  --exe <path>   use this officekit2-core.exe (or set OKPACK_EXE)
            --out <dir>    where pack writes the .okmod (default: the project folder)`);
}

const exe = flag("--exe");
const outDir = flag("--out");
const [cmd, arg] = args;
// run only when started as a program (the npm shim reaches this file through a link, so compare real paths)
const isMain = (() => { try { return !!process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url)); } catch { return false; } })();
if (isMain) {
  if (cmd === "check") cmdCheck(arg, exe);
  else if (cmd === "build") cmdBuild(arg, exe);
  else if (cmd === "pack") cmdPack(arg, exe, outDir);
  else if (!cmd || cmd === "help" || cmd === "--help" || cmd === "-h") help();
  else die(`Unknown command “${cmd}”. Try  okpack help`, 2);
}
