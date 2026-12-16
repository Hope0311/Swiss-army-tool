// Reminders on disk (`reminders.json` in the module's own files) and in OfficeKit's scheduler.
// Every page of this module (the main page, the pop-up, the hidden typed-command page) uses these same functions.

import { mutateJson, newId, readJson } from "../../../_shared/data";
import type { Repeat } from "../../../_shared/when";
import {
  FILE,
  addReminder,
  applyAction,
  emptyData,
  extendTimer,
  markDone,
  newStopwatch,
  newTimer,
  normalize,
  pauseTimer,
  reconcile,
  reminderJob,
  reminderJobId,
  reopen,
  resetTimer,
  resumeTimer,
  searchItems,
  timerJob,
  timerJobId,
  type Data,
  type JobInfo,
  type Reminder,
} from "./model";

const fresh = () => emptyData();

async function scheduled(): Promise<JobInfo[]> {
  try {
    return (await ok.schedule.list()) as JobInfo[];
  } catch {
    return [];
  }
}

/** Put the scheduler in line with one reminder or timer: a job for what is waiting, none for what is finished. */
async function setJobFor(d: Data, ids: string[]) {
  for (const id of ids) {
    const r = d.reminders.find((x) => x.id === id);
    const t = d.timers.find((x) => x.id === id);
    if (r) {
      if (r.done) await ok.schedule.cancel(reminderJobId(id)).catch(() => {});
      else await ok.schedule.set(reminderJob(r)).catch(() => {});
    } else if (t) {
      if (t.kind === "timer" && t.state === "running") await ok.schedule.set(timerJob(t)).catch(() => {});
      else await ok.schedule.cancel(timerJobId(id)).catch(() => {});
    } else {
      await ok.schedule.cancel(reminderJobId(id)).catch(() => {});
      await ok.schedule.cancel(timerJobId(id)).catch(() => {});
    }
  }
}

export const announce = () => ok.broadcast("reminders.changed", {}).catch(() => {});
export const publishSearch = (d: Data) => ok.search.publish(searchItems(d.reminders)).catch(() => {});

async function after(d: Data, ids: string[]) {
  await setJobFor(d, ids);
  await announce();
  await publishSearch(d);
}

export async function load(): Promise<Data> {
  return normalize(await readJson(FILE, fresh()));
}

/** Read everything and bring it in line with the scheduler (it may have moved repeating reminders on while this page was closed). */
export async function sync(): Promise<Data> {
  const now = Date.now();
  const jobs = await scheduled();
  let changed = false;
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    changed = reconcile(n, jobs, now);
    return n;
  });
  // anything waiting must have a job (for example after a data folder change or a reset of the schedule)
  const have = new Set(jobs.map((j) => j.id));
  for (const r of d.reminders) if (!r.done && !have.has(reminderJobId(r.id)) && (r.repeat !== "none" || r.due > now)) await ok.schedule.set(reminderJob(r)).catch(() => {});
  for (const t of d.timers) if (t.kind === "timer" && t.state === "running" && t.endAt > now && !have.has(timerJobId(t.id))) await ok.schedule.set(timerJob(t)).catch(() => {});
  if (changed) await publishSearch(d);
  await publishSearch(d);
  return d;
}

// ---- reminders

export async function createReminder(text: string, due: number, repeat: Repeat = "none"): Promise<Reminder> {
  const id = newId();
  const d = await mutateJson(FILE, fresh, (data) => addReminder(normalize(data), { id, text: text.trim(), due, repeat }, Date.now()));
  await after(d, [id]);
  return d.reminders.find((r) => r.id === id)!;
}

export async function editReminder(id: string, patch: { text: string; due: number; repeat: Repeat }) {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    const r = n.reminders.find((x) => x.id === id);
    if (r) Object.assign(r, { text: patch.text.trim(), due: patch.due, anchor: patch.due, repeat: patch.repeat, done: false, doneAt: undefined });
    return n;
  });
  await after(d, [id]);
}

export async function completeReminder(id: string) {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.reminders = n.reminders.map((r) => (r.id === id && !r.done ? markDone(r, Date.now()) : r));
    return n;
  });
  await after(d, [id]);
}

export async function reopenReminder(id: string) {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.reminders = n.reminders.map((r) => (r.id === id && r.done ? reopen(r, Date.now()) : r));
    return n;
  });
  await after(d, [id]);
}

export async function deleteReminder(id: string): Promise<Reminder | null> {
  let gone: Reminder | null = null;
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    gone = n.reminders.find((r) => r.id === id) ?? null;
    n.reminders = n.reminders.filter((r) => r.id !== id);
    return n;
  });
  await after(d, [id]);
  return gone;
}

/** Undo a delete: put the reminder back as it was. */
export async function restoreReminder(r: Reminder) {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    if (!n.reminders.some((x) => x.id === r.id)) n.reminders.push(r);
    return n;
  });
  await after(d, [r.id]);
}

export async function clearDone() {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.reminders = n.reminders.filter((r) => !r.done);
    return n;
  });
  await announce();
  await publishSearch(d);
}

// ---- timers

export async function createTimer(label: string, minutes: number, stopwatch = false) {
  const id = newId();
  const now = Date.now();
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.timers.push(stopwatch ? newStopwatch(id, label, now) : newTimer(id, label, minutes, now));
    return n;
  });
  await after(d, [id]);
  return id;
}

export async function changeTimer(id: string, how: "pause" | "resume" | "reset" | "plus1" | "plus5" | "remove") {
  const now = Date.now();
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    if (how === "remove") {
      n.timers = n.timers.filter((t) => t.id !== id);
      return n;
    }
    const t = n.timers.find((x) => x.id === id);
    if (!t) return n;
    if (how === "pause") pauseTimer(t, now);
    else if (how === "resume") resumeTimer(t, now);
    else if (how === "reset") resetTimer(t);
    else extendTimer(t, how === "plus1" ? 1 : 5, now);
    return n;
  });
  await after(d, [id]);
}

// ---- a button on an alert

/** The person pressed Done (or +5 min) on an alert. Works from the main page or from a hidden page. */
export async function handleAction(jobId: string, actionId: string) {
  const now = Date.now();
  const jobs = await scheduled();
  let touched: string | null = null;
  const d = await mutateJson(FILE, fresh, (data) => {
    const r = applyAction(normalize(data), jobId, actionId, jobs, now);
    touched = r.touched;
    return r.data;
  });
  if (touched) await after(d, [touched]);
}
