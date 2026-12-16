import { describe, expect, it } from "vitest";
import { renderMarkdown } from "./markdown";

// Ported from OfficeKit 1.0 (src/lib/markdown.test.ts), plus a few extra cases.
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
  it("task lists and quotes", () => {
    const h = renderMarkdown("- [ ] todo\n- [x] done\n\n> quoted");
    expect(h).toContain("☐ todo");
    expect(h).toContain("☑ done");
    expect(h).toContain("<blockquote>quoted</blockquote>");
  });
  it("an unclosed code block is closed", () => {
    expect(renderMarkdown("```\ncode")).toMatch(/<\/pre>$/);
  });
  it("html inside code and links stays escaped", () => {
    expect(renderMarkdown("`<b>`")).toContain("<code>&lt;b&gt;</code>");
    const h = renderMarkdown('[x](" onmouseover="alert(1))');
    // the quote can't end the title attribute, so no extra attribute appears
    expect(h).toMatch(/^<p><span class="link" title="[^"]*">x<\/span>\)<\/p>$/);
  });
});
