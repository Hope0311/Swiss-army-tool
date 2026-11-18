// Toasts, confirm dialog and navigation state.

export interface Toast { id: number; text: string; error: boolean; action?: { label: string; run: () => void } }

export const toasts = $state<Toast[]>([]);
let nextId = 1;

export function toast(text: string, opts: { error?: boolean; action?: Toast["action"]; ms?: number } = {}) {
  const t: Toast = { id: nextId++, text, error: !!opts.error, action: opts.action };
  toasts.push(t);
  const drop = () => { const i = toasts.findIndex((x) => x.id === t.id); if (i >= 0) toasts.splice(i, 1); };
  setTimeout(drop, opts.ms ?? (opts.error ? 7000 : opts.action ? 8000 : 3500));
  return drop;
}

export const fail = (e: unknown) => toast(typeof e === "string" ? e : e instanceof Error ? e.message : String(e), { error: true });

export const confirmState = $state<{ open: boolean; text: string; ok: string; resolve: ((v: boolean) => void) | null }>({
  open: false, text: "", ok: "OK", resolve: null,
});

export function ask(text: string, ok = "Delete"): Promise<boolean> {
  return new Promise((resolve) => {
    confirmState.open = true; confirmState.text = text; confirmState.ok = ok; confirmState.resolve = resolve;
  });
}
export function answer(v: boolean) {
  confirmState.open = false;
  confirmState.resolve?.(v);
  confirmState.resolve = null;
}

export const ROUTES = ["home", "pdf", "images", "notes", "templates", "contacts", "reminders", "files", "settings"] as const;
export type Route = (typeof ROUTES)[number];

export const nav = $state<{ route: Route; params: Record<string, unknown> }>({ route: "home", params: {} });
export function go(route: Route, params: Record<string, unknown> = {}) {
  nav.route = route;
  nav.params = params;
}

/** Pages register work to finish (e.g. save a draft) before the main window is closed to the tray. */
export const flushers = new Set<() => unknown>();

/** Files dropped on the window; tool pages watch `nonce` and pick up `paths`. */
export const drops = $state<{ paths: string[]; nonce: number; over: boolean; consumed: number }>({ paths: [], nonce: 0, over: false, consumed: 0 });

/** Returns newly dropped paths once (so a page opened later doesn't re-add old drops). */
export function takeDrop(): string[] | null {
  if (drops.nonce === drops.consumed) return null;
  drops.consumed = drops.nonce;
  return $state.snapshot(drops.paths);
}
