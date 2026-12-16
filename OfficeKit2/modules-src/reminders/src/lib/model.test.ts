import { describe, expect, it } from "vitest";
import {
  addReminder, applyAction, doneList, emptyData, extendTimer, markDone, newStopwatch, newTimer, normalize, parseTimerText, pauseTimer, reconcile, reminderJob,
  repeating, reopen, resetTimer, resumeTimer, searchItems, timerJob, timerLeft, timerShown, upcoming,
} from "./model";
import { describeLong, fmtClock, nextDue } from "../../../_shared/when";

const at = (y: number, mo: number, d: number, h: number, mi: number) => new Date(y, mo - 1, d, h, mi).getTime();

describe("repeat maths (matches OfficeKit's scheduler)", () => {
  it("daily, weekdays, weekly", () => {
    expect(nextDue(at(2026, 11, 10, 9, 0), "daily", at(2026, 11, 16, 10, 0))).toBe(at(2026, 11, 17, 9, 0));
    expect(nextDue(at(2026, 11, 20, 9, 0), "weekdays", at(2026, 11, 20, 9, 30))).toBe(at(2026, 11, 23, 9, 0));
    expect(nextDue(at(2026, 11, 16, 9, 0), "weekly", at(2026, 11, 16, 9, 0))).toBe(at(2026, 11, 23, 9, 0));
  });
  it("month ends and leap years", () => {
    const jan31 = at(2027, 1, 31, 9, 0);
    expect(nextDue(jan31, "monthly", jan31 + 1000)).toBe(at(2027, 2, 28, 9, 0));
    expect(nextDue(jan31, "monthly", at(2027, 3, 1, 0, 0))).toBe(at(2027, 3, 31, 9, 0));
    const leap = at(2028, 2, 29, 12, 0);
    expect(nextDue(leap, "yearly", leap + 1000)).toBe(at(2029, 2, 28, 12, 0));
    expect(nextDue(leap, "yearly", at(2031, 3, 1, 0, 0))).toBe(at(2032, 2, 29, 12, 0));
  });
  it("none never repeats", () => expect(nextDue(1, "none", 5)).toBeNull());
});

describe("preview text", () => {
  it("reads like a sentence", () => {
    expect(describeLong(new Date(2026, 10, 28, 10, 0))).toBe("Saturday 28 Nov, 10:00 AM");
    expect(describeLong(new Date(2026, 10, 27, 0, 5))).toBe("Friday 27 Nov, 12:05 AM");
    expect(describeLong(new Date(2026, 10, 27, 12, 0))).toBe("Friday 27 Nov, 12:00 PM");
    expect(describeLong(new Date(2026, 10, 27, 15, 45))).toBe("Friday 27 Nov, 3:45 PM");
  });
  it("clock", () => {
    expect(fmtClock(65_000)).toBe("1:05");
    expect(fmtClock(3_661_000)).toBe("1:01:01");
    expect(fmtClock(-5)).toBe("0:00");
  });
});

describe("reminders", () => {
  const now = at(2026, 11, 25, 10, 0);
  const d = () => {
    const x = emptyData();
    addReminder(x, { id: "a", text: "call Ahmad", due: at(2026, 11, 25, 15, 0) }, now);
    addReminder(x, { id: "b", text: "stand-up", due: at(2026, 11, 26, 9, 0), repeat: "weekdays" }, now);
    return x;
  };
  it("lists are split by kind and ordered", () => {
    const x = d();
    expect(upcoming(x.reminders).map((r) => r.id)).toEqual(["a"]);
    expect(repeating(x.reminders).map((r) => r.id)).toEqual(["b"]);
    expect(doneList(x.reminders)).toEqual([]);
  });
  it("done finishes a one-off and moves a repeating one on", () => {
    const x = d();
    expect(markDone(x.reminders[0], now).done).toBe(true);
    const next = markDone(x.reminders[1], at(2026, 11, 26, 9, 5));
    expect(next.done).toBe(false);
    expect(next.due).toBe(at(2026, 11, 27, 9, 0));
  });
  it("the job asked of the scheduler: Done plus snooze 10 and 60, repeat and anchor kept", () => {
    const j = reminderJob(d().reminders[1]);
    expect(j).toMatchObject({ id: "r:b", repeat: "weekdays", title: "stand-up", snooze: [10, 60], actions: [{ id: "done", label: "Done" }] });
    expect(j.anchor).toBe(at(2026, 11, 26, 9, 0));
  });
  it("reopen puts a finished reminder back in the future", () => {
    const r = reopen({ ...d().reminders[0], done: true, doneAt: now }, now);
    expect(r.done).toBe(false);
    expect(r.due).toBeGreaterThan(now);
  });
  it("the scheduler moving a repeating reminder on is picked up; one-offs are left", () => {
    const x = d();
    const jobs = [{ id: "r:b", at: at(2026, 11, 30, 9, 0) }, { id: "r:a", at: at(2026, 11, 25, 15, 0) }];
    expect(reconcile(x, jobs, now)).toBe(true);
    expect(x.reminders[1].due).toBe(at(2026, 11, 30, 9, 0));
    expect(x.reminders[0].due).toBe(at(2026, 11, 25, 15, 0));
    expect(reconcile(x, jobs, now)).toBe(false);
  });
  it("pressing Done on an alert", () => {
    const x = d();
    applyAction(x, "r:a", "done", [], now);
    expect(x.reminders[0].done).toBe(true);
    // repeating: the scheduler has already moved it
    applyAction(x, "r:b", "done", [{ id: "r:b", at: at(2026, 11, 27, 9, 0) }], now);
    expect(x.reminders[1].done).toBe(false);
    expect(x.reminders[1].due).toBe(at(2026, 11, 27, 9, 0));
    // a button for a reminder that no longer exists changes nothing
    expect(applyAction(x, "r:zzz", "done", [], now).touched).toBeNull();
  });
  it("tolerates a damaged file", () => {
    const n = normalize({ reminders: [{ id: "x", text: "ok", due: 5 } as never, { nonsense: true } as never, null as never], timers: "no" as never });
    expect(n.reminders).toHaveLength(1);
    expect(n.reminders[0]).toMatchObject({ repeat: "none", done: false, anchor: 5 });
    expect(n.timers).toEqual([]);
    expect(normalize(null)).toEqual(emptyData());
  });
  it("Quick Search items are the waiting reminders, soonest first", () => {
    const x = d();
    x.reminders.push({ ...x.reminders[0], id: "c", text: "done one", done: true });
    const items = searchItems(x.reminders, now);
    expect(items.map((i) => i.id)).toEqual(["r:a", "r:b"]);
    expect(items[0]).toMatchObject({ title: "call Ahmad", subtitle: "Today 15:00" });
  });
});

