// Module pages run in a sandbox with no origin of their own. There the browser refuses `new Worker(url)` for the
// module's files ("cannot be accessed from origin null"), and a blob worker can't be a *module* worker either. A
// classic blob worker does work, so: fetch the worker's code (the module's own file, allowed) and start it from a blob.
// The code must be one self-contained script: no `import` lines (build it with worker format "iife").
const cache = new Map<string, string>();

export async function makeWorker(url: string | URL): Promise<Worker> {
  const abs = new URL(url, location.href).href;
  let code = cache.get(abs);
  if (code === undefined) {
    const res = await fetch(abs);
    if (!res.ok) throw new Error("Couldn't start a background worker.");
    // pdf.js's worker file ends with an `export {…}` line a classic script can't have; the worker starts itself without it
    // (`import.meta` isn't allowed in a classic script either; pdf.js's image decoders only use it to find their own folder)
    code = (await res.text()).replace(/import\.meta\.url/g, "self.location.href").replace(/\bexport\s*\{[^}]*\}\s*;?\s*(\/\/# sourceMappingURL=\S*\s*)?$/, "");
    cache.set(abs, code);
  }
  return new Worker(URL.createObjectURL(new Blob([code], { type: "text/javascript" })));
}
