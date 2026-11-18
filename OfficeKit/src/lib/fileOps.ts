// Preview logic for bulk rename and folder tidy. Pure: nothing here touches the disk.

export interface RenameOptions {
  find: string;
  replace: string;
  useRegex: boolean;
  prefix: string;
  suffix: string;
  caseMode: "none" | "lower" | "upper" | "title";
  numbering: { enabled: boolean; start: number; digits: number; position: "prefix" | "suffix" };
  addDate: { enabled: boolean; date: string; position: "prefix" | "suffix" };
}

export const defaultRenameOptions = (): RenameOptions => ({
  find: "", replace: "", useRegex: false, prefix: "", suffix: "", caseMode: "none",
  numbering: { enabled: false, start: 1, digits: 2, position: "suffix" },
  addDate: { enabled: false, date: "", position: "prefix" },
});

export interface RenamePlanItem {
  from: string;
  to: string;
  changed: boolean;
  /** Plain-English problem, or "" when fine. */
  problem: string;
}

export function splitName(name: string): { stem: string; ext: string } {
  const i = name.lastIndexOf(".");
  if (i <= 0) return { stem: name, ext: "" };
  return { stem: name.slice(0, i), ext: name.slice(i) };
}

const INVALID = /[<>:"/\\|?*\x00-\x1f]/g;
const RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

function titleCase(s: string): string {
  return s.toLowerCase().replace(/(^|[\s_\-.(\[])([a-zÀ-ɏ])/g, (_m, a: string, b: string) => a + b.toUpperCase());
}

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function renamePreview(names: string[], opts: RenameOptions, allNamesInFolder: string[] = names): RenamePlanItem[] {
  let re: RegExp | null = null;
  let badRegex = false;
  if (opts.find) {
    try {
      re = new RegExp(opts.useRegex ? opts.find : escapeRegExp(opts.find), "g");
    } catch {
      badRegex = true;
    }
  }
  const items = names.map((from, idx) => {
    const { stem, ext } = splitName(from);
    let s = stem;
    if (re) s = s.replace(re, opts.replace);
    if (opts.caseMode === "lower") s = s.toLowerCase();
    else if (opts.caseMode === "upper") s = s.toUpperCase();
    else if (opts.caseMode === "title") s = titleCase(s);
    s = opts.prefix + s + opts.suffix;
    if (opts.addDate.enabled && opts.addDate.date) {
      s = opts.addDate.position === "prefix" ? `${opts.addDate.date} ${s}` : `${s} ${opts.addDate.date}`;
    }
    if (opts.numbering.enabled) {
      const n = String(opts.numbering.start + idx).padStart(Math.max(1, opts.numbering.digits), "0");
      s = opts.numbering.position === "prefix" ? `${n} ${s}` : `${s} ${n}`;
    }
    s = s.replace(INVALID, "").replace(/[. ]+$/, "");
    return { from, to: s + ext, emptyStem: s === "" };
  });

  const renamingSet = new Set(names.map((n) => n.toLowerCase()));
  const untouched = new Set(allNamesInFolder.filter((n) => !renamingSet.has(n.toLowerCase())).map((n) => n.toLowerCase()));
  const targetCount = new Map<string, number>();
  for (const it of items) targetCount.set(it.to.toLowerCase(), (targetCount.get(it.to.toLowerCase()) ?? 0) + 1);

  return items.map((it) => {
    const changed = it.to !== it.from;
    let problem = "";
    if (badRegex) problem = "The search pattern is not valid.";
    else if (it.emptyStem) problem = "The new name would be empty.";
    else if (RESERVED.test(splitName(it.to).stem)) problem = "That name is reserved by Windows.";
    else if (it.to.length > 200) problem = "The new name is too long.";
    else if ((targetCount.get(it.to.toLowerCase()) ?? 0) > 1) problem = "Two files would get the same name.";
    else if (changed && untouched.has(it.to.toLowerCase())) problem = "A file with that name already exists.";
    else if (changed && renamingSet.has(it.to.toLowerCase()) && it.to.toLowerCase() !== it.from.toLowerCase()) problem = "Clashes with another file being renamed.";
    return { ...it, changed, problem };
  });
}

// ---------- Tidy ----------

export type TidyMode = "type" | "month";

export interface TidyFile { name: string; mtime: number }
export interface TidyMove { from: string; toDir: string; to: string }

const CATEGORY: Record<string, string> = {};
for (const [cat, exts] of Object.entries({
  PDFs: ["pdf"],
  Documents: ["doc", "docx", "txt", "rtf", "odt", "md", "ppt", "pptx", "odp"],
  Spreadsheets: ["xls", "xlsx", "csv", "ods", "tsv"],
  Images: ["png", "jpg", "jpeg", "gif", "bmp", "webp", "heic", "heif", "svg", "tif", "tiff"],
  Archives: ["zip", "rar", "7z", "tar", "gz"],
})) for (const e of exts) CATEGORY[e] = cat;

export function categoryOf(name: string): string {
  const ext = splitName(name).ext.slice(1).toLowerCase();
  return CATEGORY[ext] ?? "Others";
}

const pad = (n: number) => String(n).padStart(2, "0");

/** Plan moves into subfolders. Files already in place are not listed; collisions get " (2)" etc. */
export function tidyPreview(files: TidyFile[], mode: TidyMode, existingInDest: (dir: string) => string[] = () => []): TidyMove[] {
  const moves: TidyMove[] = [];
  const taken = new Map<string, Set<string>>();
  const used = (dir: string) => {
    let s = taken.get(dir);
    if (!s) { s = new Set(existingInDest(dir).map((n) => n.toLowerCase())); taken.set(dir, s); }
    return s;
  };
  for (const f of files) {
    let dir: string;
    if (mode === "type") dir = categoryOf(f.name);
    else {
      const d = new Date(f.mtime);
      dir = `${d.getFullYear()}-${pad(d.getMonth() + 1)}`;
    }
    const set = used(dir);
    let to = f.name;
    if (set.has(to.toLowerCase())) {
      const { stem, ext } = splitName(f.name);
      let i = 2;
      while (set.has(`${stem} (${i})${ext}`.toLowerCase())) i++;
      to = `${stem} (${i})${ext}`;
    }
    set.add(to.toLowerCase());
    moves.push({ from: f.name, toDir: dir, to });
  }
  return moves;
}
