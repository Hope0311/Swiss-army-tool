// To-do on disk (`todo.json` in the module's own files), in OfficeKit's scheduler (optional reminders) and in Quick Search.
// The main page, the pop-up and the hidden typed-command page all use these same functions.

import { mutateJson, newId, readJson } from "../../../_shared/data";
import {
  FILE,
  addTask,
  badgeCount,
  clearDone as clearDoneIn,
  emptyData,
  jobId,
  mergePicks,
  normalize,
  parseQuickAdd,
  searchItems,
  setDone,
  taskJob,
  type Data,
  type Picks,
  type Task,
} from "./model";

const fresh = () => emptyData();

export const announce = () => ok.broadcast("todo.changed", {}).catch(() => {});

/** Tell Quick Search and the sidebar badge, and put the optional reminders in the scheduler. Also run when the page opens (midnight moves "today"). */
export async function refreshOutside(d: Data, changed: string[] = []) {
  const now = Date.now();
  for (const id of changed) {
    const t = d.tasks.find((x) => x.id === id);
    const job = t ? taskJob(t, now) : null;
    if (job) await ok.schedule.set(job).catch(() => {});
    else await ok.schedule.cancel(jobId(id)).catch(() => {});
  }
  await ok.search.publish(searchItems(d.tasks)).catch(() => {});
  await ok.ui.badge(badgeCount(d.tasks, new Date())).catch(() => {});
}

async function after(d: Data, changed: string[]) {
  await announce();
  await refreshOutside(d, changed);
}

export async function load(): Promise<Data> {
  return normalize(await readJson(FILE, fresh()));
}

/** Read everything; make sure every task that wants an alert has one. */
export async function sync(): Promise<Data> {
  const d = await load();
  const have = new Set(((await ok.schedule.list().catch(() => [])) as { id: string }[]).map((j) => j.id));
  const need = d.tasks.filter((t) => taskJob(t, Date.now()) && !have.has(jobId(t.id))).map((t) => t.id);
  await refreshOutside(d, need);
  return d;
}

export async function change(id: string[], fn: (tasks: Task[]) => Task[]): Promise<Data> {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.tasks = fn(n.tasks);
    return n;
  });
  await after(d, id);
  return d;
}

export async function add(text: string, remind = false, picks: Picks = {}): Promise<Task | null> {
  const now = new Date();
  const u = mergePicks(parseQuickAdd(text, now), picks, now);
  if (!u.title) return null;
  const id = newId();
  const d = await change([id], (tasks) => addTask(tasks, { id, title: u.title, due: u.due, time: u.time, star: u.star, remind: remind && !!u.time }, Date.now()));
  return d.tasks.find((t) => t.id === id) ?? null;
}

export const toggleDone = (id: string, done: boolean) => change([id], (tasks) => setDone(tasks, id, done, Date.now()));
export const clearAllDone = () => change([], clearDoneIn);

/** The person pressed Done on an alert (works from the main page or from a hidden page). */
export async function handleAction(job: string, action: string) {
  if (action !== "done" || !job.startsWith("task:")) return;
  const id = job.slice(5);
  await change([id], (tasks) => setDone(tasks, id, true, Date.now()));
}
