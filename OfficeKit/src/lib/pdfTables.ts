// Turns positioned PDF text into spreadsheet rows. Pure functions; pdf.js supplies the items.
import { asNumber, type Cell } from "./xlsx";

export interface TextItem { str: string; x: number; y: number; w: number; h: number }

/** Group items into lines (by baseline), then split each line into cells wherever there is a visible gap. */
export function toLines(items: TextItem[]): TextItem[][] {
  const real = items.filter((i) => i.str.trim() !== "");
  real.sort((a, b) => b.y - a.y || a.x - b.x);
  const lines: { y: number; h: number; items: TextItem[] }[] = [];
  for (const it of real) {
    const line = lines.find((l) => Math.abs(l.y - it.y) <= Math.max(2, Math.min(l.h, it.h || l.h) * 0.45));
    if (line) line.items.push(it); else lines.push({ y: it.y, h: it.h || 10, items: [it] });
  }
  lines.sort((a, b) => b.y - a.y);
  return lines.map((l) => {
    const sorted = l.items.sort((a, b) => a.x - b.x);
    const cells: TextItem[] = [];
    for (const it of sorted) {
      const last = cells[cells.length - 1];
      const em = Math.max(it.h, last?.h ?? 0, 6);
      const gap = last ? it.x - (last.x + last.w) : 0;
      if (last && gap < em * 0.9) {
        const space = gap > em * 0.15 && !/\s$/.test(last.str) && !/^\s/.test(it.str) ? " " : "";
        last.str += space + it.str; last.w = it.x + it.w - last.x; last.h = Math.max(last.h, it.h);
      } else cells.push({ ...it });
    }
    cells.forEach((c) => (c.str = c.str.trim()));
    return cells;
  });
}

/** Line up cells into columns using the left edges that repeat down the page. */
export function toRows(lines: TextItem[][]): Cell[][] {
  const xs = lines.flat().map((c) => c.x).sort((a, b) => a - b);
  const tol = 5;
  const anchors: { x: number; n: number }[] = [];
  for (const x of xs) {
    const a = anchors[anchors.length - 1];
    if (a && x - a.x <= tol) { a.x = (a.x * a.n + x) / (a.n + 1); a.n++; } else anchors.push({ x, n: 1 });
  }
  const col = (x: number) => {
    let best = 0;
    for (let i = 0; i < anchors.length; i++) { if (anchors[i].x <= x + tol) best = i; else break; }
    return best;
  };
  const rows = lines.map((cells) => {
    const row: Cell[] = [];
    for (const c of cells) {
      const i = col(c.x);
      const v: Cell = asNumber(c.str) ?? c.str;
      row[i] = row[i] === undefined || row[i] === null ? v : `${row[i]} ${c.str}`;
    }
    return Array.from(row, (v) => v ?? null);
  });
  // Drop columns that ended up empty everywhere.
  const used = new Set<number>();
  rows.forEach((r) => r.forEach((v, i) => { if (v !== null && v !== "") used.add(i); }));
  const keep = [...used].sort((a, b) => a - b);
  return rows.map((r) => keep.map((i) => r[i] ?? null));
}

export const pageToRows = (items: TextItem[]) => toRows(toLines(items));
