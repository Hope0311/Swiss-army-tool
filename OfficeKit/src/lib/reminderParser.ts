// Plain-English reminder parser. Pure functions, no I/O.
// Date order for numeric dates is day/month.

export interface ParsedReminder {
  /** What to be reminded about, with the time words removed. */
  text: string;
  /** Resolved due time, or null when no time of day was found. */
  due: Date | null;
  /** Day that was understood even when no time was (e.g. "tomorrow call Sam"). */
  day: Date | null;
}

const WEEKDAYS: Record<string, number> = {
  sun: 0, sunday: 0, mon: 1, monday: 1, tue: 2, tues: 2, tuesday: 2,
  wed: 3, wednesday: 3, thu: 4, thur: 4, thurs: 4, thursday: 4,
  fri: 5, friday: 5, sat: 6, saturday: 6,
};

const RELATIVE =
  /\bin\s+(\d+(?:\.\d+)?)\s*(minutes?|mins?|m|hours?|hrs?|h|days?|d)\b/i;
const NUMERIC_DATE = /\b(\d{1,2})\/(\d{1,2})(?:\/(\d{2,4}))?\b/;
const WEEKDAY =
  /\b(?:on\s+)?(monday|mon|tuesday|tues|tue|wednesday|wed|thursday|thurs|thur|thu|friday|fri|saturday|sat|sunday|sun)\b/i;
const WORD_DAY = /\b(?:on\s+)?(today|tomorrow|tmrw|tmr)\b/i;
const TIME_AMPM = /(?:\bat\s+|@\s*)?\b(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)(?!\w)/i;
const TIME_24 = /(?:\bat\s+|@\s*)?\b([01]?\d|2[0-3]):([0-5]\d)\b/;
const TIME_WORD = /(?:\bat\s+)?\b(noon|midnight)\b/i;

function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, d.getHours(), d.getMinutes());
}

function cleanText(s: string): string {
  return s.replace(/\s+/g, " ").replace(/^[\s,.:;\-–]+|[\s,.:;\-–]+$/g, "").trim();
}

interface Hm { h: number; m: number }

function extractTime(text: string): { rest: string; time: Hm | null } {
  let m = TIME_AMPM.exec(text);
  if (m) {
    let h = Number(m[1]);
    const min = m[2] ? Number(m[2]) : 0;
    if (h >= 1 && h <= 12 && min <= 59) {
      const pm = m[3].toLowerCase().startsWith("p");
      h = (h % 12) + (pm ? 12 : 0);
      return { rest: text.replace(m[0], " "), time: { h, m: min } };
    }
  }
  m = TIME_24.exec(text);
  if (m) return { rest: text.replace(m[0], " "), time: { h: Number(m[1]), m: Number(m[2]) } };
  m = TIME_WORD.exec(text);
  if (m) {
    const noon = m[1].toLowerCase() === "noon";
    return { rest: text.replace(m[0], " "), time: { h: noon ? 12 : 0, m: 0 } };
  }
  return { rest: text, time: null };
}

export function parseReminder(input: string, now: Date = new Date()): ParsedReminder {
  let text = ` ${input} `;

  // 1. Relative: "in 20m", "in 2 hours"
  const rel = RELATIVE.exec(text);
  if (rel) {
    const n = Number(rel[1]);
    const unit = rel[2].toLowerCase();
    let ms = 0;
    if (unit.startsWith("m")) ms = n * 60_000;
    else if (unit.startsWith("h")) ms = n * 3_600_000;
    else ms = n * 86_400_000;
    const due = new Date(now.getTime() + Math.round(ms));
    return { text: cleanText(text.replace(rel[0], " ")), due, day: startOfDay(due) };
  }

  // 2. Day: numeric date, weekday or today/tomorrow
  let day: Date | null = null;
  const nd = NUMERIC_DATE.exec(text);
  if (nd) {
    const dd = Number(nd[1]);
    const mm = Number(nd[2]);
    if (dd >= 1 && dd <= 31 && mm >= 1 && mm <= 12) {
      let year = now.getFullYear();
      if (nd[3]) {
        year = Number(nd[3]);
        if (year < 100) year += 2000;
      }
      day = new Date(year, mm - 1, dd);
      if (!nd[3] && day < startOfDay(now)) day = new Date(year + 1, mm - 1, dd);
      text = text.replace(nd[0], " ");
    }
  }
  let weekday: number | null = null;
  if (!day) {
    const wd = WORD_DAY.exec(text);
    if (wd) {
      day = startOfDay(now);
      if (wd[1].toLowerCase().startsWith("t") && wd[1].toLowerCase() !== "today") day = addDays(day, 1);
      text = text.replace(wd[0], " ");
    } else {
      const w = WEEKDAY.exec(text);
      if (w) {
        weekday = WEEKDAYS[w[1].toLowerCase()];
        text = text.replace(w[0], " ");
      }
    }
  }

  // 3. Time of day
  const { rest, time } = extractTime(text);
  text = rest;

  if (weekday !== null) {
    const today = startOfDay(now);
    let delta = (weekday - today.getDay() + 7) % 7;
    if (time) {
      const cand = new Date(today.getFullYear(), today.getMonth(), today.getDate() + delta, time.h, time.m);
      if (cand <= now) delta += 7;
    } else if (delta === 0) {
      delta = 7;
    }
    day = addDays(today, delta);
  }

  if (!time) return { text: cleanText(text), due: null, day };

  let due: Date;
  if (day) {
    due = new Date(day.getFullYear(), day.getMonth(), day.getDate(), time.h, time.m);
  } else {
    due = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time.h, time.m);
    if (due <= now) due = addDays(due, 1); // past times roll to tomorrow
  }
  return { text: cleanText(text), due, day: startOfDay(due) };
}

/** Human readable preview of the understood time, e.g. "Tue 17 Nov, 09:00". */
export function describeDue(d: Date): string {
  return d.toLocaleString("en-GB", {
    weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hour12: false,
  });
}
