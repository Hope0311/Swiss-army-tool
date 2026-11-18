import { describe, expect, it } from "vitest";
import { categoryOf, defaultRenameOptions, renamePreview, splitName, tidyPreview } from "./fileOps";

const opts = (o: Partial<ReturnType<typeof defaultRenameOptions>>) => ({ ...defaultRenameOptions(), ...o });
const tos = (r: { to: string }[]) => r.map((x) => x.to);

describe("splitName", () => {
  it("handles extensions and dotfiles", () => {
    expect(splitName("a.b.pdf")).toEqual({ stem: "a.b", ext: ".pdf" });
    expect(splitName(".gitignore")).toEqual({ stem: ".gitignore", ext: "" });
    expect(splitName("README")).toEqual({ stem: "README", ext: "" });
  });
});

describe("renamePreview", () => {
  it("find and replace keeps extension", () => {
    expect(tos(renamePreview(["IMG_1.jpg", "IMG_2.jpg"], opts({ find: "IMG_", replace: "Trip " })))).toEqual(["Trip 1.jpg", "Trip 2.jpg"]);
  });
  it("regex replace", () => {
    expect(tos(renamePreview(["a123.txt"], opts({ find: "\\d+", replace: "#", useRegex: true })))).toEqual(["a#.txt"]);
  });
  it("invalid regex reports a problem", () => {
    expect(renamePreview(["a.txt"], opts({ find: "(", useRegex: true }))[0].problem).toMatch(/not valid/);
  });
  it("prefix, suffix and case", () => {
    expect(tos(renamePreview(["my FILE.txt"], opts({ prefix: "x_", suffix: "_y", caseMode: "lower" })))).toEqual(["x_my file_y.txt"]);
    expect(tos(renamePreview(["my file.txt"], opts({ caseMode: "title" })))).toEqual(["My File.txt"]);
    expect(tos(renamePreview(["my file.txt"], opts({ caseMode: "upper" })))).toEqual(["MY FILE.txt"]);
  });
  it("numbering with padding", () => {
    const r = renamePreview(["a.txt", "b.txt"], opts({ numbering: { enabled: true, start: 9, digits: 3, position: "suffix" } }));
    expect(tos(r)).toEqual(["a 009.txt", "b 010.txt"]);
  });
  it("adds a date", () => {
    expect(tos(renamePreview(["a.txt"], opts({ addDate: { enabled: true, date: "2026-11-16", position: "prefix" } })))).toEqual(["2026-11-16 a.txt"]);
  });
  it("detects duplicates among new names", () => {
    const r = renamePreview(["a.txt", "b.txt"], opts({ find: "[ab]", replace: "z", useRegex: true }));
    expect(r.every((x) => x.problem.includes("same name"))).toBe(true);
  });
  it("detects clash with an untouched file", () => {
    const r = renamePreview(["a.txt"], opts({ find: "a", replace: "b" }), ["a.txt", "b.txt"]);
    expect(r[0].problem).toMatch(/already exists/);
  });
  it("strips invalid characters and flags empty names", () => {
    expect(tos(renamePreview(["a.txt"], opts({ suffix: "?*" })))).toEqual(["a.txt"]);
    expect(renamePreview(["a.txt"], opts({ find: "a", replace: "" }))[0].problem).toMatch(/empty/);
  });
  it("no change is not flagged", () => {
    const r = renamePreview(["a.txt"], opts({}));
    expect(r[0].changed).toBe(false);
    expect(r[0].problem).toBe("");
  });
});

describe("tidyPreview", () => {
  it("sorts by type", () => {
    expect(categoryOf("x.PDF")).toBe("PDFs");
    expect(categoryOf("x.xlsx")).toBe("Spreadsheets");
    expect(categoryOf("x.heic")).toBe("Images");
    expect(categoryOf("x.zip")).toBe("Archives");
    expect(categoryOf("x.docx")).toBe("Documents");
    expect(categoryOf("x.exe")).toBe("Others");
    expect(categoryOf("noext")).toBe("Others");
  });
  it("sorts by month using modified time", () => {
    const m = tidyPreview([{ name: "a.txt", mtime: new Date(2026, 2, 5).getTime() }], "month");
    expect(m[0]).toEqual({ from: "a.txt", toDir: "2026-03", to: "a.txt" });
  });
  it("avoids collisions with existing files and within the batch", () => {
    const m = tidyPreview(
      [{ name: "a.pdf", mtime: 0 }, { name: "A.pdf", mtime: 0 }],
      "type",
      (d) => (d === "PDFs" ? ["a.pdf"] : []),
    );
    expect(m.map((x) => x.to)).toEqual(["a (2).pdf", "A (3).pdf"]);
  });
});
