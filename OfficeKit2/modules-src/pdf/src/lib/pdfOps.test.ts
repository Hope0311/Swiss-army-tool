import { describe, expect, it } from "vitest";
import { chunkPages, groupLabel, layoutImage, parseRangeGroups, parseRanges, singlePages, extractPages, mergePdfs, pageCountOf, imagesToPdf } from "./pdfOps";
import { PDFDocument } from "pdf-lib";

describe("parseRanges", () => {
  it("parses mixed input", () => {
    const r = parseRanges("1-3, 5, 8-10", 10);
    expect(r).toEqual({ ok: true, pages: [0, 1, 2, 4, 7, 8, 9] });
  });
  it("accepts separators and en dash", () => {
    expect(parseRanges("2–3 5", 5)).toEqual({ ok: true, pages: [1, 2, 4] });
  });
  it("rejects out of range, backwards, zero and junk", () => {
    expect(parseRanges("11", 10).ok).toBe(false);
    expect(parseRanges("5-3", 10).ok).toBe(false);
    expect(parseRanges("0-2", 10).ok).toBe(false);
    expect(parseRanges("a", 10).ok).toBe(false);
    expect(parseRanges("", 10).ok).toBe(false);
  });
  it("groups per range", () => {
    expect(parseRangeGroups("1-2, 5", 9)).toEqual({ ok: true, groups: [[0, 1], [4]] });
  });
});

describe("chunking and labels", () => {
  it("every N pages", () => expect(chunkPages(7, 3)).toEqual([[0, 1, 2], [3, 4, 5], [6]]));
  it("one per page", () => expect(singlePages(3)).toEqual([[0], [1], [2]]));
  it("labels", () => {
    expect(groupLabel([2])).toBe("page_3");
    expect(groupLabel([0, 1, 2])).toBe("pages_1-3");
    expect(groupLabel([0, 4])).toBe("pages_1_5");
  });
});

describe("layoutImage", () => {
  it("fits inside A4 with margins and centres", () => {
    const l = layoutImage(2000, 1000, { pageSize: "A4", orientation: "portrait", marginMm: 10 });
    expect(l.pw).toBeCloseTo(595.28, 1);
    expect(l.x).toBeGreaterThanOrEqual(28);
    expect(l.w).toBeCloseTo(595.28 - 2 * 10 * (72 / 25.4), 1);
    expect(l.y + l.h / 2).toBeCloseTo(l.ph / 2, 1);
  });
  it("auto orientation follows the picture", () => {
    expect(layoutImage(2000, 1000, { pageSize: "A4", orientation: "auto", marginMm: 0 }).pw).toBeGreaterThan(800);
    expect(layoutImage(1000, 2000, { pageSize: "A4", orientation: "auto", marginMm: 0 }).pw).toBeLessThan(600);
  });
  it("fit-to-image page", () => {
    const l = layoutImage(800, 400, { pageSize: "fit", orientation: "portrait", marginMm: 0 });
    expect([l.pw, l.ph]).toEqual([600, 300]);
  });
});

async function makePdf(pages: number): Promise<Uint8Array> {
  const d = await PDFDocument.create();
  for (let i = 0; i < pages; i++) d.addPage([200 + i, 300]);
  return d.save();
}

describe("pdf-lib operations", () => {
  it("merges", async () => {
    const out = await mergePdfs([await makePdf(2), await makePdf(3)]);
    expect(await pageCountOf(out)).toBe(5);
  });
  it("extracts, reorders and rotates", async () => {
    const out = await extractPages(await makePdf(4), [{ index: 3, rotate: 90 }, { index: 0 }]);
    const d = await PDFDocument.load(out);
    expect(d.getPageCount()).toBe(2);
    expect(d.getPage(0).getWidth()).toBe(203);
    expect(d.getPage(0).getRotation().angle).toBe(90);
    expect(d.getPage(1).getRotation().angle).toBe(0);
  });
  it("reports damaged files plainly", async () => {
    await expect(pageCountOf(new Uint8Array([1, 2, 3]))).rejects.toThrow(/couldn't be read/);
  });
  it("images to pdf", async () => {
    // 1x1 PNG
    const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
    const out = await imagesToPdf([{ bytes: png, kind: "png" }, { bytes: png, kind: "png" }], { pageSize: "A4", orientation: "portrait", marginMm: 5 });
    expect(await pageCountOf(out)).toBe(2);
  });
});
