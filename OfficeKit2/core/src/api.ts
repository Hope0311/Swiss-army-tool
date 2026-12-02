import { invoke } from "@tauri-apps/api/core";

export type Perm = { id: string; text: string; granted: boolean };
export type SettingDef = { key: string; label: string; type: "text" | "number" | "toggle" | "choice"; default?: unknown; min?: number; max?: number; options?: string[] };
export type Manifest = {
  id: string;
  name: string;
  version: string;
  /** Optional heading the tool is filed under in the sidebar and on Home */
  group?: string;
  contributes: {
    pages: { id: string; title: string; entry: string }[];
    commands: { id: string; title: string; prefix?: string; entry?: string }[];
    hotkeys: { id: string; title: string; default: string; popup?: string }[];
    popups: { id: string; entry: string; width: number; height: number }[];
    settings: SettingDef[];
  };
};
export type Mod = {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  icon: string | null;
  iconData: string | null;
  notices: string[];
  status: "on" | "off" | "broken" | "unresponsive";
  reason: string | null;
  needsApproval: boolean;
  permissions: Perm[];
  manifest: Manifest | null;
  settingsValues: Record<string, unknown>;
};
export type HotkeyRow = { key: string; title: string; module: string; accel: string; default: string; error: string | null };
export type CoreState = {
  root: string;
  portable: boolean;
  version: string;
  theme: "system" | "light" | "dark";
  idleMinutes: number;
  modules: Mod[];
  /** `ok.ui.badge`: module id -> number shown next to its sidebar entry */
  badges: Record<string, number>;
  hotkeys: HotkeyRow[];
  active: { label: string; id: string } | null;
  autotest: boolean;
};
export type Hit = { kind: string; module: string | null; id: string; title: string; subtitle: string; text?: string };

export const coreState = () => invoke<CoreState>("core_state");

/** Turn a keydown into an accelerator like "Ctrl+Alt+K" (null while only modifiers are held). */
export function accelFromEvent(e: KeyboardEvent): string | null {
  const k = e.key;
  if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(k)) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  let key = k;
  if (k === " ") key = "Space";
  else if (k.length === 1) key = k.toUpperCase();
  else if (k.startsWith("Arrow")) key = k.slice(5);
  if (mods.length === 0 && !/^F\d+$/.test(key)) return null;
  return [...mods, key].join("+");
}
