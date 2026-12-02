// Small pool of image-conversion workers.
import type { JobOpts, JobResult } from "./imageWorker";
import workerUrl from "./imageWorker.ts?worker&url";
import { makeWorker } from "../worker";

let workers: Worker[] = [];
let starting: Promise<Worker[]> | null = null;
let next = 0;
const waiting = new Map<number, (r: JobResult) => void>();

function failAll(error: string) {
  for (const [id, done] of waiting) done({ id, ok: false, error });
  waiting.clear();
}

function ensure(): Promise<Worker[]> {
  if (workers.length) return Promise.resolve(workers);
  starting ??= (async () => {
    const n = Math.max(1, Math.min(3, (navigator.hardwareConcurrency ?? 4) - 1));
    const made = await Promise.all(
      Array.from({ length: n }, async () => {
        const w = await makeWorker(workerUrl);
        w.onmessage = (e: MessageEvent<JobResult>) => {
          waiting.get(e.data.id)?.(e.data);
          waiting.delete(e.data.id);
        };
        w.onerror = (e) => failAll(e.message || "The picture worker stopped.");
        return w;
      }),
    );
    workers = made;
    return made;
  })().finally(() => {
    starting = null;
  });
  return starting;
}

/** Start the workers and say how many there are. */
export const poolSize = async () => (await ensure()).length;

export async function convertInWorker(slot: number, bytes: ArrayBuffer, ext: string, opts: JobOpts): Promise<JobResult> {
  const ws = await ensure();
  const id = ++next;
  return new Promise((resolve) => {
    waiting.set(id, resolve);
    ws[slot % ws.length].postMessage({ id, bytes, ext, opts }, [bytes]);
  });
}

/** Free the workers (and the HEIC decoder memory) when the tool is closed. */
export function disposePool() {
  failAll("Stopped.");
  workers.forEach((w) => w.terminate());
  workers = [];
}
