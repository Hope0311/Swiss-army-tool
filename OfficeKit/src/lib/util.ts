// Small shared helpers: fuzzy matching, hotkey capture, theme, time formatting.

/** Score a query against text. Returns -1 for no match; higher is better. */
export function fuzzy(query: string, text: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const t = text.toLowerCase();
  let total = 0;
  for (const tok of q.split(/\s+/)) {
    const i = t.indexOf(tok);
    if (i >= 0) {
      const wordStart = i === 0 || /[\s\-_.@/]/.test(t[i - 1]);
      total += 100 - Math.min(i, 50) + (wordStart ? 25 : 0) - Math.min(t.length, 100) / 20;
      continue;
    }
    // Typo-tolerant fallback: the letters must appear in order and close together (and only in short text).
    if (tok.length < 3 || t.length > 100) return -1;
    let pos = -1;
    let gaps = 0;
    for (const ch of tok) {
      const n = t.indexOf(ch, pos + 1);
      if (n < 0) return -1;
      if (pos >= 0) gaps += n - pos - 1;
      pos = n;
    }
    if (gaps > tok.length + 1) return -1;
    total += Math.max(5, 40 - gaps);
  }
  return total;
}

/** Wrap matched query tokens in <mark> (text is HTML-escaped first). */
export function highlight(text: string, query: string): string {
  const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const toks = query.trim().split(/\s+/).filter(Boolean).map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (!toks.length) return esc(text);
  return esc(text).replace(new RegExp(`(${toks.map(esc).join("|")})`, "gi"), "<mark>$1</mark>");
}

const KEYNAMES: Record<string, string> = {
  Space: "Space", Enter: "Enter", Tab: "Tab", Backspace: "Backspace", Delete: "Delete", Insert: "Insert",
  Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
  ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
  Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Semicolon: ";", Quote: "'",
  Comma: ",", Period: ".", Slash: "/", Backslash: "\\",
};

/** Turn a keydown into a Tauri accelerator like "Ctrl+Alt+K", or null while only modifiers are held. */
export function accelFromEvent(e: KeyboardEvent): string | null {
  let key: string | undefined;
  if (/^Key[A-Z]$/.test(e.code)) key = e.code.slice(3);
  else if (/^Digit\d$/.test(e.code)) key = e.code.slice(5);
  else if (/^F\d{1,2}$/.test(e.code)) key = e.code;
  else key = KEYNAMES[e.code];
  if (!key) return null;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean) as string[];
  return [...mods, key].join("+");
}

export function applyTheme(theme: "system" | "light" | "dark") {
  const el = document.documentElement;
  if (theme === "system") el.removeAttribute("data-theme");
  else el.setAttribute("data-theme", theme);
}

const pad = (n: number) => String(n).padStart(2, "0");

export function fmtClock(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

export function fmtWhen(ms: number, now = Date.now()): string {
  const d = new Date(ms);
  const today = new Date(now);
  const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
  const t = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (sameDay(d, today)) return `Today ${t}`;
  const tom = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
  if (sameDay(d, tom)) return `Tomorrow ${t}`;
  const yest = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
  if (sameDay(d, yest)) return `Yesterday ${t}`;
  return d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" }) + " " + t;
}

export function noteTitle(content: string): string {
  const line = content.split(/\r?\n/).find((l) => l.trim()) ?? "";
  return line.replace(/^#+\s*/, "").trim() || "Untitled note";
}

/** Reactive-friendly clock: call inside $effect to tick every second. */
export function every(ms: number, fn: () => void): () => void {
  const h = setInterval(fn, ms);
  return () => clearInterval(h);
}

export function beep(times = 2) {
  try {
    const ctx = new AudioContext();
    for (let i = 0; i < times; i++) {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = "sine";
      o.frequency.value = i % 2 ? 660 : 880;
      g.gain.setValueAtTime(0.0001, ctx.currentTime + i * 0.28);
      g.gain.exponentialRampToValueAtTime(0.18, ctx.currentTime + i * 0.28 + 0.03);
      g.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + i * 0.28 + 0.25);
      o.connect(g).connect(ctx.destination);
      o.start(ctx.currentTime + i * 0.28);
      o.stop(ctx.currentTime + i * 0.28 + 0.27);
    }
    setTimeout(() => ctx.close(), times * 300 + 500);
  } catch { /* no audio available */ }
}

/** Svelte action: focus on mount and again when the (pre-created) window gets focus. */
export function autofocus(node: HTMLElement) {
  const f = () => {
    const a = document.activeElement;
    if (!a || a === document.body || a === node) node.focus();
  };
  queueMicrotask(f);
  const t = setTimeout(f, 60);
  window.addEventListener("focus", f);
  return { destroy() { clearTimeout(t); window.removeEventListener("focus", f); } };
}
