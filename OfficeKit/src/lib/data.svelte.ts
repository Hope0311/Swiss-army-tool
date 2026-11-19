// Shared reactive data, loaded from the data folder and kept in sync across windows.
import { listen } from "@tauri-apps/api/event";
import { api, type Alert, type NoteFile, type Reminder, type Timer } from "./ipc";
import type { Contact } from "./csv";

export interface Template {
  id: string; title: string; category: string; body: string; keyword: string; used: number; lastUsed: number;
}

export interface ImageSettings {
  format: "jpg" | "png" | "webp"; quality: number; resize: "none" | "percent" | "max" | "exact";
  percent: number; maxW: number; maxH: number; exactW: number; exactH: number; lock: boolean; strip: boolean;
  toFolder: string;
}
export interface BinarizeSettings {
  mode: "auto" | "manual"; threshold: number; invert: boolean; dither: boolean;
  format: "png" | "jpg" | "webp" | "bmp" | "bmp1"; toFolder: string;
}
export interface PdfSettings {
  pageSize: "A4" | "Letter" | "fit"; orientation: "portrait" | "landscape" | "auto"; margin: number; dpi: number; format: "png" | "jpg";
  reduceDpi: number; reduceQuality: number; toFolder: string;
}
export interface Settings {
  theme: "system" | "light" | "dark";
  closeToTray: boolean;
  sound: boolean;
  dateFormat: string;
  richCopy: boolean;
  hotkeys: Record<string, string>;
  /** Module keys (see modules.ts) the user switched off. Empty = everything on. */
  disabledModules: string[];
  relationships: string[];
  image: ImageSettings;
  /** Images ▸ Binarize mode; kept apart from `image` so Convert and Binarize never overwrite each other. */
  binarize: BinarizeSettings;
  pdf: PdfSettings;
}

export const DEFAULT_RELATIONSHIPS = ["Boss", "Co-worker", "Direct report", "Client", "Vendor", "Partner", "Other"];
export const DEFAULT_HOTKEYS: Record<string, string> = {
  palette: "Ctrl+Alt+Space", quicknote: "Ctrl+Alt+N", templates: "Ctrl+Alt+T", qreminder: "Ctrl+Alt+R",
};

export const defaultSettings = (): Settings => ({
  theme: "system", closeToTray: true, sound: true, dateFormat: "D MMM YYYY", richCopy: false,
  hotkeys: { ...DEFAULT_HOTKEYS },
  disabledModules: [],
  relationships: [...DEFAULT_RELATIONSHIPS],
  image: {
    format: "jpg", quality: 85, resize: "none", percent: 50, maxW: 1920, maxH: 1080, exactW: 1920, exactH: 1080,
    lock: true, strip: true, toFolder: "",
  },
  binarize: { mode: "auto", threshold: 128, invert: false, dither: false, format: "png", toFolder: "" },
  pdf: { pageSize: "A4", orientation: "portrait", margin: 10, dpi: 150, format: "png", reduceDpi: 110, reduceQuality: 0.6, toFolder: "" },
});

export const db = $state({
  ready: false,
  settings: defaultSettings(),
  contacts: [] as Contact[],
  templates: [] as Template[],
  pins: { folders: [] as string[] },
  notesMeta: { pinned: [] as string[] },
  notes: [] as NoteFile[],
  reminders: [] as Reminder[],
  timers: [] as Timer[],
  alerts: [] as Alert[],
});

const lastOwnWrite: Record<string, number> = {};
async function write(name: string, value: unknown) {
  lastOwnWrite[name] = Date.now();
  await api.writeJson(name, value);
}

function mergeSettings(raw: Partial<Settings>): Settings {
  const d = defaultSettings();
  return {
    ...d, ...raw,
    hotkeys: { ...d.hotkeys, ...(raw.hotkeys ?? {}) },
    image: { ...d.image, ...(raw.image ?? {}) },
    binarize: { ...d.binarize, ...(raw.binarize ?? {}) },
    pdf: { ...d.pdf, ...(raw.pdf ?? {}) },
    disabledModules: Array.isArray(raw.disabledModules) ? raw.disabledModules.filter((k) => typeof k === "string") : [],
    relationships: raw.relationships?.length ? raw.relationships : d.relationships,
  };
}

async function loadOne(name: string) {
  switch (name) {
    case "settings": db.settings = mergeSettings(await api.readJson<Partial<Settings>>("settings", {})); break;
    case "contacts": db.contacts = await api.readJson<Contact[]>("contacts", []); break;
    case "templates": db.templates = await api.readJson<Template[]>("templates", []); break;
    case "pins": db.pins = { folders: [], ...(await api.readJson("pins", {})) }; break;
    case "notes-meta": db.notesMeta = { pinned: [], ...(await api.readJson("notes-meta", {})) }; break;
    case "notes": db.notes = await api.notes(); break;
  }
}

export async function loadAll() {
  await Promise.all(["settings", "contacts", "templates", "pins", "notes-meta", "notes"].map(loadOne));
  [db.reminders, db.timers, db.alerts] = await Promise.all([api.reminders(), api.timers(), api.alerts()]);
  db.ready = true;
}

let listening = false;
export async function startSync() {
  if (listening) return;
  listening = true;
  await listen<string>("data-changed", async (e) => {
    const name = e.payload;
    if (name === "all") return loadAll();
    if (name !== "notes" && Date.now() - (lastOwnWrite[name] ?? 0) < 1500) return;
    await loadOne(name);
  });
  await listen("reminders-changed", async () => { db.reminders = await api.reminders(); });
  await listen("timers-changed", async () => { db.timers = await api.timers(); });
  await listen<Alert[]>("alerts-changed", (e) => { db.alerts = e.payload; });
}

export const saveSettings = () => write("settings", $state.snapshot(db.settings));
export const saveContacts = () => write("contacts", $state.snapshot(db.contacts));
export const saveTemplates = () => write("templates", $state.snapshot(db.templates));
export const savePins = () => write("pins", $state.snapshot(db.pins));
export const saveNotesMeta = () => write("notes-meta", $state.snapshot(db.notesMeta));
export const reloadNotes = () => loadOne("notes");

export const newId = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 7);
