// A tool's last-used options, kept in the module's own storage.

/** Saved options merged over `defaults` (so a new option added later still gets its default). */
export async function loadPrefs<T extends object>(key: string, defaults: T): Promise<T> {
  try {
    const saved = await ok.storage.get(key);
    if (saved && typeof saved === "object") return { ...defaults, ...(saved as Partial<T>) };
  } catch {
    /* use the defaults */
  }
  return { ...defaults };
}

const timers = new Map<string, ReturnType<typeof setTimeout>>();

/** Save a moment after the last change. */
export function savePrefs(key: string, value: object, wait = 500) {
  clearTimeout(timers.get(key));
  const snapshot = JSON.parse(JSON.stringify(value));
  timers.set(
    key,
    setTimeout(() => {
      ok.storage.set(key, snapshot).catch(() => {});
    }, wait),
  );
}
