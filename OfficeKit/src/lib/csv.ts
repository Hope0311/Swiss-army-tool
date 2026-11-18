// CSV parsing / writing and contact import logic. Pure functions.

export interface Contact {
  id: string;
  name: string;
  company: string;
  department: string;
  title: string;
  relationship: string;
  phone: string;
  email: string;
  remark: string;
}

export const CONTACT_COLUMNS = [
  "name", "company", "department", "job title", "relationship", "phone", "email", "remark",
] as const;

export function parseCsv(text: string): string[][] {
  const src = text.replace(/^﻿/, "");
  // Excel in some locales saves with ';'
  const firstLine = src.split(/\r?\n/, 1)[0] ?? "";
  const delim = (firstLine.match(/;/g)?.length ?? 0) > (firstLine.match(/,/g)?.length ?? 0) ? ";" : ",";
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let q = false;
  for (let i = 0; i < src.length; i++) {
    const c = src[i];
    if (q) {
      if (c === '"') {
        if (src[i + 1] === '"') { cell += '"'; i++; } else q = false;
      } else cell += c;
    } else if (c === '"') q = true;
    else if (c === delim) { row.push(cell); cell = ""; }
    else if (c === "\n" || c === "\r") {
      if (c === "\r" && src[i + 1] === "\n") i++;
      row.push(cell); cell = "";
      rows.push(row); row = [];
    } else cell += c;
  }
  if (cell !== "" || row.length) { row.push(cell); rows.push(row); }
  return rows.filter((r) => r.some((c) => c.trim() !== ""));
}

export function toCsv(rows: string[][]): string {
  const esc = (s: string) => (/[",\r\n;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
  return "﻿" + rows.map((r) => r.map(esc).join(",")).join("\r\n") + "\r\n";
}

export function contactsToCsv(list: Contact[]): string {
  return toCsv([
    [...CONTACT_COLUMNS],
    ...list.map((c) => [c.name, c.company, c.department, c.title, c.relationship, c.phone, c.email, c.remark]),
  ]);
}

export function csvTemplate(): string {
  return toCsv([[...CONTACT_COLUMNS], ["Jane Doe", "Acme Ltd", "Sales", "Manager", "Client", "+1 555 0100", "jane@acme.com", "Met at expo"]]);
}

const ALIASES: Record<string, keyof Omit<Contact, "id">> = {
  name: "name", "full name": "name", company: "company", organisation: "company", organization: "company",
  department: "department", dept: "department", "job title": "title", title: "title", position: "title",
  relationship: "relationship", relation: "relationship", phone: "phone", mobile: "phone", tel: "phone",
  telephone: "phone", email: "email", "e-mail": "email", remark: "remark", remarks: "remark", notes: "remark", note: "remark",
};

export interface ImportResult {
  added: Omit<Contact, "id">[];
  duplicates: Omit<Contact, "id">[];
  skipped: number;
  error?: string;
}

const norm = (s: string) => s.trim().toLowerCase();

export function isDuplicate(c: Pick<Contact, "name" | "email">, existing: Pick<Contact, "name" | "email">[]): boolean {
  const e = norm(c.email);
  const n = norm(c.name);
  return existing.some((x) => (e !== "" && norm(x.email) === e) || (e === "" && n !== "" && norm(x.name) === n && norm(x.email) === ""));
}

/** Turn CSV text into new contacts, flagging duplicates (same email, or same name when no email). */
export function importContacts(text: string, existing: Pick<Contact, "name" | "email">[]): ImportResult {
  const rows = parseCsv(text);
  if (rows.length === 0) return { added: [], duplicates: [], skipped: 0, error: "The file is empty." };
  const header = rows[0].map((h) => ALIASES[norm(h)]);
  if (!header.includes("name") && !header.includes("email")) {
    return { added: [], duplicates: [], skipped: 0, error: "No 'name' or 'email' column found. Use the template." };
  }
  const added: Omit<Contact, "id">[] = [];
  const duplicates: Omit<Contact, "id">[] = [];
  let skipped = 0;
  const known = [...existing];
  for (const r of rows.slice(1)) {
    const c: Omit<Contact, "id"> = { name: "", company: "", department: "", title: "", relationship: "", phone: "", email: "", remark: "" };
    header.forEach((key, i) => { if (key && r[i] !== undefined) c[key] = r[i].trim(); });
    if (!c.name && !c.email) { skipped++; continue; }
    if (isDuplicate(c, known)) duplicates.push(c);
    else { added.push(c); known.push(c); }
  }
  return { added, duplicates, skipped };
}
