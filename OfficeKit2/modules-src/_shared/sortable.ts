// Pointer-based drag-to-reorder. HTML5 drag & drop is unavailable while Tauri's file-drop handler is on.
export interface SortableOpts {
  /** CSS selector of the draggable items inside the node. */
  item: string;
  onMove: (from: number, to: number) => void;
}

export function sortable(node: HTMLElement, opts: SortableOpts) {
  let o = opts;
  let from = -1;
  let over = -1;
  let startX = 0, startY = 0;
  let dragging = false;
  let el: HTMLElement | null = null;

  const items = () => [...node.querySelectorAll<HTMLElement>(o.item)];
  const clear = () => items().forEach((i) => i.classList.remove("drag-over", "dragging"));

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const t = e.target as HTMLElement;
    if (t.closest("button, input, select, textarea, a")) return;
    el = t.closest<HTMLElement>(o.item);
    if (!el) return;
    from = items().indexOf(el);
    startX = e.clientX; startY = e.clientY; dragging = false;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up, { once: true });
  }
  function move(e: PointerEvent) {
    if (!dragging && Math.hypot(e.clientX - startX, e.clientY - startY) < 6) return;
    if (!dragging) { dragging = true; el?.classList.add("dragging"); document.body.style.cursor = "grabbing"; }
    const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>(o.item);
    const list = items();
    const idx = hit ? list.indexOf(hit) : -1;
    if (idx !== over) { list.forEach((i) => i.classList.remove("drag-over")); over = idx; if (idx >= 0 && idx !== from) list[idx].classList.add("drag-over"); }
  }
  function up() {
    window.removeEventListener("pointermove", move);
    document.body.style.cursor = "";
    clear();
    if (dragging && over >= 0 && over !== from) o.onMove(from, over);
    from = over = -1; dragging = false; el = null;
  }
  node.addEventListener("pointerdown", down);
  return {
    update(n: SortableOpts) { o = n; },
    destroy() { node.removeEventListener("pointerdown", down); window.removeEventListener("pointermove", move); },
  };
}

export function moveItem<T>(arr: T[], from: number, to: number): T[] {
  const a = arr.slice();
  const [x] = a.splice(from, 1);
  a.splice(to, 0, x);
  return a;
}
