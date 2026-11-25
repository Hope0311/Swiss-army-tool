import { describe, expect, it } from "vitest";
import { blankFields, extractFields, fillTemplate, formatDate, toHtml } from "./templateEngine";

const now = new Date(2026, 10, 16, 9, 5);

describe("templateEngine", () => {
  it("formats the default date", () => {
    expect(formatDate(now)).toBe("16 Nov 2026");
    expect(formatDate(now, "DD/MM/YY")).toBe("16/11/26");
  });
  it("extracts unique fields in order", () => {
    expect(extractFields("Hi {name}, {date}. Bye {name} {order id}")).toEqual(["name", "date", "order id"]);
  });
  it("blank fields exclude auto-filled", () => {
    expect(blankFields("{name} {date} {time} {tomorrow} {company}")).toEqual(["name", "company"]);
  });
  it("fills auto and custom values", () => {
    expect(fillTemplate("Hi {name} on {date} at {time}, next {tomorrow}", { name: "Ahmad" }, now)).toBe(
      "Hi Ahmad on 16 Nov 2026 at 09:05, next 17 Nov 2026",
    );
  });
  it("keeps unfilled placeholders", () => {
    expect(fillTemplate("Dear {name}", {}, now)).toBe("Dear {name}");
  });
  it("tomorrow rolls over month end", () => {
    expect(fillTemplate("{tomorrow}", {}, new Date(2026, 10, 30))).toBe("1 Dec 2026");
  });
  it("ignores braces that are not placeholders", () => {
    expect(fillTemplate("{ } {1} {}", {}, now)).toBe("{ } {1} {}");
  });
  it("html escapes and keeps newlines", () => {
    expect(toHtml("a<b\nc")).toContain("a&lt;b<br>c");
  });
});
