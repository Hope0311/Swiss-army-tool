import { describe, expect, it } from "vitest";
import { fuzzy, accelFromEvent, fmtClock } from "./util";

describe("fuzzy", () => {
  it("matches substrings and every token", () => {
    expect(fuzzy("ahmad acme", "Ahmad Khan Acme Sales")).toBeGreaterThan(0);
    expect(fuzzy("ahmad zzz", "Ahmad Khan Acme Sales")).toBe(-1);
  });
  it("prefers word starts and earlier matches", () => {
    expect(fuzzy("kha", "Ahmad Khan")).toBeGreaterThan(fuzzy("han", "Ahmad Khan"));
  });
  it("tolerates small typos but not scattered letters", () => {
    expect(fuzzy("ahmda", "Ahmad Khan")).toBeGreaterThan(0); // letters in order, close together
    expect(fuzzy("ahmd", "Ahmad Khan")).toBeGreaterThan(0);
    expect(fuzzy("acme", "Back up my data now backup save copy")).toBe(-1);
  });
  it("empty query matches everything", () => expect(fuzzy("", "x")).toBe(0));
});

describe("helpers", () => {
  it("accelerators", () => {
    const ev = (o: Partial<KeyboardEvent>) => ({ ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, code: "", ...o }) as KeyboardEvent;
    expect(accelFromEvent(ev({ ctrlKey: true, altKey: true, code: "KeyK" }))).toBe("Ctrl+Alt+K");
    expect(accelFromEvent(ev({ ctrlKey: true, altKey: true, code: "Space" }))).toBe("Ctrl+Alt+Space");
    expect(accelFromEvent(ev({ ctrlKey: true, code: "Digit5" }))).toBe("Ctrl+5");
    expect(accelFromEvent(ev({ ctrlKey: true, code: "ControlLeft" }))).toBeNull();
  });
  it("clock", () => {
    expect(fmtClock(65_000)).toBe("1:05");
    expect(fmtClock(3_661_000)).toBe("1:01:01");
    expect(fmtClock(-1)).toBe("0:00");
  });
});
