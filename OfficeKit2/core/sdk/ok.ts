// OfficeKit module SDK, API version 1.
// Served by the core at /_sdk/ok.js so a module always gets the SDK that matches its core.
// Everything goes through ONE door: the core command `module_call`. The core decides who is
// calling from the window the call came from; nothing in here is trusted for that.

type CoreError = { code: string; message: string };
type Handler = (payload: any) => void;
type Bytes = Uint8Array;
type FileFilter = { name: string; extensions: string[] };

const internals = (window as any).__TAURI_INTERNALS__;

function toError(e: unknown): CoreError {
  if (e && typeof e === "object" && "message" in (e as any)) {
    const o = e as any;
    return { code: String(o.code ?? "error"), message: String(o.message) };
  }
  return { code: "error", message: String(e) };
}

function call<T = any>(method: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!internals || typeof internals.invoke !== "function") {
    return Promise.reject({ code: "no-core", message: "This page isn't running inside OfficeKit." } as CoreError);
  }
  return internals.invoke("module_call", { method, args }).catch((e: unknown) => {
    throw toError(e);
  });
}

// ---- bytes <-> base64
function toBase64(b: Bytes): string {
  let s = "";
  const CH = 0x8000;
  for (let i = 0; i < b.length; i += CH) s += String.fromCharCode.apply(null, Array.from(b.subarray(i, i + CH)));
  return btoa(s);
}
function fromBase64(s: string): Bytes {
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
function encodeData(data: string | Bytes | ArrayBuffer): { encoding: string; data: string } {
  if (typeof data === "string") return { encoding: "utf8", data };
  const b = data instanceof Uint8Array ? data : new Uint8Array(data);
  return { encoding: "base64", data: toBase64(b) };
}
function decodeData(r: { encoding: string; data: string }, as: string): string | Bytes {
  return r.encoding === "base64" ? (as === "text" ? new TextDecoder().decode(fromBase64(r.data)) : fromBase64(r.data)) : as === "bytes" ? new TextEncoder().encode(r.data) : r.data;
}

// ---- events from the core. Events that arrive before anyone listens are kept and replayed.
const handlers: Record<string, Handler[]> = {};
const backlog: Record<string, any[]> = {};
function dispatch(name: string, payload: any) {
  const list = handlers[name];
  if (!list || list.length === 0) {
    (backlog[name] ||= []).push(payload);
    if (backlog[name].length > 200) backlog[name].shift();
    return;
  }
  for (const h of list.slice()) {
    try {
      h(payload);
    } catch (e) {
      console.error(e);
    }
  }
}

// The theme: the core puts the current setting in front of this file, so the first paint is already right.
// "system" follows Windows (ok.css does that with a media query); "light" and "dark" are explicit.
function applyTheme(t: string) {
  if (t === "light" || t === "dark" || t === "system") document.documentElement.dataset.theme = t;
}
applyTheme((window as any).__okTheme || "system");
handlers["theme.changed"] = [(p: { theme: string }) => applyTheme(p.theme)];

let kind = "page";
const hello = call("_hello")
  .then((r) => {
    kind = r.kind;
    applyTheme(r.theme);
    if (kind === "popup") window.addEventListener("keydown", (e) => e.key === "Escape" && call("ui.close").catch(() => {}));
    return r;
  })
  .catch(() => null);

// Reading text gives a string, reading bytes gives a Uint8Array (overloads, so modules need no casts).
function filesRead(path: string, opts?: { as?: "text" }): Promise<string>;
function filesRead(path: string, opts: { as: "bytes" }): Promise<Bytes>;
function filesRead(path: string, opts: { as?: "text" | "bytes" } = {}): Promise<any> {
  return call("files.read", { path, opts }).then((r) => decodeData(r, opts.as ?? "text"));
}
function readPicked(handle: string, opts?: { as?: "bytes" }): Promise<Bytes>;
function readPicked(handle: string, opts: { as: "text" }): Promise<string>;
function readPicked(handle: string, opts: { as?: "text" | "bytes" } = {}): Promise<any> {
  return call("files.readPicked", { handle, opts }).then((r) => decodeData(r, opts.as ?? "bytes"));
}

const ok = {
  api: 1,
  /** Resolves once the core has said hello (events can flow). */
  hello: () => hello,
  /** Tell the core the module has drawn (used for timing and the watchdog). */
  ready: () => call("ready"),
  /** Round trip to the core; resolves with the core's clock in ms. */
  ping: () => call<number>("ping"),
  on(name: string, fn: Handler) {
    (handlers[name] ||= []).push(fn);
    const queued = backlog[name];
    if (queued && queued.length) {
      delete backlog[name];
      queued.forEach((p) => dispatch(name, p));
    }
    return () => ok.off(name, fn);
  },
  off(name: string, fn: Handler) {
    handlers[name] = (handlers[name] || []).filter((h) => h !== fn);
  },
  storage: {
    get: <T = any>(key: string) => call<T | null>("storage.get", { key }),
    set: (key: string, value: unknown) => call<void>("storage.set", { key, value }),
    delete: (key: string) => call<void>("storage.delete", { key }),
    keys: () => call<string[]>("storage.keys"),
  },
  files: {
    read: filesRead as {
      (path: string, opts?: { as?: "text" }): Promise<string>;
      (path: string, opts: { as: "bytes" }): Promise<Bytes>;
    },
    write: (path: string, data: string | Bytes | ArrayBuffer) => call<void>("files.write", { path, data: encodeData(data) }),
    /** `modified` is milliseconds since 1970 (what `Date` takes). */
    list: (path = "") => call<{ name: string; isDir: boolean; size: number; modified: number }[]>("files.list", { path }),
    delete: (path: string) => call<void>("files.delete", { path }),
    /** Move or rename inside the module's own folder. It never replaces an existing file. */
    move: (from: string, to: string) => call<void>("files.move", { from, to }),
    pick: (opts: { multiple?: boolean; filters?: FileFilter[] } = {}) => call<{ handle: string; name: string; size: number }[]>("files.pick", { opts }),
    readPicked: readPicked as {
      (handle: string, opts?: { as?: "bytes" }): Promise<Bytes>;
      (handle: string, opts: { as: "text" }): Promise<string>;
    },
    saveAs: (opts: { defaultName?: string; filters?: FileFilter[] }, data: string | Bytes | ArrayBuffer) =>
      call<{ saved: boolean; name?: string }>("files.saveAs", { opts, data: encodeData(data) }),
  },
  settings: {
    get: <T = any>(key: string) => call<T>("settings.get", { key }),
  },
  clipboard: {
    writeText: (text: string) => call<void>("clipboard.writeText", { text }),
    readText: () => call<string>("clipboard.readText"),
  },
  search: {
    publish: (items: { id: string; title: string; subtitle?: string; keywords?: string[] }[]) => call<number>("search.publish", { items }),
  },
  notify: (title: string, body = "") => call<void>("notify", { title, body }),
  /** Send an event to this module's OTHER open pages and pop-ups (never to other modules). Receive it with `ok.on(name, ...)`. */
  broadcast: (name: string, data: unknown = null) => call<void>("broadcast", { name, data }),
  /** A typed command that ran in a hidden page is finished. OfficeKit closes the page (it does so after 10 seconds anyway). */
  done: () => call<void>("done"),
  ui: {
    toast: (text: string) => call<void>("ui.toast", { text }),
    close: () => call<void>("ui.close"),
  },
};

// the core calls these (through the module's own window only)
(window as any).__ok = {
  _dispatch: dispatch,
  _ping: () => call("_pong").catch(() => {}),
};
Object.defineProperty(window, "ok", { value: Object.freeze(ok), writable: false, configurable: false });
