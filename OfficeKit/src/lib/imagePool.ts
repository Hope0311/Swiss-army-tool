// Small pool of image-conversion workers.
import type { JobOpts, JobResult } from "./imageWorker";

let workers: Worker[] = [];
let next = 0;
const waiting = new Map<number, (r: JobResult) => void>();

function ensure(): Worker[] {
  if (workers.length) return workers;
  const n = Math.max(1, Math.min(3, (navigator.hardwareConcurrency ?? 4) - 1));
  workers = Array.from({ length: n }, () => {
    const w = new Worker(new URL("./imageWorker.ts", import.meta.url), { type: "module" });
    w.onmessage = (e: MessageEvent<JobResult>) => { waiting.get(e.data.id)?.(e.data); waiting.delete(e.data.id); };
    w.onerror = (e) => { console.error(e.message); };
    return w;
  });
  return workers;
}
export const poolSize = () => ensure().length;

export function convertInWorker(slot: number, bytes: ArrayBuffer, ext: string, opts: JobOpts): Promise<JobResult> {
  const ws = ensure();
  const id = ++next;
  return new Promise((resolve) => {
    waiting.set(id, resolve);
    ws[slot % ws.length].postMessage({ id, bytes, ext, opts }, [bytes]);
  });
}

/** Free the workers (and the HEIC decoder memory) when the tool is closed. */
export function disposePool() {
  workers.forEach((w) => w.terminate());
  workers = [];
  waiting.clear();
}
