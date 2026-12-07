import { describe, expect, it } from "vitest";
import {
  addTask, applyFilter, badgeCount, mergePicks, monthCells, noFilter, quickDates, tasksByDay, changedIds, clearDone, counts, describeUnderstood, dueLabel, emptyData, isOverdue, moveBefore, moveByKey, normalize, parseQuickAdd, searchItems, setDone, taskJob, viewTasks,
  type Task,
} from "./model";

// Wednesday 25 Nov 2026, 10:00
const now = new Date(2026, 10, 25, 10, 0);
const mk = (id: string, p: Partial<Task> = {}): Task => ({ id, title: id, notes: "", due: null, time: null, star: false, done: false, remind: false, created: 1, ...p });

describe("quick add understands dates the way Reminders does", () => {
  it("a day word becomes a due date", () => {
    expect(parseQuickAdd("send report fri", now)).toEqual({ title: "send report", due: "2026-11-27", time: null, star: false });
    expect(parseQuickAdd("call Sam tomorrow", now)).toMatchObject({ title: "call Sam", due: "2026-11-26", time: null });
    expect(parseQuickAdd("pay rent 1/12", now)).toMatchObject({ title: "pay rent", due: "2026-12-01" });
  });
  it("a time makes a due time", () => {
    expect(parseQuickAdd("call Sam tomorrow 3pm", now)).toEqual({ title: "call Sam", due: "2026-11-26", time: "15:00", star: false });
    expect(parseQuickAdd("stand-up in 2h", now)).toMatchObject({ due: "2026-11-25", time: "12:00" });
  });
  it("no date: the whole text is the title", () => {
    expect(parseQuickAdd("buy paper clips", now)).toEqual({ title: "buy paper clips", due: null, time: null, star: false });
    expect(parseQuickAdd("   ", now).title).toBe("");
  });
  it("! marks it important", () => {
    expect(parseQuickAdd("!! call the bank", now)).toMatchObject({ title: "call the bank", star: true });
    expect(parseQuickAdd("call the bank fri!", now)).toMatchObject({ title: "call the bank", star: true, due: "2026-11-27" });
  });
  it("says what was understood", () => {
    expect(describeUnderstood(parseQuickAdd("send report fri", now), now)).toBe("Due Friday 27 Nov");
    expect(describeUnderstood(parseQuickAdd("call tomorrow 3pm", now), now)).toBe("Due tomorrow, 3:00 PM");
    expect(describeUnderstood(parseQuickAdd("!call", now), now)).toBe("No due date · important");
  });
});

describe("views", () => {
  const tasks = [
    mk("late", { due: "2026-11-20" }),
    mk("todayA", { due: "2026-11-25", time: "09:00" }),
    mk("todayB", { due: "2026-11-25", time: "15:00" }),
    mk("starred", { star: true }),
    mk("fri", { due: "2026-11-27" }),
    mk("next", { due: "2026-12-02", time: "09:00" }),
    mk("nodate"),
    mk("done1", { done: true, completed: 5, due: "2026-11-25" }),
    mk("done2", { done: true, completed: 9 }),
  ];
  it("Today = overdue + due today + starred, in the order arranged", () => {
    expect(viewTasks(tasks, "today", now).map((t) => t.id)).toEqual(["late", "todayA", "todayB", "starred"]);
  });
  it("Upcoming is by date, then time", () => {
    expect(viewTasks([...tasks].reverse(), "upcoming", now).map((t) => t.id)).toEqual(["fri", "next"]);
  });
  it("All is every open task; Done is newest first", () => {
    expect(viewTasks(tasks, "all", now)).toHaveLength(7);
    expect(viewTasks(tasks, "done", now).map((t) => t.id)).toEqual(["done2", "done1"]);
    expect(counts(tasks, now)).toEqual({ today: 4, upcoming: 2, all: 7, done: 2 });
  });
  it("overdue means before today, or earlier today than the due time", () => {
    expect(isOverdue(tasks[0], now)).toBe(true);
    expect(isOverdue(tasks[1], now)).toBe(true);
    expect(isOverdue(tasks[2], now)).toBe(false);
    expect(isOverdue(mk("x", { due: "2026-11-25" }), now)).toBe(false);
    expect(isOverdue(mk("y", { due: "2026-11-01", done: true }), now)).toBe(false);
  });
  it("the sidebar badge counts open tasks that are overdue or due today", () => {
    expect(badgeCount(tasks, now)).toBe(3);
    expect(badgeCount([], now)).toBe(0);
  });
  it("due labels", () => {
    expect(dueLabel(tasks[2], now)).toBe("Today 3:00 PM");
    expect(dueLabel(tasks[4], now)).toBe("Friday 27 Nov");
    expect(dueLabel(mk("t", { due: "2026-11-26" }), now)).toBe("Tomorrow");
    expect(dueLabel(mk("t"), now)).toBe("");
  });
});

describe("ordering", () => {
  const list = ["a", "b", "c", "d"].map((i) => mk(i));
  const ids = (l: Task[]) => l.map((t) => t.id).join("");
  it("drag a task before another, or to the end", () => {
    expect(ids(moveBefore(list, "d", "b"))).toBe("adbc");
    expect(ids(moveBefore(list, "a", null))).toBe("bcda");
    expect(ids(moveBefore(list, "a", "a"))).toBe("abcd");
    expect(ids(moveBefore(list, "zzz", "a"))).toBe("abcd");
  });
  it("keyboard moves swap with the neighbour that is on screen, hidden tasks stay put", () => {
    const shown = ["a", "c", "d"]; // b is hidden in this view
    expect(ids(moveByKey(list, shown, "c", -1))).toBe("cabd");
    expect(ids(moveByKey(list, shown, "c", 1))).toBe("abdc");
    expect(ids(moveByKey(list, shown, "a", -1))).toBe("abcd");
    expect(ids(moveByKey(list, shown, "d", 1))).toBe("abcd");
  });
});

