// Human-readable JSON files in a module's own folder (`ok.files`), written one change at a time.
// A file that can't be read as JSON is kept (renamed to `<name>.broken-<time>`), never silently overwritten.

const isMissing = (e: unknown) => (e as { code?: string })?.code === "not-found";

const queues = new Map<string, Promise<unknown>>();

/** Run `job` after every earlier job on the same file (read-change-write must not overlap inside one page). */
function inOrder<T>(path: string, job: () => Promise<T>): Promise<T> {
  const prev = queues.get(path) ?? Promise.resolve();
  const next = prev.then(job, job);
  queues.set(path, next.catch(() => {}));
  return next;
}

export async function readJson<T>(path: string, fallback: T): Promise<T> {
  let text: string;
  try {
    text = await ok.files.read(path);
  } catch (e) {
    if (isMissing(e)) return fallback;
    throw e;
  }
  try {
    const v = JSON.parse(text);
    if (v && typeof v === "object") return v as T;
  } catch {
    /* not JSON at all: kept below */
  }
  // unreadable as data (not JSON, or JSON that is not an object such as null): keep it, never overwrite it
  try {
    await ok.files.move(path, `${path}.broken-${Date.now()}`);
  } catch {
    /* keep going with the fallback */
  }
  return fallback;
}

export function writeJson(path: string, data: unknown) {
  return ok.files.write(path, JSON.stringify(data, null, 2) + "\n");
}

/** Read the file, let `change` edit it, write it back. Returns what was written. */
export function mutateJson<T>(path: string, fallback: () => T, change: (data: T) => T | void | Promise<T | void>): Promise<T> {
  return inOrder(path, async () => {
    const data = await readJson<T>(path, fallback());
    const out = (await change(data)) ?? data;
    await writeJson(path, out);
    return out as T;
  });
}

export function newId(): string {
  return Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
}

export function errMsg(e: unknown, fallback = "Something went wrong."): string {
  return (e as { message?: string })?.message ?? fallback;
}
