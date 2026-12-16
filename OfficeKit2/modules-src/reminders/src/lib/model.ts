// The Reminders rules as plain functions (no OfficeKit calls in here, so they are easy to test).

import { fmtClock, nextDue, type Repeat } from "../../../_shared/when";
import { fmtWhen } from "../../../_shared/util";

export type Reminder = {
  id: string;
  text: string;
  /** When it is due, ms since 1970 */
  due: number;
  /** The time repeats are counted from (the first due time) */
  anchor: number;
  repeat: Repeat;
  done: boolean;
  doneAt?: number;
  created: number;
};

export type Timer = {
  id: string;
  label: string;
  kind: "timer" | "stopwatch";
  totalMs: number;
  state: "running" | "paused" | "finished";
  /** timers: when it ends (while running) */
  endAt: number;
  /** timers: time left (while paused) */
  remainingMs: number;
  /** stopwatches: when it was last started, and the time before that */
  startedAt: number;
  elapsedMs: number;
};

export type Data = { version: 1; reminders: Reminder[]; timers: Timer[] };
export const emptyData = (): Data => ({ version: 1, reminders: [], timers: [] });
export const FILE = "reminders.json";

export type Job = { id: string; at: number; anchor?: number; repeat: Repeat; title: string; body?: string; actions?: { id: string; label: string }[]; snooze?: number[] };
export type JobInfo = { id: string; at: number; snoozed?: number };

export const reminderJobId = (id: string) => `r:${id}`;
export const timerJobId = (id: string) => `t:${id}`;

/** What the core should show when a reminder is due: Done, plus Snooze 10 min and 1 hour (the core does the snoozing). */
export function reminderJob(r: Reminder): Job {
  return { id: reminderJobId(r.id), at: r.due, anchor: r.anchor, repeat: r.repeat, title: r.text, actions: [{ id: "done", label: "Done" }], snooze: [10, 60] };
}

export function timerJob(t: Timer): Job {
  return { id: timerJobId(t.id), at: t.endAt, repeat: "none", title: `Timer done: ${t.label || "Timer"}`, actions: [{ id: "plus5", label: "+5 min" }], snooze: [] };
}

export function normalize(d: Partial<Data> | null | undefined): Data {
  const reminders = Array.isArray(d?.reminders) ? d!.reminders.filter((r) => r && typeof r.id === "string" && typeof r.text === "string" && Number.isFinite(r.due)) : [];
  for (const r of reminders) {
    r.repeat ??= "none";
    r.anchor ??= r.due;
    r.done = !!r.done;
    r.created ??= r.due;
  }
  const timers = Array.isArray(d?.timers) ? d!.timers.filter((t) => t && typeof t.id === "string") : [];
  return { version: 1, reminders, timers };
}

// ---- lists

export function upcoming(list: Reminder[]): Reminder[] {
  return list.filter((r) => !r.done && r.repeat === "none").sort((a, b) => a.due - b.due);
}
export function repeating(list: Reminder[]): Reminder[] {
  return list.filter((r) => !r.done && r.repeat !== "none").sort((a, b) => a.due - b.due);
}
export function doneList(list: Reminder[]): Reminder[] {
  return list.filter((r) => r.done).sort((a, b) => (b.doneAt ?? 0) - (a.doneAt ?? 0));
}

// ---- changing reminders

export function addReminder(d: Data, r: { id: string; text: string; due: number; repeat?: Repeat }, now: number): Data {
  d.reminders.push({ id: r.id, text: r.text, due: r.due, anchor: r.due, repeat: r.repeat ?? "none", done: false, created: now });
  return d;
}

/** Done: a one-off is finished, a repeating one moves to its next time. */
export function markDone(r: Reminder, now: number): Reminder {
  if (r.repeat !== "none") {
    const n = nextDue(r.anchor, r.repeat, now);
    if (n !== null) return { ...r, due: n };
  }
  return { ...r, done: true, doneAt: now };
}

export function reopen(r: Reminder, now: number): Reminder {
  return { ...r, done: false, doneAt: undefined, due: Math.max(r.due, now + 60_000), anchor: Math.max(r.due, now + 60_000) };
}

/**
 * OfficeKit's scheduler has already moved a repeating reminder on (the alert was answered or dismissed, or time was missed)
 * and has finished one-off jobs. Bring the file in line with that. `jobs` is `ok.schedule.list()`.
 */
export function reconcile(d: Data, jobs: JobInfo[], now: number): boolean {
  let changed = false;
  const by = new Map(jobs.map((j) => [j.id, j]));
  for (const r of d.reminders) {
    if (r.done) continue;
    const j = by.get(reminderJobId(r.id));
    if (j && r.repeat !== "none" && j.at > r.due) {
      r.due = j.at;
      changed = true;
    }
  }
  for (const t of d.timers) {
    if (t.kind === "timer" && t.state === "running" && t.endAt <= now) {
      t.state = "finished";
      t.remainingMs = 0;
      changed = true;
    }
  }
  return changed;
}

