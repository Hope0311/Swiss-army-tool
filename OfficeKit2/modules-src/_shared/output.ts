// Saving results. One result: the Windows "save as" dialog. Many results (a batch, the pages of a PDF):
// the person chooses a folder once and every file goes into it, never replacing anything that is already there.
// `outputFolder` follows Svelte's store contract, so a component can just write `$outputFolder`.

export interface Folder {
  handle: string;
  name: string;
}
export class Cancelled extends Error {
  constructor() {
    super("Cancelled.");
  }
}

let current: Folder | null = null;
const listeners = new Set<(f: Folder | null) => void>();
const set = (f: Folder | null) => {
  current = f;
  listeners.forEach((l) => l(f));
};

export const outputFolder = {
  subscribe(run: (f: Folder | null) => void) {
    listeners.add(run);
    run(current);
    return () => {
      listeners.delete(run);
    };
  },
};

/** Ask for a folder. Keeps the old one when the person cancels. */
export async function chooseFolder(): Promise<Folder | null> {
  const f = await ok.files.pickFolder();
  if (f) set(f);
  return f;
}

/** Save one file into the chosen folder (asking for the folder first if there isn't one). Returns the name it got. */
export async function saveToFolder(name: string, data: Uint8Array | string): Promise<string> {
  for (let attempt = 0; attempt < 2; attempt++) {
    const f = current ?? (await chooseFolder());
    if (!f) throw new Cancelled();
    try {
      return (await ok.files.saveInto(f.handle, name, data)).name;
    } catch (e) {
      if ((e as { code?: string })?.code === "bad-handle" && attempt === 0) {
        set(null);
        continue;
      }
      throw e;
    }
  }
  throw new Cancelled();
}

/** One result, with the Windows "save as" dialog. `null` when the person cancelled. */
export async function saveOne(defaultName: string, typeName: string, extension: string, data: Uint8Array | string): Promise<string | null> {
  const r = await ok.files.saveAs({ defaultName, filters: [{ name: typeName, extensions: [extension] }] }, data);
  return r.saved ? (r.name ?? defaultName) : null;
}
