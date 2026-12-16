import { describe, expect, it } from "vitest";
import { categories, companyFor, emptyData, fieldsToFill, find, normalize, searchItems, suggestions, usedNow, type Template } from "./model";
import { fillTemplate, toHtml } from "../../../_shared/templateEngine";

const t = (id: string, p: Partial<Template> = {}): Template => ({ id, title: id, category: "", body: "", keyword: "", used: 0, lastUsed: 0, ...p });

describe("finding templates", () => {
  const list = [
    t("thanks", { title: "Thanks for your order", category: "Sales", keyword: "thx", body: "Dear {name}, thank you." }),
    t("chase", { title: "Payment reminder", category: "Finance", keyword: "pay", body: "Hi {name}, invoice {invoice no} is due.", used: 5 }),
    t("away", { title: "Out of office", category: "General", body: "I am away until {date}." }),
  ];
  it("nothing typed lists everything, most used first", () => {
    expect(find(list, "").map((x) => x.id)).toEqual(["chase", "away", "thanks"]);
  });
  it("searches title, category, keyword and body", () => {
    expect(find(list, "payment").map((x) => x.id)).toEqual(["chase"]);
    expect(find(list, "sales").map((x) => x.id)).toEqual(["thanks"]);
    expect(find(list, "until").map((x) => x.id)).toEqual(["away"]);
    expect(find(list, "zzzz")).toEqual([]);
  });
  it("a keyword typed exactly goes first", () => {
    expect(find(list, "thx")[0].id).toBe("thanks");
    expect(find(list, "pay")[0].id).toBe("chase");
  });
  it("can be limited to one category", () => {
    expect(find(list, "", "Finance").map((x) => x.id)).toEqual(["chase"]);
    expect(categories(list)).toEqual(["Finance", "General", "Sales"]);
  });
  it("the blanks to fill exclude date, time and tomorrow", () => {
    expect(fieldsToFill(list[1])).toEqual(["name", "invoice no"]);
    expect(fieldsToFill(list[2])).toEqual([]);
  });
});

describe("filling and copying (the 1.0 engine)", () => {
  const now = new Date(2026, 10, 25, 9, 5);
  it("fills fields, the date in the chosen format, and leaves blanks it wasn't given", () => {
    expect(fillTemplate("Hi {name}, {date} / {tomorrow} {x}", { name: "Ali" }, now, "DD/MM/YYYY")).toBe("Hi Ali, 25/11/2026 / 26/11/2026 {x}");
  });
  it("the HTML copy keeps line breaks and escapes angle brackets", () => {
    const html = toHtml("Hi <b>Ali</b>\nBye");
    expect(html).toContain("&lt;b&gt;Ali&lt;/b&gt;<br>Bye");
    expect(html).not.toContain("<b>");
  });
});

describe("people from Contacts", () => {
  const people = [
    { name: "Ali Hassan", company: "Acme Sdn Bhd", email: "ali@acme.my" },
    { name: "Mei Ling", company: "Acme Sdn Bhd", email: "" },
    { name: "Raj", company: "", email: "" },
  ];
  it("a known name fills the company, whatever the case", () => {
    expect(companyFor(people, "ali hassan")).toBe("Acme Sdn Bhd");
    expect(companyFor(people, "  MEI LING ")).toBe("Acme Sdn Bhd");
    expect(companyFor(people, "Raj")).toBe("");
    expect(companyFor(people, "Somebody else")).toBe("");
    expect(companyFor([], "Ali")).toBe("");
    expect(companyFor(people, "")).toBe("");
  });
  it("suggestions are the distinct non-empty names and companies", () => {
    expect(suggestions(people, "name")).toEqual(["Ali Hassan", "Mei Ling", "Raj"]);
    expect(suggestions(people, "company")).toEqual(["Acme Sdn Bhd"]);
    expect(suggestions([], "name")).toEqual([]);
  });
});

describe("the rest", () => {
  it("using a template counts it", () => {
    expect(usedNow(t("a", { used: 2 }), 99)).toMatchObject({ used: 3, lastUsed: 99 });
  });
  it("Quick Search items open the fill form in the pop-up", () => {
    const items = searchItems([t("a", { title: "A", category: "X", keyword: "k", body: "hello   world" })]);
    expect(items[0]).toEqual({ id: "tpl:a", title: "A", subtitle: "X", keywords: ["k", "hello world"], popup: "quick" });
  });
  it("tolerates a damaged file", () => {
    expect(normalize({ templates: [{ id: "a", body: "b" } as never, { id: 3 } as never, null as never] }).templates).toHaveLength(1);
    expect(normalize(null)).toEqual(emptyData());
  });
});
