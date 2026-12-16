import { describe, expect, it } from "vitest";
import { contactsToCsv, csvTemplate, importContacts, parseCsv, toCsv } from "./csv";

describe("csv", () => {
  it("parses quotes, commas and newlines in cells", () => {
    expect(parseCsv('a,b\r\n"x, y","line1\nline2"\r\n"he said ""hi""",z')).toEqual([
      ["a", "b"], ["x, y", "line1\nline2"], ['he said "hi"', "z"],
    ]);
  });
  it("detects semicolon delimiter and strips BOM", () => {
    expect(parseCsv("﻿a;b\n1;2")).toEqual([["a", "b"], ["1", "2"]]);
  });
  it("round-trips", () => {
    const rows = [["a", 'b"c'], ["d,e", "f\ng"]];
    expect(parseCsv(toCsv(rows))).toEqual(rows);
  });
  it("template imports cleanly", () => {
    const r = importContacts(csvTemplate(), []);
    expect(r.added).toHaveLength(1);
    expect(r.added[0].title).toBe("Manager");
  });
  it("maps aliases and skips empty rows", () => {
    const r = importContacts("Full Name,Mobile,E-mail,Position\nAnn,123,ann@x.com,CEO\n,,,\n", []);
    expect(r.added).toEqual([expect.objectContaining({ name: "Ann", phone: "123", email: "ann@x.com", title: "CEO" })]);
    expect(r.skipped).toBe(0);
  });
  it("flags duplicates against existing and within the file", () => {
    const existing = [{ name: "Ann", email: "ANN@x.com" }];
    const r = importContacts("name,email\nAnn B,ann@x.com\nBob,bob@x.com\nBob 2,bob@x.com\nNoMail,\nNoMail,", existing);
    expect(r.added.map((c) => c.name)).toEqual(["Bob", "NoMail"]);
    expect(r.duplicates.map((c) => c.name)).toEqual(["Ann B", "Bob 2", "NoMail"]);
  });
  it("errors when no usable columns", () => {
    expect(importContacts("foo,bar\n1,2", []).error).toBeTruthy();
    expect(importContacts("", []).error).toBeTruthy();
  });
  it("exports contacts with header", () => {
    const csv = contactsToCsv([{ id: "1", name: "A", company: "", department: "", title: "", relationship: "Boss", phone: "", email: "a@b.c", remark: "x\ny" }]);
    expect(parseCsv(csv)[1][4]).toBe("Boss");
    expect(parseCsv(csv)[1][7]).toBe("x\ny");
  });
});
