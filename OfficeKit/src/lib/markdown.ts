// Tiny, safe Markdown -> HTML (headings, emphasis, code, lists, quotes, rules). Everything is escaped first.
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

function inline(s: string): string {
  return esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^*])\*([^*\s][^*]*)\*/g, "$1<em>$2</em>")
    .replace(/~~([^~]+)~~/g, "<del>$1</del>")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<span class="link" title="$2">$1</span>');
}

export function renderMarkdown(src: string): string {
  const out: string[] = [];
  let list: "ul" | "ol" | null = null;
  let code = false;
  let para: string[] = [];
  const flushPara = () => { if (para.length) { out.push(`<p>${para.join("<br>")}</p>`); para = []; } };
  const closeList = () => { if (list) { out.push(`</${list}>`); list = null; } };
  for (const raw of src.split(/\r?\n/)) {
    if (raw.trim().startsWith("```")) {
      flushPara(); closeList();
      out.push(code ? "</pre>" : "<pre>");
      code = !code;
      continue;
    }
    if (code) { out.push(esc(raw) + "\n"); continue; }
    let m: RegExpMatchArray | null;
    if (!raw.trim()) { flushPara(); closeList(); continue; }
    if ((m = raw.match(/^(#{1,6})\s+(.*)$/))) { flushPara(); closeList(); out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`); continue; }
    if (/^\s*([-*_])\1{2,}\s*$/.test(raw)) { flushPara(); closeList(); out.push("<hr>"); continue; }
    if ((m = raw.match(/^\s*[-*+]\s+(.*)$/))) {
      flushPara();
      if (list !== "ul") { closeList(); out.push("<ul>"); list = "ul"; }
      const task = m[1].match(/^\[( |x)\]\s+(.*)$/i);
      out.push(task ? `<li>${task[1] === " " ? "☐" : "☑"} ${inline(task[2])}</li>` : `<li>${inline(m[1])}</li>`);
      continue;
    }
    if ((m = raw.match(/^\s*\d+[.)]\s+(.*)$/))) {
      flushPara();
      if (list !== "ol") { closeList(); out.push("<ol>"); list = "ol"; }
      out.push(`<li>${inline(m[1])}</li>`);
      continue;
    }
    if ((m = raw.match(/^>\s?(.*)$/))) { flushPara(); closeList(); out.push(`<blockquote>${inline(m[1])}</blockquote>`); continue; }
    closeList();
    para.push(inline(raw));
  }
  flushPara(); closeList();
  if (code) out.push("</pre>");
  return out.join("\n");
}
