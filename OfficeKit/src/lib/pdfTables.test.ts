import { describe, expect, it } from "vitest";
import { pageToRows } from "./pdfTables";
import { asNumber, buildXlsx, colName, sheetName, zipStore } from "./xlsx";

const t = (str: string, x: number, y: number) => ({ str, x, y, w: str.length * 5, h: 10 });

describe("pageToRows", () => {
  it("builds a table from aligned columns", () => {
    const rows = pageToRows([
      t("Item", 50, 700), t("Qty", 200, 700), t("Price", 300, 700),
      t("Pen", 50, 685), t("12", 200, 685), t("1,250.50", 300, 685),
      t("Ink pot", 50, 670), t("3", 200, 670), t("9", 300, 670),
    ]);
    expect(rows).toEqual([["Item", "Qty", "Price"], ["Pen", 12, 1250.5], ["Ink pot", 3, 9]]);
  });
  it("joins words in one phrase and tolerates small baseline drift", () => {
    const rows = pageToRows([t("Hello", 50, 700), t("world", 80, 700.5), t("X", 300, 700)]);
    expect(rows).toEqual([["Hello world", "X"]]);
  });
  it("returns nothing for blank pages", () => { expect(pageToRows([t("  ", 1, 1)])).toEqual([]); });
});

describe("xlsx", () => {
  it("detects numbers conservatively", () => {
    expect(asNumber("1,234.5")).toBe(1234.5);
    expect(asNumber("007")).toBeNull();
    expect(asNumber("12345678901234567")).toBeNull();
    expect(asNumber("1,23")).toBeNull();
  });
  it("names columns and sheets", () => {
    expect(colName(0)).toBe("A"); expect(colName(26)).toBe("AA");
    const used = new Set<string>();
    expect(sheetName("a/b", used)).toBe("a b");
    expect(sheetName("A B", used)).toBe("A B 2");
  });
  it("writes a zip with the right signatures", () => {
    const z = buildXlsx([{ name: "S", rows: [["a", 1]] }]);
    expect(Array.from(z.slice(0, 4))).toEqual([0x50, 0x4b, 3, 4]);
    expect(zipStore([]).length).toBe(22);
  });
});
