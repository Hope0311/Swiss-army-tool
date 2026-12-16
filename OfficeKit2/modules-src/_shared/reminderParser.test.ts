import { describe, expect, it } from "vitest";
import { parseReminder } from "./reminderParser";

// Monday 16 Nov 2026, 10:00 local
const now = new Date(2026, 10, 16, 10, 0);
const at = (y: number, mo: number, d: number, h: number, mi: number) => new Date(y, mo - 1, d, h, mi).getTime();

describe("parseReminder", () => {
  it("relative minutes", () => {
    const r = parseReminder("in 20m check booking", now);
    expect(r.due?.getTime()).toBe(at(2026, 11, 16, 10, 20));
    expect(r.text).toBe("check booking");
  });
  it("relative hours and long units", () => {
    expect(parseReminder("in 2h stand up", now).due?.getTime()).toBe(at(2026, 11, 16, 12, 0));
    expect(parseReminder("in 90 minutes tea", now).due?.getTime()).toBe(at(2026, 11, 16, 11, 30));
  });
  it("bare 12h time later today", () => {
    const r = parseReminder("3pm call Ahmad", now);
    expect(r.due?.getTime()).toBe(at(2026, 11, 16, 15, 0));
    expect(r.text).toBe("call Ahmad");
  });
  it("24h time", () => {
    expect(parseReminder("15:30 send file", now).due?.getTime()).toBe(at(2026, 11, 16, 15, 30));
  });
  it("tomorrow with time", () => {
    const r = parseReminder("tomorrow 9am send report", now);
    expect(r.due?.getTime()).toBe(at(2026, 11, 17, 9, 0));
    expect(r.text).toBe("send report");
  });
  it("weekday", () => {
    expect(parseReminder("fri 10am team lunch", now).due?.getTime()).toBe(at(2026, 11, 20, 10, 0));
  });
  it("same weekday with passed time goes to next week", () => {
    expect(parseReminder("mon 9am review", now).due?.getTime()).toBe(at(2026, 11, 23, 9, 0));
  });
  it("same weekday with future time stays today", () => {
    expect(parseReminder("mon 5pm review", now).due?.getTime()).toBe(at(2026, 11, 16, 17, 0));
  });
  it("day/month order", () => {
    expect(parseReminder("25/11 2pm invoice", now).due?.getTime()).toBe(at(2026, 11, 25, 14, 0));
  });
  it("past numeric date rolls to next year", () => {
    expect(parseReminder("5/1 9am renew", now).due?.getTime()).toBe(at(2027, 1, 5, 9, 0));
  });
  it("past time today rolls to tomorrow", () => {
    expect(parseReminder("9am gym", now).due?.getTime()).toBe(at(2026, 11, 17, 9, 0));
  });
  it("12am and 12pm", () => {
    expect(parseReminder("12am backup", now).due?.getTime()).toBe(at(2026, 11, 17, 0, 0));
    expect(parseReminder("12pm lunch", now).due?.getTime()).toBe(at(2026, 11, 16, 12, 0));
    expect(parseReminder("12:30am x", now).due?.getTime()).toBe(at(2026, 11, 17, 0, 30));
  });
  it("minutes with am/pm and 'at'", () => {
    const r = parseReminder("call Sam at 4:45pm", now);
    expect(r.due?.getTime()).toBe(at(2026, 11, 16, 16, 45));
    expect(r.text).toBe("call Sam");
  });
  it("no time found", () => {
    const r = parseReminder("call mum", now);
    expect(r.due).toBeNull();
    expect(r.text).toBe("call mum");
  });
  it("day without time keeps the day", () => {
    const r = parseReminder("tomorrow call Sam", now);
    expect(r.due).toBeNull();
    expect(r.day?.getTime()).toBe(at(2026, 11, 17, 0, 0));
  });
  it("rejects impossible times", () => {
    expect(parseReminder("13pm nope", now).due).toBeNull();
  });
});
