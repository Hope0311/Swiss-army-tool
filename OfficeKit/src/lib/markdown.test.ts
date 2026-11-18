import { describe, expect, it } from "vitest";
import { renderMarkdown } from "./markdown";

describe("renderMarkdown", () => {
  it("escapes html", () => {
    expect(renderMarkdown("<script>x</script>")).not.toContain("<script>");
  });
  it("headings, emphasis and lists", () => {
    const h = renderMarkdown("# Title\n\nsome **bold** and *it*\n\n- a\n- b\n\n1. one");
    expect(h).toContain("<h1>Title</h1>");
    expect(h).toContain("<strong>bold</strong>");
    expect(h).toContain("<em>it</em>");
    expect(h).toContain("<ul>\n<li>a</li>\n<li>b</li>\n</ul>");
    expect(h).toContain("<ol>");
  });
  it("code blocks keep content literal", () => {
    expect(renderMarkdown("```\n**x**\n```")).toContain("**x**");
  });
  it("links are not clickable", () => {
    expect(renderMarkdown("[a](http://x)")).not.toContain("<a ");
  });
});
