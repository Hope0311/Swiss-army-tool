// Small text helpers shared by the file tools (Images, PDF).

export function fmtSize(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(n < 10240 ? 1 : 0)} KB`;
  return `${(n / 1024 / 1024).toFixed(n < 10 * 1024 * 1024 ? 1 : 0)} MB`;
}

export const extOf = (name: string) => (name.match(/\.([^.\\/]+)$/)?.[1] ?? "").toLowerCase();
export const stemOf = (name: string) => name.replace(/^.*[\\/]/, "").replace(/\.[^.]*$/, "");

/** A file name Windows accepts: bad characters become `_`. */
export const cleanName = (s: string) =>
  s
    .replace(/[\\/:*?"<>|]/g, "_")
    .replace(/[\u0000-\u001f]/g, "_")
    .replace(/[. ]+$/, "")
    .slice(0, 120) || "file";

export function msg(e: unknown, fallback = "Something went wrong."): string {
  const m = (e as { message?: string })?.message;
  return typeof m === "string" && m ? m : fallback;
}

/** "−35%" or "+12%" between two sizes. */
export const pct = (after: number, before: number) => (before ? `${after <= before ? "−" : "+"}${Math.abs(Math.round(100 - (100 * after) / before))}%` : "");
