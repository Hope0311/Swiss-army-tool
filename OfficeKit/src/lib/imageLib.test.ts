import { describe, expect, it } from "vitest";
import { targetSize, type ResizeOpts } from "./imageMath";
import { extractExif, injectExif, resetOrientation } from "./jpegExif";

const o = (p: Partial<ResizeOpts>): ResizeOpts => ({ resize: "none", percent: 50, maxW: 0, maxH: 0, exactW: 0, exactH: 0, lock: true, ...p });

describe("targetSize", () => {
  it("none keeps size", () => expect(targetSize(400, 300, o({}))).toEqual({ w: 400, h: 300 }));
  it("percent", () => expect(targetSize(400, 300, o({ resize: "percent", percent: 50 }))).toEqual({ w: 200, h: 150 }));
  it("max fits inside and never enlarges", () => {
    expect(targetSize(4000, 2000, o({ resize: "max", maxW: 1000, maxH: 1000 }))).toEqual({ w: 1000, h: 500 });
    expect(targetSize(400, 300, o({ resize: "max", maxW: 1000, maxH: 1000 }))).toEqual({ w: 400, h: 300 });
    expect(targetSize(4000, 2000, o({ resize: "max", maxW: 800, maxH: 0 }))).toEqual({ w: 800, h: 400 });
  });
  it("exact with lock fits inside, without lock stretches", () => {
    expect(targetSize(400, 200, o({ resize: "exact", exactW: 800, exactH: 800 }))).toEqual({ w: 800, h: 400 });
    expect(targetSize(400, 200, o({ resize: "exact", exactW: 800, exactH: 800, lock: false }))).toEqual({ w: 800, h: 800 });
  });
  it("never returns zero", () => expect(targetSize(10, 10, o({ resize: "percent", percent: 1 })).w).toBeGreaterThanOrEqual(1));
});

// SOI, APP1(Exif, big-endian TIFF, 1 entry: orientation=6), SOS
const exifSeg = new Uint8Array([
  0xff, 0xe1, 0x00, 0x22, 0x45, 0x78, 0x69, 0x66, 0x00, 0x00,
  0x4d, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08,
  0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06, 0x00, 0x00,
  0x00, 0x00, 0x00, 0x00,
]);
const jpegWithExif = new Uint8Array([0xff, 0xd8, ...exifSeg, 0xff, 0xda, 0x00, 0x02, 0xff, 0xd9]);

describe("jpegExif", () => {
  it("extracts the exif segment", () => {
    const e = extractExif(jpegWithExif);
    expect(e).not.toBeNull();
    expect(e!.length).toBe(exifSeg.length);
  });
  it("returns null for plain jpeg / non-jpeg", () => {
    expect(extractExif(new Uint8Array([0xff, 0xd8, 0xff, 0xda, 0, 2, 0xff, 0xd9]))).toBeNull();
    expect(extractExif(new Uint8Array([1, 2, 3, 4]))).toBeNull();
  });
  it("resets orientation to 1", () => {
    const e = resetOrientation(extractExif(jpegWithExif)!);
    expect(e[10 + 8 + 2 + 8 + 1]).toBe(1);
  });
  it("injects after SOI", () => {
    const plain = new Uint8Array([0xff, 0xd8, 0xff, 0xda, 0, 2, 0xff, 0xd9]);
    const out = injectExif(plain, exifSeg);
    expect(extractExif(out)!.length).toBe(exifSeg.length);
    expect(out.length).toBe(plain.length + exifSeg.length);
  });
});

import { getOrientation } from "./jpegExif";
describe("getOrientation", () => {
  it("reads the tag", () => expect(getOrientation(jpegWithExif)).toBe(6));
  it("defaults to 1", () => expect(getOrientation(new Uint8Array([0xff, 0xd8, 0xff, 0xd9]))).toBe(1));
});

import { moveItem } from "./sortable";
describe("moveItem", () => {
  it("moves forward and back without mutating", () => {
    const a = [1, 2, 3, 4];
    expect(moveItem(a, 0, 2)).toEqual([2, 3, 1, 4]);
    expect(moveItem(a, 3, 1)).toEqual([1, 4, 2, 3]);
    expect(a).toEqual([1, 2, 3, 4]);
  });
});
