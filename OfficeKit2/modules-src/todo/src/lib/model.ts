// The To-do rules as plain functions (no OfficeKit calls in here, so they are easy to test).

import { parseReminder } from "../../../_shared/reminderParser";
import { clock12, describeDay, fromParts, startOfDay, ymdOf } from "../../../_shared/when";

export type Task = {
  id: string;
  title: string;
  notes: string;
  /** "2026-11-28" or null */
  due: string | null;
  /** "09:30" or null (only with a due date) */
  time: string | null;
  star: boolean;
  done: boolean;
  /** Show an alert at the due time (needs a due time) */
  remind: boolean;
  created: number;
  completed?: number;
};

export type Data = { version: 1; tasks: Task[] };
export const FILE = "todo.json";
export const emptyData = (): Data => ({ version: 1, tasks: [] });
export type View = "today" | "upcoming" | "all" | "done";

export const jobId = (id: string) => `task:${id}`;

export function normalize(d: Partial<Data> | null | undefined): Data {
  const tasks = (Array.isArray(d?.tasks) ? d!.tasks : []).filter((t) => t && typeof t.id === "string" && typeof t.title === "string");
  for (const t of tasks) {
    t.notes = typeof t.notes === "string" ? t.notes : "";
    t.due = typeof t.due === "string" && /^\d{4}-\d{2}-\d{2}$/.test(t.due) ? t.due : null;
    t.time = t.due && typeof t.time === "string" && /^\d{2}:\d{2}$/.test(t.time) ? t.time : null;
    t.star = !!t.star;
    t.done = !!t.done;
    t.remind = !!t.remind && !!t.time;
    t.created = Number.isFinite(t.created) ? t.created : 0;
  }
  return { version: 1, tasks };
}

// ---- quick add

export type Understood = { title: string; due: string | null; time: string | null; star: boolean };

/** "send report fri" -> due Friday. "call Sam tomorrow 3pm" -> due tomorrow at 15:00. A "!" at either end means important. */
export function parseQuickAdd(input: string, now: Date = new Date()): Understood {
  let text = input.trim();
  let star = false;
  if (/^!+\s*/.test(text) || /\s*!+$/.test(text)) {
    star = true;
    text = text.replace(/^!+\s*/, "").replace(/\s*!+$/, "");
  }
  const p = parseReminder(text, now);
  if (p.due) return { title: p.text, due: ymdOf(p.due), time: `${String(p.due.getHours()).padStart(2, "0")}:${String(p.due.getMinutes()).padStart(2, "0")}`, star };
  if (p.day) return { title: p.text, due: ymdOf(p.day), time: null, star };
  return { title: p.text || text, due: null, time: null, star };
}

/** What was understood, in words, for the line under the box. */
export function describeUnderstood(u: Understood, now: Date = new Date()): string {
  const bits: string[] = [];
  if (u.due) {
    const d = fromParts(u.due, u.time)!;
    bits.push(`Due ${dayWord(d, now)}${u.time ? `, ${clock12(d)}` : ""}`);
  } else bits.push("No due date");
  if (u.star) bits.push("important");
  return bits.join(" · ");
}

function dayWord(d: Date, now: Date): string {
  const diff = Math.round((startOfDay(d).getTime() - startOfDay(now).getTime()) / 86_400_000);
  if (diff === 0) return "today";
  if (diff === 1) return "tomorrow";
  if (diff === -1) return "yesterday";
  return describeDay(d);
}

// ---- views

const today = (now: Date) => ymdOf(now);

export function isOverdue(t: Task, now: Date): boolean {
  if (t.done || !t.due) return false;
  if (t.due < today(now)) return true;
  if (t.due === today(now) && t.time) return fromParts(t.due, t.time)!.getTime() < now.getTime();
  return false;
}

export function isDueToday(t: Task, now: Date): boolean {
  return !t.done && t.due === today(now);
}

const byDue = (a: Task, b: Task) => (a.due ?? "9999").localeCompare(b.due ?? "9999") || (a.time ?? "").localeCompare(b.time ?? "");

/** Each view, in the order it is shown. Today = overdue + due today + starred; Upcoming = later dates, by date; All and Today keep the order the person arranged. */
export function viewTasks(tasks: Task[], view: View, now: Date): Task[] {
  const open = tasks.filter((t) => !t.done);
  switch (view) {
    case "today":
      return open.filter((t) => t.star || (t.due !== null && t.due <= today(now)));
    case "upcoming":
      return open.filter((t) => t.due !== null && t.due > today(now)).sort(byDue);
    case "all":
      return open;
    case "done":
      return tasks.filter((t) => t.done).sort((a, b) => (b.completed ?? 0) - (a.completed ?? 0));
  }
}

