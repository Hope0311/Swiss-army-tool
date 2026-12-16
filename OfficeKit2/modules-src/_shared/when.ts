// Dates and times for the reminder tools: how a time is shown, and the repeat maths.
// The repeat maths mirrors what OfficeKit's scheduler does, so a reminder marked done on screen and one answered on an alert agree.

export type Repeat = "none" | "daily" | "weekdays" | "weekly" | "monthly" | "yearly";
export const REPEAT_LABEL: Record<Repeat, string> = { none: "", daily: "Daily", weekdays: "Weekdays", weekly: "Weekly", monthly: "Monthly", yearly: "Yearly" };

const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const pad = (n: number) => String(n).padStart(2, "0");

/** "10:00 AM" */
export function clock12(d: Date): string {
  const h = d.getHours();
  return `${h % 12 === 0 ? 12 : h % 12}:${pad(d.getMinutes())} ${h < 12 ? "AM" : "PM"}`;
}

/** The live preview: "Friday 28 Nov, 10:00 AM". */
export function describeLong(d: Date): string {
  return `${WEEKDAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}, ${clock12(d)}`;
}

/** "Friday 28 Nov" */
export function describeDay(d: Date): string {
  return `${WEEKDAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

export const ymdOf = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());

/** Add calendar months from `base`, landing on the last day of a shorter month (31 Jan + 1 month = 28 Feb). */
function addMonths(base: Date, months: number): Date {
  const total = base.getMonth() + months;
  const y = base.getFullYear() + Math.floor(total / 12);
  const m = ((total % 12) + 12) % 12;
  const last = new Date(y, m + 1, 0).getDate();
  return new Date(y, m, Math.min(base.getDate(), last), base.getHours(), base.getMinutes(), base.getSeconds());
}

/** The first time strictly after `now` of something that repeats, counted from its original time `anchor` (ms). Null for "none". */
export function nextDue(anchor: number, repeat: Repeat, now: number): number | null {
  if (repeat === "none") return null;
  const base = new Date(anchor);
  for (let k = 1; k < 20000; k++) {
    let c: Date;
    if (repeat === "daily" || repeat === "weekdays") {
      c = new Date(base.getFullYear(), base.getMonth(), base.getDate() + k, base.getHours(), base.getMinutes());
      if (repeat === "weekdays" && (c.getDay() === 0 || c.getDay() === 6)) continue;
    } else if (repeat === "weekly") c = new Date(base.getFullYear(), base.getMonth(), base.getDate() + 7 * k, base.getHours(), base.getMinutes());
    else if (repeat === "monthly") c = addMonths(base, k);
    else c = addMonths(base, 12 * k);
    if (c.getTime() > now) return c.getTime();
  }
  return null;
}

/** A due date held as text ("2026-11-28") and optional time ("09:30") as a Date. */
export function fromParts(ymd: string, hm?: string | null): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd);
  if (!m) return null;
  const t = hm ? /^(\d{2}):(\d{2})$/.exec(hm) : null;
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), t ? Number(t[1]) : 0, t ? Number(t[2]) : 0);
}

export function fmtClock(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return h ? `${h}:${pad(m)}:${pad(sec)}` : `${m}:${pad(sec)}`;
}
