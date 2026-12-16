// The Contacts rules as plain functions (no OfficeKit calls in here, so they are easy to test).
// The CSV reading and writing is OfficeKit 1.0's (../../_shared/csv.ts, with its tests).

import { fuzzyLower } from "../../../_shared/util";
import type { Contact } from "../../../_shared/csv";

export type { Contact };
export type Data = { version: 1; contacts: Contact[] };
export const FILE = "contacts.json";
export const emptyData = (): Data => ({ version: 1, contacts: [] });
export const DEFAULT_RELATIONSHIPS = "Client, Supplier, Colleague, Friend, Other";

const FIELDS = ["name", "company", "department", "title", "relationship", "phone", "email", "remark"] as const;

export const blankContact = (id: string, relationship = ""): Contact => ({ id, name: "", company: "", department: "", title: "", relationship, phone: "", email: "", remark: "" });

export function normalize(d: Partial<Data> | null | undefined): Data {
  const contacts = (Array.isArray(d?.contacts) ? d!.contacts : []).filter((c) => c && typeof c.id === "string");
  for (const c of contacts) for (const f of FIELDS) if (typeof c[f] !== "string") c[f] = "";
  return { version: 1, contacts };
}

/** "Ali, Manager, Acme": what you paste into an email or a form. */
export const card = (c: Contact) => [c.name, [c.title, c.company].filter(Boolean).join(", ")].filter(Boolean).join(", ");

export const relationshipList = (text: string) => [...new Set(text.split(/[,\n]/).map((s) => s.trim()).filter(Boolean))];

// ---- instant search over every field

export type Indexed = { c: Contact; hay: string };

/** Lower-case every contact once, so a keystroke only has to scan strings (5,000 contacts take a few milliseconds). */
export function buildIndex(contacts: Contact[]): Indexed[] {
  return contacts.map((c) => ({ c, hay: `${c.name} ${c.company} ${c.department} ${c.title} ${c.relationship} ${c.phone} ${c.email} ${c.remark}`.toLowerCase() }));
}

export function search(index: Indexed[], query: string, rel = "", company = ""): Contact[] {
  const q = query.trim().toLowerCase();
  const scored: { c: Contact; s: number }[] = [];
  for (const { c, hay } of index) {
    if ((rel && c.relationship !== rel) || (company && c.company !== company)) continue;
    const s = q ? fuzzyLower(q, hay) : 0;
    if (s >= 0) scored.push({ c, s });
  }
  scored.sort((a, b) => b.s - a.s || (a.c.name || a.c.email).localeCompare(b.c.name || b.c.email));
  return scored.map((x) => x.c);
}

export const companies = (contacts: Contact[]) => [...new Set(contacts.map((c) => c.company).filter(Boolean))].sort((a, b) => a.localeCompare(b));

// ---- what other parts of OfficeKit get

/** What Templates may read (and nothing more): name, company and email. */
export const peopleRows = (contacts: Contact[]) => contacts.map((c) => ({ name: c.name, company: c.company, email: c.email }));

export function searchItems(contacts: Contact[]) {
  return contacts.slice(0, 5000).map((c) => ({
    id: `c:${c.id}`,
    title: c.name || c.email,
    subtitle: [c.title, c.company].filter(Boolean).join(", ") || c.email || c.phone,
    keywords: [c.company, c.email, c.phone, c.department, c.remark.slice(0, 80)].filter(Boolean),
  }));
}

/** The text for each quick action, or null when this contact has nothing to give (so the page can say so). */
export function actionText(c: Contact, what: "email" | "phone" | "card"): string | null {
  const v = what === "email" ? c.email.trim() : what === "phone" ? c.phone.trim() : card(c);
  return v || null;
}