export function counts(tasks: Task[], now: Date): Record<View, number> {
  return { today: viewTasks(tasks, "today", now).length, upcoming: viewTasks(tasks, "upcoming", now).length, all: viewTasks(tasks, "all", now).length, done: viewTasks(tasks, "done", now).length };
}

/** The number next to the sidebar entry: open tasks that are overdue or due today. */
export function badgeCount(tasks: Task[], now: Date): number {
  return tasks.filter((t) => isOverdue(t, now) || isDueToday(t, now)).length;
}

export function dueLabel(t: Task, now: Date): string {
  if (!t.due) return "";
  const d = fromParts(t.due, t.time)!;
  const word = dayWord(d, now);
  const day = word === "today" || word === "tomorrow" || word === "yesterday" ? word[0].toUpperCase() + word.slice(1) : word;
  return `${day}${t.time ? ` ${clock12(d)}` : ""}`;
}

// ---- order

/** Move a task to just before another one (or to the end when `beforeId` is null). Only the order of the list changes. */
export function moveBefore(tasks: Task[], id: string, beforeId: string | null): Task[] {
  const from = tasks.findIndex((t) => t.id === id);
  if (from < 0 || id === beforeId) return tasks;
  const out = tasks.slice();
  const [t] = out.splice(from, 1);
  const to = beforeId === null ? out.length : out.findIndex((x) => x.id === beforeId);
  out.splice(to < 0 ? out.length : to, 0, t);
  return out;
}

/** Keyboard move inside what is on screen: swap places with the neighbour above or below. `shown` is the visible ids in order. */
export function moveByKey(tasks: Task[], shown: string[], id: string, dir: -1 | 1): Task[] {
  const i = shown.indexOf(id);
  const j = i + dir;
  if (i < 0 || j < 0 || j >= shown.length) return tasks;
  return dir === -1 ? moveBefore(tasks, id, shown[j]) : moveBefore(tasks, id, nextAfter(tasks, shown[j]));
}

function nextAfter(tasks: Task[], id: string): string | null {
  const i = tasks.findIndex((t) => t.id === id);
  return i >= 0 && i + 1 < tasks.length ? tasks[i + 1].id : null;
}

// ---- changes (each returns the new list; the page keeps a copy to undo)

export function addTask(tasks: Task[], t: { id: string; title: string; due?: string | null; time?: string | null; star?: boolean; remind?: boolean }, now: number): Task[] {
  const task: Task = { id: t.id, title: t.title.trim(), notes: "", due: t.due ?? null, time: t.due ? t.time ?? null : null, star: !!t.star, done: false, remind: !!t.remind && !!t.time && !!t.due, created: now };
  return [task, ...tasks];
}

export function setDone(tasks: Task[], id: string, done: boolean, now: number): Task[] {
  return tasks.map((t) => (t.id === id ? { ...t, done, completed: done ? now : undefined } : t));
}

export function clearDone(tasks: Task[]): Task[] {
  return tasks.filter((t) => !t.done);
}

// ---- reminders (alerts) and Quick Search

export function taskJob(t: Task, now: number) {
  if (t.done || !t.remind || !t.due || !t.time) return null;
  const at = fromParts(t.due, t.time)!.getTime();
  return at > now - 60_000 ? { id: jobId(t.id), at, title: t.title, body: t.notes.slice(0, 200), actions: [{ id: "done", label: "Done" }], snooze: [10, 60] } : null;
}

export function searchItems(tasks: Task[], now: Date = new Date()) {
  return tasks
    .filter((t) => !t.done)
    .slice(0, 500)
    .map((t) => ({ id: jobId(t.id), title: t.title, subtitle: dueLabel(t, now) || "To-do", keywords: [t.notes.slice(0, 120)].filter(Boolean) }));
}

/** The ids of tasks that differ between two lists (added, removed or changed): what an undo has to tell the scheduler about. */
export function changedIds(a: Task[], b: Task[]): string[] {
  const ja = new Map(a.map((t) => [t.id, JSON.stringify(t)]));
  const jb = new Map(b.map((t) => [t.id, JSON.stringify(t)]));
  const ids = new Set([...ja.keys(), ...jb.keys()]);
  return [...ids].filter((id) => ja.get(id) !== jb.get(id));
}