/** The core's scheduler handled a button on an alert. `actionId` is what the person pressed. */
export function applyAction(d: Data, jobId: string, actionId: string, jobs: JobInfo[], now: number): { data: Data; touched: string | null } {
  if (jobId.startsWith("r:")) {
    const id = jobId.slice(2);
    const r = d.reminders.find((x) => x.id === id);
    if (r && actionId === "done") {
      const j = jobs.find((x) => x.id === jobId);
      // a repeating reminder: the scheduler already moved it on; a one-off: it is finished
      if (r.repeat !== "none" && j) r.due = j.at;
      else Object.assign(r, markDone(r, now));
      return { data: d, touched: r.id };
    }
  } else if (jobId.startsWith("t:")) {
    const t = d.timers.find((x) => x.id === jobId.slice(2));
    if (t && actionId === "plus5") {
      // the timer has run out (the alert is the proof), even if nobody has updated the file yet
      if (t.state === "running" && t.endAt <= now) Object.assign(t, { state: "finished", remainingMs: 0 });
      extendTimer(t, 5, now);
      return { data: d, touched: t.id };
    }
  }
  return { data: d, touched: null };
}

// ---- timers

export function newTimer(id: string, label: string, minutes: number, now: number): Timer {
  const total = Math.round(minutes * 60_000);
  return { id, label: label.trim(), kind: "timer", totalMs: total, state: "running", endAt: now + total, remainingMs: total, startedAt: now, elapsedMs: 0 };
}
export function newStopwatch(id: string, label: string, now: number): Timer {
  return { id, label: label.trim(), kind: "stopwatch", totalMs: 0, state: "running", endAt: 0, remainingMs: 0, startedAt: now, elapsedMs: 0 };
}

export function timerLeft(t: Timer, now: number): number {
  if (t.kind === "stopwatch") return t.state === "running" ? t.elapsedMs + now - t.startedAt : t.elapsedMs;
  return t.state === "running" ? Math.max(0, t.endAt - now) : t.state === "finished" ? 0 : t.remainingMs;
}

export function timerShown(t: Timer, now: number): string {
  return t.state === "finished" && t.kind === "timer" ? "Done!" : fmtClock(timerLeft(t, now));
}

export function pauseTimer(t: Timer, now: number) {
  if (t.state !== "running") return;
  if (t.kind === "timer") t.remainingMs = Math.max(0, t.endAt - now);
  else t.elapsedMs += now - t.startedAt;
  t.state = "paused";
}
export function resumeTimer(t: Timer, now: number) {
  if (t.state !== "paused") return;
  if (t.kind === "timer") {
    if (t.remainingMs <= 0) t.remainingMs = t.totalMs;
    t.endAt = now + t.remainingMs;
  } else t.startedAt = now;
  t.state = "running";
}
export function resetTimer(t: Timer) {
  t.state = "paused";
  t.remainingMs = t.totalMs;
  t.elapsedMs = 0;
}
/** "+1 min" / "+5 min": extends a running or paused timer, or restarts a finished one for that long. */
export function extendTimer(t: Timer, minutes: number, now: number) {
  if (t.kind !== "timer") return;
  const ms = Math.round(minutes * 60_000);
  if (t.state === "finished") {
    t.totalMs = ms;
    t.endAt = now + ms;
    t.remainingMs = ms;
    t.state = "running";
  } else if (t.state === "running") {
    t.endAt += ms;
    t.totalMs += ms;
  } else {
    t.remainingMs += ms;
    t.totalMs += ms;
  }
}

/** `t 10`, `t 10 tea`, `t 1.5h`, `t 90s soup`: minutes by default. Null when no time is found. */
export function parseTimerText(text: string): { minutes: number; label: string } | null {
  const m = /^\s*(\d+(?:[.,]\d+)?)\s*(hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)?\b\s*(.*)$/i.exec(text);
  if (!m) return null;
  const n = parseFloat(m[1].replace(",", "."));
  const u = (m[2] ?? "m").toLowerCase();
  const minutes = u.startsWith("h") ? n * 60 : u.startsWith("s") ? n / 60 : n;
  if (!(minutes > 0) || minutes > 24 * 60) return null;
  return { minutes, label: m[3].trim() };
}

// ---- Quick Search

export function searchItems(list: Reminder[], now = Date.now()) {
  return [...upcoming(list), ...repeating(list)]
    .sort((a, b) => a.due - b.due)
    .slice(0, 200)
    .map((r) => ({ id: reminderJobId(r.id), title: r.text, subtitle: fmtWhen(r.due, now), keywords: [r.text] }));
}
