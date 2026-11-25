// Templates on disk (`templates.json` in the module's own files), the clipboard and Quick Search.

import { mutateJson, newId, readJson } from "../../../_shared/data";
import { fillTemplate, toHtml } from "../../../_shared/templateEngine";
import { DEFAULT_DATE_FORMAT, FILE, emptyData, normalize, searchItems, usedNow, type Data, type Person, type Template } from "./model";

const fresh = () => emptyData();

export const announce = () => ok.broadcast("templates.changed", {}).catch(() => {});
export const publishSearch = (d: Data) => ok.search.publish(searchItems(d.templates)).catch(() => {});

export async function load(): Promise<Data> {
  return normalize(await readJson(FILE, fresh()));
}

export async function change(fn: (templates: Template[]) => Template[], quiet = false): Promise<Data> {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.templates = fn(n.templates);
    return n;
  });
  if (!quiet) await announce();
  await publishSearch(d);
  return d;
}

export const newTemplate = (category = ""): Template => ({ id: newId(), title: "", category, body: "", keyword: "", used: 0, lastUsed: 0 });

export async function settings(): Promise<{ dateFormat: string; richCopy: boolean }> {
  const [f, r] = await Promise.all([ok.settings.get<string>("dateFormat").catch(() => DEFAULT_DATE_FORMAT), ok.settings.get<boolean>("richCopy").catch(() => true)]);
  return { dateFormat: typeof f === "string" && f.trim() ? f : DEFAULT_DATE_FORMAT, richCopy: r !== false };
}

/** Names, companies and emails from the Contacts module, if it is installed, turned on and you approved reading them. Otherwise nothing. */
export async function people(): Promise<Person[]> {
  try {
    const rows = await ok.share.get<Person>("contacts/people");
    return Array.isArray(rows) ? rows : [];
  } catch {
    return [];
  }
}

/** Fill the blanks and put the result on the clipboard (formatted and plain, so Outlook keeps the layout). Counts as one use. Returns the text. */
export async function copyFilled(t: Template, values: Record<string, string>): Promise<string> {
  const s = await settings();
  const text = fillTemplate(t.body, values, new Date(), s.dateFormat);
  if (s.richCopy) await ok.clipboard.writeHtml(toHtml(text), text);
  else await ok.clipboard.writeText(text);
  change((l) => l.map((x) => (x.id === t.id ? usedNow(x) : x)), true).catch(() => {});
  return text;
}
