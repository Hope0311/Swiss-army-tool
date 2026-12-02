// Where a tool's input files come from. A module never sees a real path: a file is either one the person picked in the
// Windows dialog (an opaque handle) or one dropped on the page (the browser's own File object, no path).

export interface Source {
  /** Unique within a list, so the same file isn't added twice. */
  id: string;
  name: string;
  size: number;
  read(): Promise<Uint8Array>;
}

type Pick = { handle: string; name: string; size: number };

export const fromPicked = (p: Pick): Source => ({ id: p.handle, name: p.name, size: p.size, read: () => ok.files.readPicked(p.handle, { as: "bytes" }) });

export const fromFile = (f: File, name = f.name): Source => ({
  id: `${name}|${f.size}|${f.lastModified}`,
  name,
  size: f.size,
  read: async () => new Uint8Array(await f.arrayBuffer()),
});

export async function pickSources(name: string, extensions: string[], multiple = true): Promise<Source[]> {
  const picked = await ok.files.pick({ multiple, filters: [{ name, extensions }] });
  return picked.map(fromPicked);
}

/** Add `incoming` to `list` without repeats. */
export function addUnique<T extends { id: string }>(list: T[], incoming: T[]): T[] {
  const have = new Set(list.map((s) => s.id));
  const out = list.slice();
  for (const s of incoming) {
    if (!have.has(s.id)) {
      have.add(s.id);
      out.push(s);
    }
  }
  return out;
}

// ---- dropping files (and whole folders) on the page

const readAll = (dir: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> =>
  new Promise((resolve) => {
    const reader = dir.createReader();
    const all: FileSystemEntry[] = [];
    const next = () =>
      reader.readEntries(
        (batch) => {
          if (!batch.length) resolve(all);
          else {
            all.push(...batch);
            next();
          }
        },
        () => resolve(all),
      );
    next();
  });

const entryFile = (e: FileSystemFileEntry): Promise<File | null> => new Promise((r) => e.file((f) => r(f), () => r(null)));

async function walk(entry: FileSystemEntry, out: File[], depth = 0) {
  if (out.length > 5000) return;
  if (entry.isFile) {
    const f = await entryFile(entry as FileSystemFileEntry);
    if (f) out.push(f);
  } else if (entry.isDirectory && depth < 6) {
    for (const child of await readAll(entry as FileSystemDirectoryEntry)) await walk(child, out, depth + 1);
  }
}

/** Every file in a drop, folders included, filtered to `exts` (lower case, no dot). */
export async function filesFromDrop(dt: DataTransfer, exts: string[]): Promise<File[]> {
  // the entries must be taken before the first `await`: the browser empties the drop afterwards
  const entries = [...dt.items].map((i) => (i.kind === "file" ? (i.webkitGetAsEntry?.() ?? null) : null));
  const plain = [...dt.files];
  const found: File[] = [];
  for (const e of entries) if (e) await walk(e, found);
  if (!found.length) found.push(...plain);
  const allowed = new Set(exts);
  return found.filter((f) => allowed.has((f.name.match(/\.([^.]+)$/)?.[1] ?? "").toLowerCase()));
}

export interface DropOpts {
  exts: string[];
  onFiles: (files: Source[]) => void;
  /** Called with true while files are dragged over the page. */
  onHover?: (over: boolean) => void;
  /** Called when something was dropped but none of it was a supported file. */
  onNone?: () => void;
}

/** Svelte action: lets the node take dropped files. Put it on the page's outermost element. */
export function dropFiles(node: HTMLElement, opts: DropOpts) {
  let o = opts;
  let depth = 0;
  const hasFiles = (e: DragEvent) => !!e.dataTransfer && [...e.dataTransfer.types].includes("Files");
  const enter = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    if (depth++ === 0) o.onHover?.(true);
  };
  const over = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
  };
  const leave = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    if (--depth <= 0) {
      depth = 0;
      o.onHover?.(false);
    }
  };
  const drop = async (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    depth = 0;
    o.onHover?.(false);
    const files = await filesFromDrop(e.dataTransfer!, o.exts);
    if (files.length) o.onFiles(files.map((f) => fromFile(f)));
    else o.onNone?.();
  };
  node.addEventListener("dragenter", enter);
  node.addEventListener("dragover", over);
  node.addEventListener("dragleave", leave);
  node.addEventListener("drop", drop);
  return {
    update(n: DropOpts) {
      o = n;
    },
    destroy() {
      node.removeEventListener("dragenter", enter);
      node.removeEventListener("dragover", over);
      node.removeEventListener("dragleave", leave);
      node.removeEventListener("drop", drop);
    },
  };
}
