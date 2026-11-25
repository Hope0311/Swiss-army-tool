// What the pop-up and the hidden typed-command page do: save, tell Quick Search, tell the open Notes page.

import { appendToday, loadOne, updateIndex, writeNote } from "./store";

/** Tell this module's other pages (the main Notes page, if it is open) which files changed. Arrives in under a frame. */
export function announce(files: string[]) {
  return ok.broadcast("notes.changed", { files }).catch(() => {});
}

/** Save text as a brand-new note. Returns the file name, or "" if the text was empty. */
export async function saveNewNote(text: string): Promise<string> {
  const file = await writeNote(null, text);
  if (!file) return "";
  await announce([file]); // the open Notes page updates first; Quick Search is brought up to date right after
  await updateIndex([{ file, note: await loadOne(file) }]).catch(() => {});
  return file;
}

/** Add a line to today's daily log. Returns the log's file name, or "" if the text was empty. */
export async function saveToDailyLog(text: string): Promise<string> {
  if (!text.trim()) return "";
  const file = await appendToday(text);
  await announce([file]); // the open Notes page updates first; Quick Search is brought up to date right after
  await updateIndex([{ file, note: await loadOne(file) }]).catch(() => {});
  return file;
}
