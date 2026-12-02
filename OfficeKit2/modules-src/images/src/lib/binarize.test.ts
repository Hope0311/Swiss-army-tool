import { describe, expect, it } from "vitest";
import { binarize, encodeBmp, histogram, otsu, toGray } from "./binarize";

const hist = (pairs: [number, number][]) => { const h = new Uint32Array(256); for (const [v, n] of pairs) h[v] = n; return h; };

describe("otsu", () => {
  it("splits two clean peaks between them", () => {
    const t = otsu(hist([[50, 500], [200, 500]]));
    expect(t).toBeGreaterThanOrEqual(50);
    expect(t).toBeLessThan(200);
  });
  it("finds the valley of an unbalanced bimodal histogram", () => {
    const t = otsu(hist([[30, 900], [40, 100], [180, 300], [190, 200]]));
    expect(t).toBeGreaterThanOrEqual(40);
    expect(t).toBeLessThan(180);
  });
  it("handles flat / empty images without throwing", () => {
    expect(otsu(hist([[100, 1000]]))).toBeGreaterThanOrEqual(0);
    expect(otsu(new Uint32Array(256))).toBe(128);
  });
});

describe("binarize", () => {
  const gray = new Uint8Array([0, 100, 127, 128, 200, 255]);
  it("hard cutoff: > t is white", () => {
    expect([...binarize(gray, 6, 1, { threshold: 127, invert: false, dither: false })]).toEqual([0, 0, 0, 255, 255, 255]);
  });
  it("invert swaps", () => {
    expect([...binarize(gray, 6, 1, { threshold: 127, invert: true, dither: false })]).toEqual([255, 255, 255, 0, 0, 0]);
  });
  it("dither output is strictly binary and keeps mid-grey roughly half white", () => {
    const w = 64, h = 64, g = new Uint8Array(w * h).fill(128);
    const out = binarize(g, w, h, { threshold: 127, invert: false, dither: true });
    expect(out.every((v) => v === 0 || v === 255)).toBe(true);
    const white = out.filter((v) => v === 255).length / out.length;
    expect(white).toBeGreaterThan(0.4);
    expect(white).toBeLessThan(0.6);
  });
});

describe("toGray / histogram", () => {
  it("luma and transparency→white", () => {
    const g = toGray(new Uint8ClampedArray([255, 0, 0, 255, 0, 0, 0, 0]));
    expect(g[0]).toBe(76);
    expect(g[1]).toBe(255);
    expect(histogram(g)[255]).toBe(1);
  });
});

describe("encodeBmp", () => {
  const bw = new Uint8Array([0, 255, 255, 0, 0, 255]); // 3x2
  it("8-bit has the right header and size", () => {
    const b = encodeBmp(bw, 3, 2, false);
    expect(String.fromCharCode(b[0], b[1])).toBe("BM");
    expect(b.length).toBe(14 + 40 + 1024 + 4 * 2);
    const d = 14 + 40 + 1024;
    expect([...b.slice(d, d + 3)]).toEqual([0, 0, 255]);         // bottom row is stored first
    expect([...b.slice(d + 4, d + 7)]).toEqual([0, 255, 255]);   // then the top row
  });
  it("1-bit packs bits", () => {
    const b = encodeBmp(bw, 3, 2, true);
    expect(b.length).toBe(14 + 40 + 8 + 4 * 2);
    expect(b[62]).toBe(0b00100000); // bottom row 0,0,255
    expect(b[66]).toBe(0b01100000); // top row 0,255,255
  });
});
