<script lang="ts">
  import { api, baseName, msg, type IndexedFile } from "../../lib/ipc";
  import { db, saveTemplates, type Template } from "../../lib/data.svelte";
  import { blankFields, fillTemplate, toHtml } from "../../lib/templateEngine";
  import { parseReminder, describeDue } from "../../lib/reminderParser";
  import { autofocus, fuzzy, highlight, noteTitle } from "../../lib/util";
  import { isOn } from "../../lib/modules";
  import TemplateFill from "./TemplateFill.svelte";

  type Mod = "none" | "ctrl" | "shift" | "alt";
  interface Item {
    key: string; group: string; title: string; sub?: string; hint?: string;
    /** Return a message to flash, "" to just close, or false to stay open. */
    run: (m: Mod) => Promise<string | false | void> | string | false | void;
  }

  function takePrefill(): string {
    try { const v = localStorage.getItem("palette-prefill") ?? ""; localStorage.removeItem("palette-prefill"); return v; } catch { return ""; }
  }
  let q = $state(takePrefill());
  let sel = $state(0);
  let flash = $state("");
  let filling = $state<Template | null>(null);
  let fileHits = $state<IndexedFile[]>([]);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const text = q.trim();
    clearTimeout(timer);
    if (text.length < 2) { fileHits = []; return; }
    timer = setTimeout(async () => {
      try { fileHits = await api.searchFiles(text, 8); } catch { fileHits = []; }
    }, 90);
  });

  const mainRoute = (route: string, msgText = "") => async () => { await api.showMain(route); api.hidePopup(); return msgText || ""; };

  const COMMANDS: { title: string; mod?: string; words: string; run: () => Promise<string | false | void> | string | false | void }[] = [
    { title: "New reminder", mod: "reminders", words: "reminder remind alarm", run: () => { api.showPopup("qreminder"); return false; } },
    { title: "Quick note", mod: "notes", words: "note capture write", run: () => { api.showPopup("quicknote"); return false; } },
    { title: "Reply templates", mod: "templates", words: "template reply paste", run: () => { api.showPopup("templates"); return false; } },
    { title: "Timers", mod: "reminders", words: "timer stopwatch countdown", run: mainRoute("reminders") },
    { title: "Merge PDFs", mod: "pdf.merge", words: "pdf merge combine join", run: mainRoute("pdf#merge") },
    { title: "Organise PDF pages", mod: "pdf.organise", words: "pdf pages reorder rotate delete organise organize", run: mainRoute("pdf#organise") },
    { title: "Split or extract PDF pages", mod: "pdf.split", words: "pdf split extract pages", run: mainRoute("pdf#split") },
    { title: "Images to PDF", mod: "pdf.images2pdf", words: "pdf images jpg png convert", run: mainRoute("pdf#images2pdf") },
    { title: "PDF to images", mod: "pdf.pdf2images", words: "pdf export png jpg pages", run: mainRoute("pdf#pdf2images") },
    { title: "Reduce PDF size", mod: "pdf.reduce", words: "pdf compress smaller shrink", run: mainRoute("pdf#reduce") },
    { title: "Convert images", mod: "images", words: "image convert resize heic jpg png webp", run: mainRoute("images") },
    { title: "Tidy a folder", mod: "files", words: "tidy downloads sort organise folder", run: mainRoute("files#tidy") },
    { title: "Bulk rename files", mod: "files", words: "rename files bulk batch", run: mainRoute("files#rename") },
    { title: "Add contact", mod: "contacts", words: "contact new person", run: mainRoute("contacts#new") },
    { title: "Contacts", mod: "contacts", words: "contacts people address book", run: mainRoute("contacts") },
    { title: "Notes", mod: "notes", words: "notes", run: mainRoute("notes") },
    { title: "Templates", mod: "templates", words: "templates manage", run: mainRoute("templates") },
    { title: "Settings", words: "settings preferences options hotkeys theme", run: mainRoute("settings") },
    { title: "Home", words: "home today", run: mainRoute("home") },
    { title: "PDF to Excel", mod: "pdf.pdf2excel", words: "pdf excel xlsx spreadsheet table convert", run: mainRoute("pdf#pdf2excel") },
    { title: "Back up my data now", words: "backup save copy", run: async () => `Backup saved (${await api.backupNow()})` },
  ];

  const items = $derived.by<Item[]>(() => {
    const text = q.trim();
    const out: Item[] = [];

    // Typed shortcuts
    let m: RegExpMatchArray | null;
    if ((m = text.match(/^(?:t|timer)\s+(\d+(?:\.\d+)?)\s*(s|sec|secs|m|min|mins|h|hr|hrs)?\b\s*(.*)$/i))) {
      const n = Number(m[1]);
      const u = (m[2] ?? "m").toLowerCase();
      const minutes = u.startsWith("s") ? n / 60 : u.startsWith("h") ? n * 60 : n;
      const label = m[3].trim();
      const nice = u.startsWith("s") ? `${n} second` : u.startsWith("h") ? `${n} hour` : `${n} minute`;
      out.push({ key: "do-timer", group: "Do it", title: `Start a ${nice} timer${label ? ` — ${label}` : ""}`, hint: "Enter",
        run: async () => { await api.createTimer(label, minutes); return "Timer started"; } });
    }
    if ((m = text.match(/^(?:r|remind)\s+(.+)$/i))) {
      const p = parseReminder(m[1], new Date());
      if (p.due && p.text) {
        const due = p.due;
        out.push({ key: "do-rem", group: "Do it", title: `Remind me: ${p.text}`, sub: describeDue(due), hint: "Enter",
          run: async () => { await api.saveReminder({ text: p.text, due: due.getTime(), repeat: "none" }); return `Reminder set for ${describeDue(due)}`; } });
      }
    }
    if ((m = text.match(/^(?:n|note)\s+(.+)$/is))) {
      const body = m[1];
      out.push({ key: "do-note", group: "Do it", title: `Save note: ${body.slice(0, 50)}`, hint: "Enter",
        run: async () => { await api.noteWrite(null, body); return "Note saved"; } });
    }

    const topN = (arr: { s: number; item: Item }[], n: number) =>
      arr.filter((x) => x.s >= 0).sort((a, b) => b.s - a.s).slice(0, n).map((x) => x.item);

    // Commands
    const off = db.settings.disabledModules;
    out.push(...topN(COMMANDS.filter((c) => !c.mod || isOn(off, c.mod)).map((c) => ({
      s: text ? fuzzy(text, `${c.title} ${c.words}`) : 1,
      item: { key: "cmd-" + c.title, group: "Commands", title: c.title, run: c.run } as Item,
    })), text ? 5 : 8));

    // Contacts
    out.push(...topN((isOn(off, "contacts") ? db.contacts : []).map((c) => {
      const copy = async (what: string, value: string) => { await api.copy(value); return `Copied ${what}`; };
      return {
        s: text ? fuzzy(text, `${c.name} ${c.company} ${c.department} ${c.title} ${c.relationship} ${c.phone} ${c.email} ${c.remark}`) : -1,
        item: {
          key: "c-" + c.id, group: "Contacts", title: c.name || c.email,
          sub: [c.title, c.company, c.email, c.phone].filter(Boolean).join(" · "),
          hint: "Enter copy email · Ctrl+Enter copy phone · Shift+Enter write email · Alt+Enter copy name & title",
          run: async (mod) => {
            if (mod === "ctrl") return c.phone ? copy("phone", c.phone) : "No phone number saved";
            if (mod === "shift") { if (!c.email) return "No email saved"; await api.mailto(c.email); return ""; }
            if (mod === "alt") return copy("name & title", [c.name, [c.title, c.company].filter(Boolean).join(", ")].filter(Boolean).join(" — "));
            if (c.email) return copy("email", c.email);
            if (c.phone) return copy("phone", c.phone);
            return copy("name", c.name);
          },
        } as Item,
      };
    }), 5));

    // Templates
    out.push(...topN((isOn(off, "templates") ? db.templates : []).map((t) => {
      let s = text ? fuzzy(text, `${t.title} ${t.category} ${t.keyword} ${t.body}`) : -1;
      if (s >= 0 && t.keyword && t.keyword.toLowerCase() === text.toLowerCase()) s += 1000;
      return {
        s,
        item: {
          key: "t-" + t.id, group: "Templates", title: t.title, sub: t.body.replace(/\s+/g, " ").slice(0, 90),
          hint: "Enter fill & copy",
          run: async () => {
            if (blankFields(t.body).length) { filling = t; return false; }
            const body = fillTemplate(t.body, {}, new Date(), db.settings.dateFormat);
            if (db.settings.richCopy) await api.copyHtml(toHtml(body), body); else await api.copy(body);
            const rec = db.templates.find((x) => x.id === t.id);
            if (rec) { rec.used++; rec.lastUsed = Date.now(); await saveTemplates(); }
            return "Copied — paste with Ctrl+V";
          },
        } as Item,
      };
    }), 4));

    // Notes
    out.push(...topN((isOn(off, "notes") ? db.notes : []).filter((n) => !n.trashed).map((n) => ({
      s: text ? fuzzy(text, n.content) : -1,
      item: { key: "n-" + n.file, group: "Notes", title: noteTitle(n.content), sub: n.content.replace(/\s+/g, " ").slice(0, 90),
        hint: "Enter open", run: async () => { await api.showMain(`notes#${n.file}`); return ""; } } as Item,
    })), 4));

    // Pinned folders
    out.push(...topN(db.pins.folders.map((f) => ({
      s: text ? fuzzy(text, baseName(f) + " " + f) : 1,
      item: { key: "f-" + f, group: "Folders", title: baseName(f) || f, sub: f, hint: "Enter open in Explorer",
        run: async () => { await api.open(f); return ""; } } as Item,
    })), text ? 3 : 6));

    // Files in pinned folders
    for (const f of fileHits) {
      out.push({ key: "file-" + f.path, group: "Files", title: f.name, sub: f.folder,
        hint: "Enter open · Shift+Enter show in folder · Ctrl+Enter copy path",
        run: async (mod) => {
          if (mod === "shift") { await api.reveal(f.path); return ""; }
          if (mod === "ctrl") { await api.copy(f.path); return "Copied path"; }
          await api.open(f.path); return "";
        } });
    }
    // With a query, real data beats app commands; with no query, commands come first.
    const order = text
      ? ["Do it", "Contacts", "Templates", "Notes", "Folders", "Files", "Commands"]
      : ["Commands", "Folders"];
    return out.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group));
  });

  const groups = $derived.by(() => {
    const g: { name: string; list: { it: Item; idx: number }[] }[] = [];
    items.forEach((it, idx) => {
      let last = g[g.length - 1];
      if (!last || last.name !== it.group) { last = { name: it.group, list: [] }; g.push(last); }
      last.list.push({ it, idx });
    });
    return g;
  });

  $effect(() => { void q; sel = 0; });
  $effect(() => { void sel; document.querySelector(".r.sel")?.scrollIntoView({ block: "nearest" }); });

  async function run(it: Item, mod: Mod) {
    try {
      const r = await it.run(mod);
      if (r === false) return;
      if (r) { flash = r; setTimeout(() => api.hidePopup(), 600); } else api.hidePopup();
    } catch (e) { flash = msg(e); setTimeout(() => (flash = ""), 2500); }
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); api.hidePopup(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); sel = Math.min(sel + 1, items.length - 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sel = Math.max(sel - 1, 0); }
    else if (e.key === "Enter" && items[sel]) {
      e.preventDefault();
      run(items[sel], e.ctrlKey ? "ctrl" : e.shiftKey ? "shift" : e.altKey ? "alt" : "none");
    }
  }
  function done(m: string) { flash = m; setTimeout(() => api.hidePopup(), 650); }
