import { describe, expect, it } from "vitest";
import { appendDaily, dailyHeader, dailyName, isNoteFile, makeNote, newFileName, searchItem, slug, sortNotes, stamp } from "./notes";
import { fmtWhen, fuzzy, highlight, noteTitle } from "./util";

// Cases below mirror the Rust tests and behaviour of OfficeKit 1.0 (storage.rs `slug`, `note_write`, `note_append_today`).

describe("slug (file name words)", () => {
  it("uses the first non-empty line, drops the # marks and punctuation", () => {
    expect(slug("# Hello, World!\nsecond line")).toBe("Hello World");
    expect(slug("\n\n  Buy toner\nmore")).toBe("Buy toner");
    expect(slug("## Meeting: Q3 (draft)")).toBe("Meeting Q3 draft");
  });
  it("keeps at most 6 words and 40 characters", () => {
    expect(slug("one two three four five six seven eight")).toBe("one two three four five six");
    expect(slug("a".repeat(60))).toBe("a".repeat(40));
    expect(Array.from(slug("word ".repeat(5) + "x".repeat(60))).length).toBeLessThanOrEqual(40);
  });
  it("falls back to 'note' when nothing usable is left", () => {
    expect(slug("")).toBe("note");
    expect(slug("   \n  ")).toBe("note");
    expect(slug("!!! ???")).toBe("note");
    expect(slug("###")).toBe("note");
  });
  it("keeps letters and digits from any language and hyphens", () => {
    expect(slug("Café déjà-vu 2026")).toBe("Café déjà-vu 2026");
    expect(slug("買い物リスト")).toBe("買い物リスト");
  });
  it("never produces characters Windows rejects in a file name", () => {
    expect(slug('a/b\\c:d*e?f"g<h>i|j')).toBe("a b c d e f g h i j".split(" ").slice(0, 6).join(" "));
  });
});

describe("file names for new notes", () => {
  const d = new Date(2026, 10, 25, 9, 5, 7); // 25 Nov 2026 09:05:07
  it("is `YYYY-MM-DD_HHMMSS <slug>.md`", () => {
    expect(stamp(d)).toBe("2026-11-25_090507");
    expect(newFileName(d, "Buy toner\nblack", () => false)).toBe("2026-11-25_090507 Buy toner.md");
  });
  it("adds (2), (3)… when the name is taken", () => {
    const taken = new Set(["2026-11-25_090507 Buy toner.md", "2026-11-25_090507 Buy toner (2).md"]);
    expect(newFileName(d, "Buy toner", (n) => taken.has(n))).toBe("2026-11-25_090507 Buy toner (3).md");
    expect(newFileName(d, "Buy toner", (n) => n === "2026-11-25_090507 Buy toner.md")).toBe("2026-11-25_090507 Buy toner (2).md");
  });
  it("pads single digits", () => {
    expect(stamp(new Date(2026, 0, 2, 3, 4, 5))).toBe("2026-01-02_030405");
  });
});

describe("daily log", () => {
  const d = new Date(2026, 10, 25, 9, 5, 0);
  it("has the 1.0 file name and header", () => {
    expect(dailyName(d)).toBe("2026-11-25 daily log.md");
    expect(dailyHeader(d)).toBe("# Daily log 2026-11-25\n\n");
  });
  it("starts a new log with the header and one line", () => {
    expect(appendDaily(null, d, "called the supplier")).toBe("# Daily log 2026-11-25\n\n- 09:05 called the supplier\n");
  });
  it("adds to an existing log, fixing a missing final newline", () => {
    const once = appendDaily(null, d, "one");
    const later = new Date(2026, 10, 25, 14, 30, 0);
    expect(appendDaily(once, later, "two")).toBe("# Daily log 2026-11-25\n\n- 09:05 one\n- 14:30 two\n");
    expect(appendDaily("# Daily log 2026-11-25\n\n- 09:05 one", later, "two")).toBe("# Daily log 2026-11-25\n\n- 09:05 one\n- 14:30 two\n");
  });
  it("trims the text and indents extra lines", () => {
    expect(appendDaily("", d, "  first\nsecond\nthird  ")).toBe("\n- 09:05 first\n  second\n  third\n");
  });
});

