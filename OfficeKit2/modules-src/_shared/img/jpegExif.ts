// Copy the EXIF block from one JPEG into another (used when "strip metadata" is off).

/** Returns the full APP1 segment (marker + length + payload) holding EXIF, or null. */
export function extractExif(jpeg: Uint8Array): Uint8Array | null {
  if (jpeg.length < 4 || jpeg[0] !== 0xff || jpeg[1] !== 0xd8) return null;
  let i = 2;
  while (i + 4 <= jpeg.length) {
    if (jpeg[i] !== 0xff) return null;
    const marker = jpeg[i + 1];
    if (marker === 0xda || marker === 0xd9) return null; // image data starts, no EXIF found
    const len = (jpeg[i + 2] << 8) | jpeg[i + 3];
    if (marker === 0xe1 && len >= 8 && jpeg[i + 4] === 0x45 && jpeg[i + 5] === 0x78 && jpeg[i + 6] === 0x69 && jpeg[i + 7] === 0x66) {
      return jpeg.slice(i, i + 2 + len);
    }
    i += 2 + len;
  }
  return null;
}

/** Set the Orientation tag to 1 ("normal"), because the pixels were already rotated on decode. */
export function resetOrientation(app1: Uint8Array): Uint8Array {
  const out = app1.slice();
  const tiff = 10; // marker(2) + length(2) + "Exif\0\0"(6)
  if (out.length < tiff + 8) return out;
  const le = out[tiff] === 0x49;
  const u16 = (o: number) => (le ? out[o] | (out[o + 1] << 8) : (out[o] << 8) | out[o + 1]);
  const u32 = (o: number) => (le ? (out[o] | (out[o + 1] << 8) | (out[o + 2] << 16) | (out[o + 3] << 24)) >>> 0 : ((out[o] << 24) | (out[o + 1] << 16) | (out[o + 2] << 8) | out[o + 3]) >>> 0);
  const ifd = tiff + u32(tiff + 4);
  if (ifd + 2 > out.length) return out;
  const n = u16(ifd);
  for (let k = 0; k < n; k++) {
    const e = ifd + 2 + k * 12;
    if (e + 12 > out.length) break;
    if (u16(e) === 0x0112) {
      if (le) { out[e + 8] = 1; out[e + 9] = 0; } else { out[e + 8] = 0; out[e + 9] = 1; }
      break;
    }
  }
  return out;
}

/** Insert an APP1 segment right after SOI (and after a JFIF APP0 if present). */
export function injectExif(jpeg: Uint8Array, app1: Uint8Array): Uint8Array {
  if (jpeg.length < 4 || jpeg[0] !== 0xff || jpeg[1] !== 0xd8) return jpeg;
  let at = 2;
  if (jpeg[2] === 0xff && jpeg[3] === 0xe0) at = 4 + ((jpeg[4] << 8) | jpeg[5]);
  const out = new Uint8Array(jpeg.length + app1.length);
  out.set(jpeg.subarray(0, at), 0);
  out.set(app1, at);
  out.set(jpeg.subarray(at), at + app1.length);
  return out;
}

/** EXIF orientation (1-8) of a JPEG, or 1 when absent. */
export function getOrientation(jpeg: Uint8Array): number {
  const app1 = extractExif(jpeg);
  if (!app1) return 1;
  const tiff = 10;
  if (app1.length < tiff + 8) return 1;
  const le = app1[tiff] === 0x49;
  const u16 = (o: number) => (le ? app1[o] | (app1[o + 1] << 8) : (app1[o] << 8) | app1[o + 1]);
  const u32 = (o: number) => (le ? (app1[o] | (app1[o + 1] << 8) | (app1[o + 2] << 16) | (app1[o + 3] << 24)) >>> 0 : ((app1[o] << 24) | (app1[o + 1] << 16) | (app1[o + 2] << 8) | app1[o + 3]) >>> 0);
  const ifd = tiff + u32(tiff + 4);
  if (ifd + 2 > app1.length) return 1;
  const n = u16(ifd);
  for (let k = 0; k < n; k++) {
    const e = ifd + 2 + k * 12;
    if (e + 12 > app1.length) break;
    if (u16(e) === 0x0112) return u16(e + 8) || 1;
  }
  return 1;
}
