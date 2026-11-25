// Reply-template placeholder engine. Pure functions.

export const BUILTIN_FIELDS = ["date", "time", "tomorrow"] as const;

const PLACEHOLDER = /\{([A-Za-z_][\w ]*?)\}/g;

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const pad = (n: number) => String(n).padStart(2, "0");

/** Format a date. Tokens: DD, D, MMM, MM, YYYY, YY. Default "D MMM YYYY" -> "16 Nov 2026". */
export function formatDate(d: Date, fmt = "D MMM YYYY"): string {
  return fmt.replace(/YYYY|YY|MMM|MM|DD|D/g, (t) => {
    switch (t) {
      case "YYYY": return String(d.getFullYear());
      case "YY": return String(d.getFullYear()).slice(-2);
      case "MMM": return MONTHS[d.getMonth()];
      case "MM": return pad(d.getMonth() + 1);
      case "DD": return pad(d.getDate());
      default: return String(d.getDate());
    }
  });
}

export function formatTime(d: Date): string {
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Unique placeholder names in order of first appearance (lower-case keys kept as written). */
export function extractFields(body: string): string[] {
  const seen: string[] = [];
  for (const m of body.matchAll(PLACEHOLDER)) {
    if (!seen.includes(m[1])) seen.push(m[1]);
  }
  return seen;
}

/** Fields the user has to fill in (everything except the auto-filled ones). */
export function blankFields(body: string): string[] {
  return extractFields(body).filter((f) => !(BUILTIN_FIELDS as readonly string[]).includes(f));
}

export function autoValues(now: Date, dateFormat = "D MMM YYYY"): Record<string, string> {
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  return { date: formatDate(now, dateFormat), time: formatTime(now), tomorrow: formatDate(tomorrow, dateFormat) };
}

/** Fill placeholders. Unknown / empty fields are left as-is so nothing silently disappears. */
export function fillTemplate(
  body: string,
  values: Record<string, string>,
  now: Date = new Date(),
  dateFormat = "D MMM YYYY",
): string {
  const all = { ...autoValues(now, dateFormat), ...values };
  return body.replace(PLACEHOLDER, (whole, key: string) => {
    const v = all[key];
    return v !== undefined && v !== "" ? v : whole;
  });
}

/** Minimal HTML version for pasting into Outlook: escapes text and keeps line breaks. */
export function toHtml(text: string): string {
  const esc = text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return `<div style="font-family:Calibri,Arial,sans-serif;font-size:11pt">${esc.replace(/\r?\n/g, "<br>")}</div>`;
}
