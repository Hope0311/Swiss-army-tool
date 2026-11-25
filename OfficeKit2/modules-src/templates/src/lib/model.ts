// The Templates rules as plain functions (no OfficeKit calls in here, so they are easy to test).
// Placeholders and filling come from OfficeKit 1.0's templateEngine (../../_shared/templateEngine.ts, with its tests).

import { fuzzy } from "../../../_shared/util";
import { blankFields } from "../../../_shared/templateEngine";

export type Template = { id: string; title: string; category: string; body: string; keyword: string; used: number; lastUsed: number };
export type Data = { version: 1; templates: Template[] };
export type Person = { name: string; company: string; email: string };

export const FILE = "templates.json";
export const emptyData = (): Data => ({ version: 1, templates: [] });
export const DEFAULT_DATE_FORMAT = "D MMM YYYY";

export function normalize(d: Partial<Data> | null | undefined): Data {
  const templates = (Array.isArray(d?.templates) ? d!.templates : []).filter((t) => t && typeof t.id === "string" && typeof t.body === "string");
  for (const t of templates) {
    t.title = typeof t.title === "string" ? t.title : "Untitled template";
    t.category = typeof t.category === "string" ? t.category : "";
    t.keyword = typeof t.keyword === "string" ? t.keyword : "";
    t.used = Number.isFinite(t.used) ? t.used : 0;
    t.lastUsed = Number.isFinite(t.lastUsed) ? t.lastUsed : 0;
  }
  return { version: 1, templates };
}

/** The templates that match what was typed, best first: the keyword typed exactly wins, then the best fuzzy match, then the most used. */
export function find(templates: Template[], query: string, category = ""): Template[] {
  const q = query.trim().toLowerCase();
  const scored = templates
    .filter((t) => !category || t.category === category)
    .map((t) => {
      let s = fuzzy(query, `${t.title} ${t.category} ${t.keyword} ${t.body}`);
      if (s >= 0 && q && t.keyword && t.keyword.toLowerCase() === q) s += 1000;
      return { t, s };
    })
    .filter((r) => r.s >= 0);
  scored.sort((a, b) => b.s - a.s || b.t.used - a.t.used || b.t.lastUsed - a.t.lastUsed || a.t.title.localeCompare(b.t.title));
  return scored.map((r) => r.t);
}

export const categories = (templates: Template[]) => [...new Set(templates.map((t) => t.category).filter(Boolean))].sort();

/** The fields the person has to fill in (everything except {date}, {time} and {tomorrow}). */
export const fieldsToFill = (t: Template) => blankFields(t.body);

// ---- people (from the Contacts module, when it is there)

/** When a known name is chosen, its company. Case does not matter; an unknown name gives nothing. */
export function companyFor(people: Person[], name: string): string {
  const n = name.trim().toLowerCase();
  if (!n) return "";
  return people.find((p) => p.name.trim().toLowerCase() === n)?.company ?? "";
}

export const suggestions = (people: Person[], field: "name" | "company") =>
  [...new Set(people.map((p) => (field === "name" ? p.name : p.company)).filter(Boolean))].slice(0, 2000);

export function usedNow(t: Template, now = Date.now()): Template {
  return { ...t, used: t.used + 1, lastUsed: now };
}

export function searchItems(templates: Template[]) {
  return templates.slice(0, 1000).map((t) => ({
    id: `tpl:${t.id}`,
    title: t.title,
    subtitle: t.category || "Template",
    keywords: [t.keyword, t.body.replace(/\s+/g, " ").slice(0, 160)].filter(Boolean),
    // choosing one opens the fill form in the pop-up
    popup: "quick",
  }));
}
