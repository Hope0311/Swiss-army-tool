// Small helpers ported from OfficeKit 1.0 (src/lib/util.ts): fuzzy matching, highlighting, titles and dates.

/** Score a query against text. Returns -1 for no match; higher is better. */
export function fuzzy(query: string, text: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  return fuzzyLower(q, text.toLowerCase());
}

/** Same as `fuzzy`, for callers that already hold the lower-cased query and text (saves work on long lists). */
export function fuzzyLower(q: string, t: string): number {
  if (!q) return 0;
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

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** Wrap matched query tokens in <mark> (text is HTML-escaped first). */
export function highlight(text: string, query: string): string {
  const toks = query
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (!toks.length) return esc(text);
  return esc(text).replace(new RegExp(`(${toks.map(esc).join("|")})`, "gi"), "<mark>$1</mark>");
}

export const pad = (n: number) => String(n).padStart(2, "0");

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
  return (
    d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" }) +
    " " +
    t
  );
}

/** The first non-empty line without leading `#`s. */
export function noteTitle(content: string): string {
  const line = content.split(/\r?\n/).find((l) => l.trim()) ?? "";
  return line.replace(/^#+\s*/, "").trim() || "Untitled note";
}