describe("changes and undo", () => {
  it("adding puts a task first; a time needs a date; a reminder needs a time", () => {
    const l = addTask([mk("old")], { id: "n", title: " new ", due: "2026-11-26", time: "09:00", remind: true }, 5);
    expect(l[0]).toMatchObject({ id: "n", title: "new", due: "2026-11-26", time: "09:00", remind: true, done: false, created: 5 });
    expect(addTask([], { id: "x", title: "x", time: "09:00", remind: true }, 1)[0]).toMatchObject({ due: null, time: null, remind: false });
  });
  it("done and undo-done keep everything else", () => {
    const l = [mk("a", { due: "2026-11-30", star: true })];
    const d = setDone(l, "a", true, 99);
    expect(d[0]).toMatchObject({ done: true, completed: 99, star: true });
    expect(setDone(d, "a", false, 100)[0]).toMatchObject({ done: false, completed: undefined, due: "2026-11-30" });
    expect(clearDone([mk("a"), mk("b", { done: true })]).map((t) => t.id)).toEqual(["a"]);
  });
  it("tolerates a damaged file", () => {
    const n = normalize({ tasks: [{ id: "a", title: "ok", due: "tomorrow", time: "9am", remind: true } as never, null as never, { id: 5 } as never] });
    expect(n.tasks).toHaveLength(1);
    expect(n.tasks[0]).toMatchObject({ due: null, time: null, remind: false, notes: "", star: false });
    expect(normalize(undefined)).toEqual(emptyData());
  });
});

describe("alerts and Quick Search", () => {
  it("only an open task with a due time and 'remind me' gets an alert, with Done and snooze", () => {
    const t = mk("a", { due: "2026-11-26", time: "09:00", remind: true });
    expect(taskJob(t, now.getTime())).toMatchObject({ id: "task:a", title: "a", actions: [{ id: "done", label: "Done" }], snooze: [10, 60], at: new Date(2026, 10, 26, 9, 0).getTime() });
    expect(taskJob({ ...t, remind: false }, now.getTime())).toBeNull();
    expect(taskJob({ ...t, done: true }, now.getTime())).toBeNull();
    expect(taskJob({ ...t, time: null }, now.getTime())).toBeNull();
    expect(taskJob({ ...t, due: "2026-11-01" }, now.getTime())).toBeNull();
  });
  it("Quick Search lists the open tasks", () => {
    const items = searchItems([mk("a", { due: "2026-11-26" }), mk("b", { done: true }), mk("c")], now);
    expect(items.map((i) => i.id)).toEqual(["task:a", "task:c"]);
    expect(items[0].subtitle).toBe("Tomorrow");
    expect(items[1].subtitle).toBe("To-do");
  });
});

describe("undo", () => {
  it("only the tasks that differ are touched", () => {
    const a = [mk("a"), mk("b"), mk("c")];
    const b = [mk("a"), mk("b", { done: true }), mk("d")];
    expect(changedIds(a, b).sort()).toEqual(["b", "c", "d"]);
    expect(changedIds(a, a)).toEqual([]);
  });
});

describe("quick pickers", () => {
  const u = parseQuickAdd("call Sam", now);
  it("a picked date and time win over what was typed", () => {
    expect(mergePicks(parseQuickAdd("call Sam tomorrow", now), { due: "2026-12-01", time: "15:00" }, now)).toMatchObject({ due: "2026-12-01", time: "15:00" });
  });
  it("a time with no date means today", () => {
    expect(mergePicks(u, { time: "18:00" }, now)).toMatchObject({ due: "2026-11-25", time: "18:00" });
  });
  it("important adds to a typed !", () => {
    expect(mergePicks(parseQuickAdd("!call Sam", now), {}, now).star).toBe(true);
    expect(mergePicks(u, { star: true }, now).star).toBe(true);
  });
  it("date chips: today, tomorrow, the weekend and next Monday", () => {
    expect(quickDates(now).map((d) => d.ymd)).toEqual(["2026-11-25", "2026-11-26", "2026-11-28", "2026-11-30"]);
  });
});

describe("filter and calendar", () => {
  const l = [mk("a", { title: "Pay rent", star: true, due: "2026-11-20" }), mk("b", { title: "Buy milk", notes: "oat" }), mk("c", { title: "Call Sam", due: "2026-11-30", time: "09:00" })];
  it("filters by text, notes, importance and overdue", () => {
    expect(applyFilter(l, { ...noFilter(), q: "MILK" }, now).map((t) => t.id)).toEqual(["b"]);
    expect(applyFilter(l, { ...noFilter(), q: "oat" }, now).map((t) => t.id)).toEqual(["b"]);
    expect(applyFilter(l, { ...noFilter(), star: true }, now).map((t) => t.id)).toEqual(["a"]);
    expect(applyFilter(l, { ...noFilter(), overdue: true }, now).map((t) => t.id)).toEqual(["a"]);
  });
  it("a month is whole weeks starting Sunday", () => {
    const c = monthCells(2026, 10);
    expect(c[0]).toBe("2026-11-01");
    expect(c.length).toBe(35);
    expect(monthCells(2026, 7)[0]).toBe("2026-07-26");
  });
  it("groups tasks by day, timed ones in order", () => {
    const m = tasksByDay([mk("x", { due: "2026-11-30", time: "15:00" }), mk("y", { due: "2026-11-30" }), mk("z", { due: "2026-11-30", time: "09:00" })]);
    expect(m.get("2026-11-30")!.map((t) => t.id)).toEqual(["z", "x", "y"]);
  });
});
