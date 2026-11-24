// The message bridge: the ONLY way a module frame reaches Rust.
import { invoke } from "@tauri-apps/api/core";

export const MOD_BASE = "http://okmod.localhost";

export type Mod = { id: string; name: string; version: string; entry: string; permissions: string[]; hotkey?: string };

type Method = { perm: string | null; run: (id: string, a: any) => Promise<unknown> };

const methods: Record<string, Method> = {
  ping: { perm: null, run: () => invoke("ping") },
  "storage.get": { perm: null, run: (id, a) => invoke("storage_get", { moduleId: id, key: String(a.key) }) },
  "storage.set": { perm: null, run: (id, a) => invoke("storage_set", { moduleId: id, key: String(a.key), value: a.value ?? null }) },
  "clipboard.write": { perm: "clipboard", run: (_id, a) => invoke("clipboard_write", { text: String(a.text) }) },
  "spike.log": { perm: null, run: (id, a) => invoke("log_line", { msg: `[${id}] ${String(a.msg)}` }) },
};

export function createBridge(getMod: (id: string) => Mod | undefined, onReady: (id: string) => void) {
  // Trusted identity: which iframe window belongs to which module. Set only by the shell.
  const frames = new Map<Window, string>();

  window.addEventListener("message", async (ev) => {
    const id = ev.source ? frames.get(ev.source as Window) : undefined;
    if (!id) return; // unknown window -> ignore
    const d = ev.data;
    if (!d || d.ok !== 1) return;
    if (d.kind === "ready") return onReady(id);
    if (d.kind !== "call") return;
    // Any module id the message claims about itself (d.moduleId, d.args.moduleId ...) is never read.
    const reply = (extra: object) => (ev.source as Window).postMessage({ ok: 1, kind: "reply", id: d.id, ...extra }, "*");
    const mod = getMod(id);
    const m = methods[d.method];
    if (!mod || !m) return reply({ error: `unknown method: ${d.method}` });
    if (m.perm && !mod.permissions.includes(m.perm)) {
      invoke("log_line", { msg: `DENIED ${id} -> ${d.method} (needs '${m.perm}')` });
      return reply({ error: `permission denied: ${m.perm}` });
    }
    try {
      reply({ result: await m.run(id, d.args ?? {}) });
    } catch (e) {
      reply({ error: String(e) });
    }
  });

  return {
    register: (w: Window, id: string) => frames.set(w, id),
    unregister: (w: Window) => frames.delete(w),
  };
}

export function makeFrame(m: Mod, query = ""): HTMLIFrameElement {
  const el = document.createElement("iframe");
  el.setAttribute("sandbox", "allow-scripts"); // deliberately NO allow-same-origin
  el.src = `${MOD_BASE}/${m.id}/${m.entry}${query}`;
  return el;
}