</script>

{#if flash}
  <div class="flash">{flash}</div>
{:else if filling}
  <TemplateFill tpl={filling} ondone={done} onback={() => (filling = null)} />
{:else}
  <div class="top">
    <input use:autofocus type="text" bind:value={q} onkeydown={onkey}
      placeholder='Search contacts, templates, notes, files… or type "t 10", "r 3pm call Ahmad"' />
  </div>
  <div class="scroll body">
    {#each groups as g}
      <div class="gname muted small">{g.name}</div>
      {#each g.list as { it, idx } (it.key)}
        <div class="item r" class:sel={idx === sel} role="button" tabindex="-1"
          onmousemove={() => (sel = idx)} onclick={() => run(it, "none")} onkeydown={() => {}}>
          <div class="grow">
            <div class="ellipsis"><strong>{@html highlight(it.title, q)}</strong></div>
            {#if it.sub}<div class="muted small ellipsis">{it.sub}</div>{/if}
          </div>
        </div>
      {/each}
    {:else}
      <div class="empty"><strong>Nothing found.</strong>Try a name, a company or a file name.</div>
    {/each}
  </div>
  <div class="foot muted small ellipsis">{items[sel]?.hint ?? "↑ ↓ to move · Enter to choose · Esc to close"}</div>
{/if}

<style>
  .top { padding: 12px; border-bottom: 1px solid var(--border); }
  .body { flex: 1; padding: 4px 6px 6px; }
  .gname { padding: 8px 10px 2px; text-transform: uppercase; letter-spacing: 0.04em; font-size: 11px; }
  .foot { padding: 7px 14px; border-top: 1px solid var(--border); background: var(--panel-2); }
  .flash { margin: auto; font-size: 17px; font-weight: 600; color: var(--ok); padding: 0 20px; text-align: center; }
</style>
