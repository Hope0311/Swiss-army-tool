import { describe, expect, it } from "vitest";
import { actionText, blankContact, buildIndex, card, companies, emptyData, normalize, peopleRows, relationshipList, search, searchItems, type Contact } from "./model";

const c = (id: string, p: Partial<Contact> = {}): Contact => ({ ...blankContact(id), ...p });
const people: Contact[] = [
  c("1", { name: "Ali Hassan", company: "Acme Sdn Bhd", title: "Manager", email: "ali@acme.my", phone: "+60 12 345 6789", relationship: "Client", remark: "met at the expo" }),
  c("2", { name: "Mei Ling", company: "Beta Trading", department: "Sales", email: "mei@beta.my", relationship: "Supplier" }),
  c("3", { name: "Raj Kumar", company: "Acme Sdn Bhd", phone: "012-777 8888", relationship: "Client" }),
  c("4", { email: "info@nobody.my" }),
];

describe("instant search across every field", () => {
  const idx = buildIndex(people);
  it("finds by name, company, department, title, phone, email and remark", () => {
    expect(search(idx, "ali").map((x) => x.id)).toEqual(["1"]);
    expect(search(idx, "beta").map((x) => x.id)).toEqual(["2"]);
    expect(search(idx, "sales").map((x) => x.id)).toEqual(["2"]);
    expect(search(idx, "manager").map((x) => x.id)).toEqual(["1"]);
    expect(search(idx, "777").map((x) => x.id)).toEqual(["3"]);
    expect(search(idx, "nobody.my").map((x) => x.id)).toEqual(["4"]);
    expect(search(idx, "expo").map((x) => x.id)).toEqual(["1"]);
    expect(search(idx, "zzzzz")).toEqual([]);
  });
  it("several words all have to match", () => {
    expect(search(idx, "acme raj").map((x) => x.id)).toEqual(["3"]);
    expect(search(idx, "acme").map((x) => x.id).sort()).toEqual(["1", "3"]);
  });
  it("nothing typed lists everyone by name; filters narrow it", () => {
    expect(search(idx, "").map((x) => x.id)).toEqual(["1", "4", "2", "3"]);
    expect(search(idx, "", "Client").map((x) => x.id)).toEqual(["1", "3"]);
    expect(search(idx, "", "", "Beta Trading").map((x) => x.id)).toEqual(["2"]);
    expect(search(idx, "ali", "Supplier")).toEqual([]);
  });
  it("5,000 contacts: one keystroke is quick", () => {
    const many: Contact[] = Array.from({ length: 5000 }, (_, i) => c(String(i), { name: `Person ${i} Lastname${i * 7}`, company: `Company ${i % 300}`, email: `person${i}@company${i % 300}.my`, phone: `012-${1000000 + i}`, remark: "some remark text about this contact" }));
    const index = buildIndex(many);
    const t = performance.now();
    for (const q of ["p", "per", "person 12", "company 7", "012-100", "zzz"]) search(index, q);
    const each = (performance.now() - t) / 6;
    expect(each).toBeLessThan(50);
  });
});

describe("quick actions", () => {
  it("the card line is name, title, company", () => {
    expect(card(people[0])).toBe("Ali Hassan, Manager, Acme Sdn Bhd");
    expect(card(people[1])).toBe("Mei Ling, Beta Trading");
    expect(card(people[3])).toBe("");
  });
  it("an action with nothing to give says so", () => {
    expect(actionText(people[0], "email")).toBe("ali@acme.my");
    expect(actionText(people[1], "phone")).toBeNull();
    expect(actionText(people[3], "card")).toBeNull();
    expect(actionText(c("x", { email: "  a@b.my " }), "email")).toBe("a@b.my");
  });
});

describe("what other parts of OfficeKit get", () => {
  it("Templates only ever sees name, company and email", () => {
    expect(peopleRows(people)[0]).toEqual({ name: "Ali Hassan", company: "Acme Sdn Bhd", email: "ali@acme.my" });
    expect(Object.keys(peopleRows(people)[1]).sort()).toEqual(["company", "email", "name"]);
  });
  it("Quick Search shows the name (or email) with title and company", () => {
    const items = searchItems(people);
    expect(items[0]).toMatchObject({ id: "c:1", title: "Ali Hassan", subtitle: "Manager, Acme Sdn Bhd" });
    expect(items[3]).toMatchObject({ title: "info@nobody.my", subtitle: "info@nobody.my" });
  });
  it("distinct company list and relationship settings", () => {
    expect(companies(people)).toEqual(["Acme Sdn Bhd", "Beta Trading"]);
    expect(relationshipList("Client, Supplier\nFriend,  , Client")).toEqual(["Client", "Supplier", "Friend"]);
  });
  it("tolerates a damaged file", () => {
    const n = normalize({ contacts: [{ id: "a", name: 5 } as never, null as never, { nope: 1 } as never] });
    expect(n.contacts).toHaveLength(1);
    expect(n.contacts[0].name).toBe("");
    expect(normalize(undefined)).toEqual(emptyData());
  });
});
