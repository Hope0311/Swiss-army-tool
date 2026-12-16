// Resize maths for the image converter. Pure.
export interface ResizeOpts {
  resize: "none" | "percent" | "max" | "exact";
  percent: number; maxW: number; maxH: number; exactW: number; exactH: number; lock: boolean;
}

const clampDim = (n: number) => Math.max(1, Math.round(n));

export function targetSize(w: number, h: number, o: ResizeOpts): { w: number; h: number } {
  switch (o.resize) {
    case "percent": {
      const f = Math.max(1, o.percent) / 100;
      return { w: clampDim(w * f), h: clampDim(h * f) };
    }
    case "max": {
      // Fit inside the box, never enlarge. 0 / empty means "no limit" on that side.
      const fw = o.maxW > 0 ? o.maxW / w : Infinity;
      const fh = o.maxH > 0 ? o.maxH / h : Infinity;
      const f = Math.min(1, fw, fh);
      return { w: clampDim(w * f), h: clampDim(h * f) };
    }
    case "exact": {
      const W = Math.max(1, Math.round(o.exactW)), H = Math.max(1, Math.round(o.exactH));
      if (!o.lock) return { w: W, h: H };
      const f = Math.min(W / w, H / h);
      return { w: clampDim(w * f), h: clampDim(h * f) };
    }
    default:
      return { w, h };
  }
}
