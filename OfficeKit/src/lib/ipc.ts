// Thin typed wrappers around the Rust commands.
import { invoke } from "@tauri-apps/api/core";

export interface Bootstrap { dataDir: string; defaultDir: string; firstRun: boolean; portable: boolean }
export interface NoteFile { file: string; mtime: number; content: string; trashed: boolean }
export interface Reminder {
  id: string; text: string; due: number; repeat: Repeat; done: boolean; fired: boolean; doneAt?: number | null;
}
export type Repeat = "none" | "daily" | "weekdays" | "weekly" | "monthly";
export interface Timer {
  id: string; label: string; kind: "timer" | "stopwatch"; totalMs: number; state: "running" | "paused" | "finished";
  endAt: number; remainingMs: number; startedAt: number; elapsedMs: number; alerted: boolean;
}
export interface Alert { kind: "reminder" | "timer"; id: string; text: string; due: number }
export interface IndexedFile { path: string; name: string; mtime: number; folder: string }
export interface DirEntry { name: string; isDir: boolean; size: number; mtime: number }
export interface Move { from: string; to: string }
export type PopupMode = "quicknote" | "palette" | "templates" | "qreminder";

export const msg = (e: unknown): string => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));

export const api = {
  bootstrap: () => invoke<Bootstrap>("get_bootstrap"),
  completeFirstRun: () => invoke<void>("complete_first_run"),
  setDataDir: (path: string) => invoke<string>("set_data_dir", { path }),
  readJson: async <T>(name: string, fallback: T): Promise<T> => {
    const s = await invoke<string | null>("data_read", { name });
    if (!s) return fallback;
    try { return JSON.parse(s) as T; } catch { return fallback; }
  },
  writeJson: (name: string, value: unknown) => invoke<void>("data_write", { name, content: JSON.stringify(value, null, 2) }),

  notes: () => invoke<NoteFile[]>("notes_list"),
  noteWrite: (file: string | null, content: string) => invoke<string>("note_write", { file, content }),
  noteTrash: (file: string, trashed: boolean) => invoke<void>("note_set_trashed", { file, trashed }),
  noteAppendToday: (text: string) => invoke<string>("note_append_today", { text }),

  backupNow: () => invoke<string>("backup_now"),
  backups: () => invoke<string[]>("backups_list"),
  restoreBackup: (name: string) => invoke<number>("backup_restore", { name }),

  readFile: (path: string) => invoke<ArrayBuffer>("read_file", { path }),
  writeFile: (path: string, bytes: Uint8Array | ArrayBuffer) =>
    invoke<string>("write_file", bytes, { headers: { "x-path": encodeURIComponent(path) } }),
  uniquePath: (path: string) => invoke<string>("unique_path", { path }),
  exists: (path: string) => invoke<boolean>("path_exists", { path }),
  open: (path: string) => invoke<void>("open_path", { path }),
  reveal: (path: string) => invoke<void>("reveal_path", { path }),
  mailto: (email: string) => invoke<void>("open_mailto", { email }),
  copy: (text: string) => invoke<void>("clipboard_text", { text }),
  copyHtml: (html: string, text: string) => invoke<void>("clipboard_html", { html, text }),
  autostartGet: () => invoke<boolean>("autostart_get"),
  autostartSet: (on: boolean) => invoke<void>("autostart_set", { on }),

  reminders: () => invoke<Reminder[]>("reminders_get"),
  saveReminder: (r: Partial<Reminder> & { text: string; due: number }) => invoke<Reminder>("reminder_save", { r }),
  deleteReminder: (id: string) => invoke<void>("reminder_delete", { id }),
  doneReminder: (id: string) => invoke<void>("reminder_done", { id }),
  snoozeReminder: (id: string, minutes: number) => invoke<void>("reminder_snooze", { id, minutes }),
  alerts: () => invoke<Alert[]>("alerts_get"),

  timers: () => invoke<Timer[]>("timers_get"),
  createTimer: (label: string, minutes: number, stopwatch = false) => invoke<Timer>("timer_create", { label, minutes, stopwatch }),
  pauseTimer: (id: string) => invoke<void>("timer_pause", { id }),
  resumeTimer: (id: string) => invoke<void>("timer_resume", { id }),
  resetTimer: (id: string) => invoke<void>("timer_reset", { id }),
  addTimer: (id: string, minutes: number) => invoke<void>("timer_add", { id, minutes }),
  dismissTimer: (id: string) => invoke<void>("timer_dismiss", { id }),
  removeTimer: (id: string) => invoke<void>("timer_remove", { id }),

  reindex: () => invoke<void>("files_reindex"),
  indexStatus: () => invoke<{ count: number; indexing: boolean }>("files_status"),
  searchFiles: (query: string, limit = 30) => invoke<IndexedFile[]>("files_search", { query, limit }),
  recentFiles: (limit = 30) => invoke<IndexedFile[]>("files_recent", { limit }),
  listDir: (path: string) => invoke<DirEntry[]>("list_dir", { path }),
  expandPaths: (paths: string[], exts: string[]) => invoke<string[]>("expand_paths", { paths, exts }),
  isDir: (path: string) => invoke<boolean>("is_dir", { path }),
  applyMoves: (label: string, moves: Move[]) => invoke<number>("moves_apply", { label, moves }),
  undoMoves: () => invoke<string>("moves_undo"),
  undoPeek: () => invoke<string | null>("undo_peek"),

  applyHotkeys: (map: Record<string, string>, disabled: string[] = []) => invoke<Record<string, string>>("hotkeys_apply", { map, disabled }),
  hotkeyStatus: () => invoke<Record<string, string>>("hotkeys_status"),

  showPopup: (mode: PopupMode) => invoke<void>("popup_show", { mode }),
  hidePopup: (label?: string) => invoke<void>("popup_hide", { label }),
  showMain: (route?: string) => invoke<void>("main_show", { route }),
  quit: () => invoke<void>("app_quit"),
  mainDestroy: () => invoke<void>("main_destroy"),
  alertReady: () => invoke<void>("alert_ready"),
};

export const joinPath = (dir: string, name: string) => dir.replace(/[\\/]+$/, "") + "\\" + name;
export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const dirName = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
export const stemOf = (p: string) => baseName(p).replace(/\.[^.]*$/, "");
export const extOf = (p: string) => (baseName(p).match(/\.([^.]+)$/)?.[1] ?? "").toLowerCase();
export const fmtSize = (n: number) =>
  n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1048576).toFixed(1)} MB`;