describe("title extraction", () => {
  it("is the first non-empty line without #", () => {
    expect(noteTitle("# Plan\nbody")).toBe("Plan");
    expect(noteTitle("\n\n   \n## Second heading")).toBe("Second heading");
    expect(noteTitle("plain first line\nx")).toBe("plain first line");
  });
  it("is 'Untitled note' for empty or marks-only content", () => {
    expect(noteTitle("")).toBe("Untitled note");
    expect(noteTitle("  \n ")).toBe("Untitled note");
    expect(noteTitle("###")).toBe("Untitled note");
  });
  it("makeNote works out title and preview once", () => {
    const n = makeNote("a.md", 5, "# Big Plan\nLine   two\n\nthree", false);
    expect(n.title).toBe("Big Plan");
    expect(n.preview).toBe("# Big Plan Line two three");
  });
});

describe("ordering", () => {
  const notes = [
    { file: "old.md", mtime: 1 },
    { file: "new.md", mtime: 9 },
    { file: "mid.md", mtime: 5 },
    { file: "pin-old.md", mtime: 2 },
    { file: "pin-new.md", mtime: 8 },
  ];
  it("pinned first, then newest first", () => {
    expect(sortNotes(notes, ["pin-old.md", "pin-new.md"]).map((n) => n.file)).toEqual(["pin-new.md", "pin-old.md", "new.md", "mid.md", "old.md"]);
  });
  it("without pins it is simply newest first, and the input is left alone", () => {
    const copy = [...notes];
    expect(sortNotes(notes, []).map((n) => n.file)).toEqual(["new.md", "pin-new.md", "mid.md", "pin-old.md", "old.md"]);
    expect(notes).toEqual(copy);
  });
  it("a pin for a file that no longer exists is harmless", () => {
    expect(sortNotes(notes, ["gone.md"]).map((n) => n.file)[0]).toBe("new.md");
  });
});

describe("Quick Search items", () => {
  it("title = first line, subtitle = date, keywords = the first ~200 characters", () => {
    const content = "# Toner\n" + "x ".repeat(300);
    const n = makeNote("t.md", new Date(2026, 10, 25, 12).getTime(), content, false);
    const it = searchItem(n);
    expect(it.id).toBe("t.md");
    expect(it.title).toBe("Toner");
    expect(it.subtitle).toBe("2026-11-25");
    expect(it.keywords[0].length).toBeLessThanOrEqual(200);
    expect(it.keywords[0].startsWith("# Toner x x")).toBe(true);
  });
});

describe("search helpers (from 1.0)", () => {
  it("fuzzy finds words anywhere and rejects misses", () => {
    expect(fuzzy("toner", "please buy toner today")).toBeGreaterThan(0);
    expect(fuzzy("zzz", "please buy toner today")).toBe(-1);
    expect(fuzzy("", "anything")).toBe(0);
    expect(fuzzy("buy toner", "toner then buy")).toBeGreaterThan(0);
  });
  it("fuzzy prefers early, word-start matches", () => {
    expect(fuzzy("toner", "toner is low")).toBeGreaterThan(fuzzy("toner", "we are out of black toner"));
  });
  it("fuzzy forgives a typo in short text only", () => {
    expect(fuzzy("tonr", "toner")).toBeGreaterThan(0);
    expect(fuzzy("tonr", "x".repeat(200))).toBe(-1);
  });
  it("highlight marks matches and escapes html", () => {
    expect(highlight("Buy <b>Toner</b>", "toner")).toBe("Buy &lt;b&gt;<mark>Toner</mark>&lt;/b&gt;");
    expect(highlight("a.b", "a.b")).toContain("<mark>");
    expect(highlight("plain", "")).toBe("plain");
  });
  it("fmtWhen says Today / Yesterday / Tomorrow", () => {
    const now = new Date(2026, 10, 25, 12, 0).getTime();
    expect(fmtWhen(new Date(2026, 10, 25, 9, 5).getTime(), now)).toBe("Today 09:05");
    expect(fmtWhen(new Date(2026, 10, 24, 9, 5).getTime(), now)).toBe("Yesterday 09:05");
    expect(fmtWhen(new Date(2026, 10, 26, 9, 5).getTime(), now)).toBe("Tomorrow 09:05");
    expect(fmtWhen(new Date(2026, 5, 1, 9, 5).getTime(), now)).toMatch(/Jun/);
  });
});

describe("which files count as notes", () => {
  it("only plain .md names", () => {
    expect(isNoteFile("a.md")).toBe(true);
    expect(isNoteFile("A.MD")).toBe(true);
    expect(isNoteFile("a.txt")).toBe(false);
    expect(isNoteFile(".trash")).toBe(false);
    expect(isNoteFile("dir/a.md")).toBe(false);
  });
});
