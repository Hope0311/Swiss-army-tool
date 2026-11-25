// Contacts on disk (`contacts.json` in the module's own files), the shared "people" data for Templates, and Quick Search.

import { mutateJson, newId, readJson } from "../../../_shared/data";
import { DEFAULT_RELATIONSHIPS, FILE, emptyData, normalize, peopleRows, relationshipList, searchItems, type Contact, type Data } from "./model";

const fresh = () => emptyData();

export const announce = () => ok.broadcast("contacts.changed", {}).catch(() => {});

/** Everything other parts of OfficeKit know about the contacts: Templates (names, companies and emails only) and Quick Search. */
export async function publishAll(d: Data) {
  await Promise.all([ok.share.publish("people", peopleRows(d.contacts)).catch(() => {}), ok.search.publish(searchItems(d.contacts)).catch(() => {})]);
}

export async function load(): Promise<Data> {
  return normalize(await readJson(FILE, fresh()));
}

export async function change(fn: (contacts: Contact[]) => Contact[]): Promise<Data> {
  const d = await mutateJson(FILE, fresh, (data) => {
    const n = normalize(data);
    n.contacts = fn(n.contacts);
    return n;
  });
  await announce();
  await publishAll(d);
  return d;
}

export const newContactId = newId;

export async function relationships(): Promise<string[]> {
  const t = await ok.settings.get<string>("relationships").catch(() => DEFAULT_RELATIONSHIPS);
  const l = relationshipList(typeof t === "string" ? t : DEFAULT_RELATIONSHIPS);
  return l.length ? l : relationshipList(DEFAULT_RELATIONSHIPS);
}

/** Put text on the clipboard. Resolves to false when there was nothing to copy. */
export async function copyText(text: string | null): Promise<boolean> {
  if (!text) return false;
  await ok.clipboard.writeText(text);
  return true;
}
