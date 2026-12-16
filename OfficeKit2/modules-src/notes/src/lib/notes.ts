// The Notes rules, as plain functions (no OfficeKit calls in here, so they are easy to test).
// File naming follows OfficeKit 1.0 exactly (src-tauri/src/storage.rs: slug, note_write, note_append_today),
// so notes copied over from 1.0 and notes made here look the same.

import { noteTitle, pad } from "./util";

export const TRASH_DIR = ".trash";

export type Note = {
  /** File name inside the module's files folder, for example `2026-11-25_093000 buy toner.md` */
  file: string;
  /** Last change, milliseconds since 1970 */
  mtime: number;
  content: string;
  trashed: boolean;
  // worked out once when the note is loaded, so the list stays fast with thousands of notes
  title: string;
  preview: string;
};

export function makeNote(file: string, mtime: number, content: string, trashed: boolean): Note {
  return {
    file,
    mtime,
    content,
    trashed,
    title: noteTitle(content),
    preview: content.slice(0, 160).replace(/\s+/g, " ").trim(),
  };
}

/** The words of a note's first line, used in its file name: at most 6 words and 40 characters (same as 1.0). */
export function slug(content: string): string {
  const first = content.split(/\r?\n/).find((l) => l.trim() !== "") ?? "note";
  const cleaned = Array.from(first.replace(/^#+/, ""))
    .map((c) => (/[\p{L}\p{N}]/u.test(c) || c === " " || c === "-" ? c : " "))
    .join("");
  const words = cleaned.split(/\s+/).filter(Boolean).slice(0, 6);
  const s = Array.from(words.join(" ")).slice(0, 40).join("");
  return s === "" ? "note" : s;
}

/** `YYYY-MM-DD_HHMMSS` in local time. */
export function stamp(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
}

/** The file name for a brand-new note: `YYYY-MM-DD_HHMMSS <slug>.md`, with ` (2)`, ` (3)`… when that name is taken. */
export function newFileName(d: Date, content: string, exists: (name: string) => boolean): string {
  const ts = stamp(d);
  const s = slug(content);
  let name = `${ts} ${s}.md`;
  for (let i = 2; exists(name); i++) name = `${ts} ${s} (${i}).md`;
  return name;
}

export function ymd(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** `YYYY-MM-DD daily log.md` */
export function dailyName(d: Date): string {
  return `${ymd(d)} daily log.md`;
}

/** What a day's log starts as. */
export function dailyHeader(d: Date): string {
  return `# Daily log ${ymd(d)}\n\n`;
}

/** Add a `- HH:MM text` line to a daily log (`current` is null when there is no log yet). Extra lines are indented. */
export function appendDaily(current: string | null, d: Date, text: string): string {
  let cur = current ?? dailyHeader(d);
  if (!cur.endsWith("\n")) cur += "\n";
  return cur + `- ${pad(d.getHours())}:${pad(d.getMinutes())} ${text.trim().replace(/\n/g, "\n  ")}\n`;
}

/** Pinned notes first, then the newest first. */
export function sortNotes<T extends { file: string; mtime: number }>(notes: T[], pinned: Iterable<string>): T[] {
  const p = new Set(pinned);
  return [...notes].sort((a, b) => Number(p.has(b.file)) - Number(p.has(a.file)) || b.mtime - a.mtime);
}

export type SearchItem = { id: string; title: string; subtitle: string; keywords: string[] };

/** What Quick Search gets for a note: title = first line, subtitle = date, keywords = the first ~200 characters. */
export function searchItem(n: Pick<Note, "file" | "mtime" | "content" | "title">): SearchItem {
  const d = new Date(n.mtime);
  return { id: n.file, title: n.title, subtitle: ymd(d), keywords: [n.content.slice(0, 200).replace(/\s+/g, " ").trim()] };
}

/** A file name is safe to treat as a note if it is a plain `.md` name (no folders). */
export function isNoteFile(name: string): boolean {
  return name.toLowerCase().endsWith(".md") && !name.includes("/") && !name.includes("\\");
}