describe("timers", () => {
  const now = 1_000_000;
  it("count down, pause keeps the time left, resume restarts it", () => {
    const t = newTimer("t", " tea ", 10, now);
    expect(t.label).toBe("tea");
    expect(timerLeft(t, now + 60_000)).toBe(9 * 60_000);
    pauseTimer(t, now + 60_000);
    expect(t.state).toBe("paused");
    expect(timerLeft(t, now + 999_999)).toBe(9 * 60_000);
    resumeTimer(t, now + 120_000);
    expect(t.endAt).toBe(now + 120_000 + 9 * 60_000);
  });
  it("+1 and +5 minutes work running, paused and finished", () => {
    const t = newTimer("t", "", 1, now);
    extendTimer(t, 5, now);
    expect(t.endAt).toBe(now + 6 * 60_000);
    pauseTimer(t, now);
    extendTimer(t, 1, now);
    expect(t.remainingMs).toBe(7 * 60_000);
    t.state = "finished";
    extendTimer(t, 5, now + 9);
    expect(t).toMatchObject({ state: "running", endAt: now + 9 + 5 * 60_000 });
  });
  it("reset goes back to the full time, paused", () => {
    const t = newTimer("t", "", 10, now);
    resetTimer(t);
    expect(t).toMatchObject({ state: "paused", remainingMs: 600_000 });
  });
  it("a finished timer says Done! and its alert says what the brief says", () => {
    const t = newTimer("t", "tea", 1, now);
    t.state = "finished";
    expect(timerShown(t, now)).toBe("Done!");
    expect(timerJob(newTimer("t", "tea", 1, now)).title).toBe("Timer done: tea");
    expect(timerJob(newTimer("t", "", 1, now)).title).toBe("Timer done: Timer");
  });
  it("the alert's +5 min works even before the file knew the timer had run out", () => {
    const x = emptyData();
    x.timers.push(newTimer("t", "tea", 1, now));
    applyAction(x, "t:t", "plus5", [], now + 61_000);
    expect(x.timers[0]).toMatchObject({ state: "running", endAt: now + 61_000 + 5 * 60_000 });
  });
  it("stopwatches count up and stop", () => {
    const s = newStopwatch("s", "", now);
    expect(timerLeft(s, now + 5000)).toBe(5000);
    pauseTimer(s, now + 5000);
    expect(timerLeft(s, now + 99_000)).toBe(5000);
    resumeTimer(s, now + 100_000);
    expect(timerLeft(s, now + 102_000)).toBe(7000);
  });
  it("typed timer text", () => {
    expect(parseTimerText("10")).toEqual({ minutes: 10, label: "" });
    expect(parseTimerText("10 tea")).toEqual({ minutes: 10, label: "tea" });
    expect(parseTimerText("1.5h call")).toEqual({ minutes: 90, label: "call" });
    expect(parseTimerText("90s soup")).toEqual({ minutes: 1.5, label: "soup" });
    expect(parseTimerText("25 min focus time")).toEqual({ minutes: 25, label: "focus time" });
    expect(parseTimerText("tea")).toBeNull();
    expect(parseTimerText("0")).toBeNull();
    expect(parseTimerText("5000")).toBeNull();
  });
});
