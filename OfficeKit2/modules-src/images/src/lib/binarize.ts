// Colour → black & white maths for the Images ▸ Binarize mode. Pure, no DOM.

/** Rec.601 luma of an RGBA buffer. Transparent pixels are treated as white. */
export function toGray(rgba: Uint8ClampedArray | Uint8Array): Uint8Array {
  const n = rgba.length >> 2;
  const g = new Uint8Array(n);
  for (let i = 0, p = 0; i < n; i++, p += 4) {
    const a = rgba[p + 3] / 255;
    const y = 0.299 * rgba[p] + 0.587 * rgba[p + 1] + 0.114 * rgba[p + 2];
    g[i] = Math.round(y * a + 255 * (1 - a));
  }
  return g;
}

export function histogram(gray: Uint8Array): Uint32Array {
  const h = new Uint32Array(256);
  for (let i = 0; i < gray.length; i++) h[gray[i]]++;
  return h;
}

/** Otsu's method: the cutoff t (0–254) that best separates dark from light. Pixels > t are white. */
export function otsu(hist: ArrayLike<number>): number {
  let total = 0, sumAll = 0;
  for (let i = 0; i < 256; i++) { total += hist[i]; sumAll += i * hist[i]; }
  if (!total) return 128;
  let wB = 0, sumB = 0, best = -1, bestT = 128;
  for (let t = 0; t < 256; t++) {
    wB += hist[t];
    if (!wB) continue;
    const wF = total - wB;
    if (!wF) break;
    sumB += t * hist[t];
    const mB = sumB / wB, mF = (sumAll - sumB) / wF;
    const between = wB * wF * (mB - mF) * (mB - mF);
    if (between > best) { best = between; bestT = t; }
  }
  return bestT;
}

export interface BinOpts { threshold: number; invert: boolean; dither: boolean }

/** Returns a buffer containing only 0 (black) and 255 (white). */
export function binarize(gray: Uint8Array, w: number, h: number, o: BinOpts): Uint8Array {
  const out = new Uint8Array(w * h);
  const t = Math.min(255, Math.max(0, Math.round(o.threshold)));
  if (!o.dither) {
    for (let i = 0; i < out.length; i++) out[i] = gray[i] > t ? 255 : 0;
  } else {
    // Floyd–Steinberg error diffusion, aimed at the same mid-point the threshold picks.
    const mid = t + 0.5;
    const buf = new Float32Array(gray);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = y * w + x;
        const old = buf[i];
        const nv = old > mid ? 255 : 0;
        out[i] = nv;
        const err = old - nv;
        if (x + 1 < w) buf[i + 1] += (err * 7) / 16;
        if (y + 1 < h) {
          if (x > 0) buf[i + w - 1] += (err * 3) / 16;
          buf[i + w] += (err * 5) / 16;
          if (x + 1 < w) buf[i + w + 1] += err / 16;
        }
      }
    }
  }
  if (o.invert) for (let i = 0; i < out.length; i++) out[i] = 255 - out[i];
  return out;
}

/** Expand a 0/255 plane to RGBA for canvas use. */
export function toRgba(bw: Uint8Array): Uint8ClampedArray {
  const rgba = new Uint8ClampedArray(bw.length * 4);
  for (let i = 0, p = 0; i < bw.length; i++, p += 4) { rgba[p] = rgba[p + 1] = rgba[p + 2] = bw[i]; rgba[p + 3] = 255; }
  return rgba;
}

/** BMP encoder for a 0/255 plane: 8-bit grayscale palette, or true 1-bit. Rows are bottom-up, 4-byte padded. */
export function encodeBmp(bw: Uint8Array, w: number, h: number, oneBit: boolean): Uint8Array {
  const bpp = oneBit ? 1 : 8;
  const rowBytes = (((w * bpp + 31) >> 5) << 2);
  const palette = oneBit ? 2 : 256;
  const dataOff = 14 + 40 + palette * 4;
  const size = dataOff + rowBytes * h;
  const buf = new Uint8Array(size);
  const dv = new DataView(buf.buffer);
  buf[0] = 0x42; buf[1] = 0x4d;
  dv.setUint32(2, size, true);
  dv.setUint32(10, dataOff, true);
  dv.setUint32(14, 40, true);
  dv.setInt32(18, w, true);
  dv.setInt32(22, h, true);
  dv.setUint16(26, 1, true);
  dv.setUint16(28, bpp, true);
  dv.setUint32(34, rowBytes * h, true);
  dv.setUint32(46, palette, true);
  if (oneBit) { buf.set([255, 255, 255, 0], 14 + 40 + 4); } // index 0 = black (zeros), index 1 = white
  else for (let i = 0; i < 256; i++) buf.set([i, i, i, 0], 14 + 40 + i * 4);
  for (let y = 0; y < h; y++) {
    const row = dataOff + (h - 1 - y) * rowBytes;
    for (let x = 0; x < w; x++) {
      const white = bw[y * w + x] > 127;
      if (oneBit) { if (white) buf[row + (x >> 3)] |= 0x80 >> (x & 7); }
      else buf[row + x] = white ? 255 : 0;
    }
  }
  return buf;
}
