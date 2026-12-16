// Notes on disk, through the module's own files (`ok.files`) and storage (`ok.storage`).
// No Notes-specific code lives in the OfficeKit core: everything here is ordinary module code.
//
//   files folder:   2026-11-25_093000 buy toner.md   (and .trash/…md for deleted notes)
//   storage keys:   "pinned"        a list of file names (like 1.0's notes-meta.json)
//                   "search-index"  what was last given to Quick Search, so any page can update it

import { appendDaily, dailyName, isNoteFile, makeNote, newFileName, searchItem, TRASH_DIR, type Note, type SearchItem } from "./notes";

/** Read several files at a time without flooding the core with thousands of calls at once. */
async function inChunks<T, R>(items: T[], size: number, fn: (x: T) => Promise<R>): Promise<R[]> {
  const out: R[] = [];
  for (let i = 0; i < items.length; i += size) out.push(...(await Promise.all(items.slice(i, i + size).map(fn))));
  return out;
}

const isMissing = (e: unknown) => (e as { code?: string })?.code === "not-found";

async function listFolder(dir: string) {
  try {
    return (await ok.files.list(dir)).filter((f) => !f.isDir && isNoteFile(f.name));
  } catch {
    return [];
  }
}

/** Every note, with its text: the normal ones and the ones in the trash. */
export async function loadAll(): Promise<Note[]> {
  const [live, trashed] = await Promise.all([listFolder(""), listFolder(TRASH_DIR)]);
  const jobs = [...live.map((f) => ({ f, dir: "", t: false })), ...trashed.map((f) => ({ f, dir: TRASH_DIR + "/", t: true }))];
  const notes = await inChunks(jobs, 100, async ({ f, dir, t }) => {
    try {
      return makeNote(f.name, f.modified, await ok.files.read(dir + f.name), t);
    } catch {
      return null; // unreadable (not text): leave it alone
    }
  });
  return notes.filter((n): n is Note => n !== null);
}

/** Read one note again (it may have been written by another page). Null when it is gone. */
export async function loadOne(file: string): Promise<Note | null> {
  for (const trashed of [false, true]) {
    const path = (trashed ? TRASH_DIR + "/" : "") + file;
    try {
      const entries = await ok.files.list(trashed ? TRASH_DIR : "");
      const meta = entries.find((e) => e.name === file);
      if (!meta) continue;
      return makeNote(file, meta.modified, await ok.files.read(path), trashed);
    } catch {
      /* try the other folder */
    }
  }
  return null;
}

/** Save a note. With no file name a new file is made, but only if there is any text. Returns the file name ("" if nothing was made). */
export async function writeNote(file: string | null, content: string, now = new Date()): Promise<string> {
  if (file) {
    await ok.files.write(file, content);
    return file;
  }
  if (content.trim() === "") return "";
  const taken = new Set((await ok.files.list("")).map((f) => f.name));
  const name = newFileName(now, content, (n) => taken.has(n));
  await ok.files.write(name, content);
  return name;
}

export async function trashNote(file: string) {
  await ok.files.move(file, `${TRASH_DIR}/${file}`);
}

export async function restoreNote(file: string) {
  await ok.files.move(`${TRASH_DIR}/${file}`, file);
}

/** Add a line to today's log. Returns the log's file name. */
export async function appendToday(text: string, now = new Date()): Promise<string> {
  const name = dailyName(now);
  let current: string | null = null;
  try {
    current = await ok.files.read(name);
  } catch (e) {
    if (!isMissing(e)) throw e;
  }
  await ok.files.write(name, appendDaily(current, now, text));
  return name;
}

// ---- pinned notes

export async function getPinned(): Promise<string[]> {
  const v = await ok.storage.get<string[]>("pinned");
  return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
}

export async function setPinned(list: string[]) {
  await ok.storage.set("pinned", list);
}

// ---- Quick Search

type Index = Record<string, SearchItem>;

async function readIndex(): Promise<Index> {
  const v = await ok.storage.get<Index>("search-index");
  return v && typeof v === "object" ? v : {};
}

async function saveIndex(idx: Index) {
  await ok.storage.set("search-index", idx);
  await ok.search.publish(Object.values(idx));
}

/** Give Quick Search every (live) note. Used when the whole list has just been read. */
export async function publishAll(notes: Note[]) {
  const idx: Index = {};
  for (const n of notes) if (!n.trashed) idx[n.file] = searchItem(n);
  await saveIndex(idx);
}

/** Change a few notes in Quick Search: `note` null (or trashed) removes it. Works from any page, so a pop-up can do it too. */
export async function updateIndex(changes: { file: string; note: Note | null }[]) {
  const idx = await readIndex();
  for (const { file, note } of changes) {
    if (note && !note.trashed) idx[file] = searchItem(note);
    else delete idx[file];
  }
  await saveIndex(idx);
}
