<script lang="ts">
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Plus from "lucide-svelte/icons/plus";
  import Copy from "lucide-svelte/icons/copy";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Download from "lucide-svelte/icons/download";
  import Upload from "lucide-svelte/icons/upload";
  import { api } from "../lib/ipc";
  import { db, saveTemplates, newId, type Template } from "../lib/data.svelte";
  import { ask, toast, fail, flushers } from "../lib/ui.svelte";
  import { blankFields, fillTemplate } from "../lib/templateEngine";
  import { fuzzy, highlight } from "../lib/util";

  let query = $state("");
  let cat = $state("");
  let selId = $state<string | null>(null);
  let draft = $state<Template | null>(null);
  let dirty = $state(false);
  let bodyEl: HTMLTextAreaElement | undefined = $state();
  let titleEl: HTMLInputElement | undefined = $state();

  const categories = $derived([...new Set(db.templates.map((t) => t.category).filter(Boolean))].sort());
  const list = $derived.by(() => {
    const r = db.templates
      .filter((t) => !cat || t.category === cat)
      .map((t) => ({ t, s: fuzzy(query, `${t.title} ${t.category} ${t.keyword} ${t.body}`) }))
      .filter((x) => x.s >= 0);
    r.sort((a, b) => b.s - a.s || b.t.used - a.t.used || a.t.title.localeCompare(b.t.title));
    return r.map((x) => x.t);
  });
  const preview = $derived(draft ? fillTemplate(draft.body, {}, new Date(), db.settings.dateFormat) : "");
  const unfilled = $derived(draft ? blankFields(draft.body) : []);

  async function commit() {
    if (!draft || !dirty) return;
    const d = $state.snapshot(draft);
    if (!d.title.trim()) d.title = "Untitled template";
    const i = db.templates.findIndex((t) => t.id === d.id);
    if (i >= 0) db.templates[i] = d; else db.templates.push(d);
    dirty = false;
    await saveTemplates();
  }
  async function select(id: string | null) {
    await commit();
    selId = id;
    const t = db.templates.find((x) => x.id === id);
    draft = t ? { ...t } : null;
    dirty = false;
  }
  async function create() {
    await commit();
    const t: Template = { id: newId(), title: "", category: cat, body: "", keyword: "", used: 0, lastUsed: 0 };
    selId = t.id; draft = t; dirty = true;
    setTimeout(() => titleEl?.focus(), 30);
  }
  async function duplicate() {
    if (!draft) return;
    await commit();
    const t: Template = { ...$state.snapshot(draft), id: newId(), title: draft.title + " (copy)", keyword: "", used: 0, lastUsed: 0 };
    db.templates.push(t);
    await saveTemplates();
    await select(t.id);
  }
  async function remove() {
    if (!draft) return;
    const t = $state.snapshot(draft);
    if (!(await ask(`Delete “${t.title || "Untitled template"}”?`))) return;
    db.templates = db.templates.filter((x) => x.id !== t.id);
    await saveTemplates();
    selId = null; draft = null; dirty = false;
    toast("Template deleted.", { action: { label: "Undo", run: async () => { db.templates.push(t); await saveTemplates(); await select(t.id); } } });
  }
  function insert(ph: string) {
    if (!draft || !bodyEl) return;
    const s = bodyEl.selectionStart, e = bodyEl.selectionEnd;
    draft.body = draft.body.slice(0, s) + ph + draft.body.slice(e);
    dirty = true;
    setTimeout(() => { bodyEl?.focus(); bodyEl?.setSelectionRange(s + ph.length, s + ph.length); }, 0);
  }
  async function copyTest() {
    if (!draft) return;
    await api.copy(preview);
    toast("Copied the preview.");
  }

  async function exportJson() {
    try {
      await commit();
      const p = await save({ defaultPath: "OfficeKit-templates.json", filters: [{ name: "JSON", extensions: ["json"] }] });
      if (!p) return;
      await api.writeFile(p, new TextEncoder().encode(JSON.stringify($state.snapshot(db.templates), null, 2)));
      toast(`Exported ${db.templates.length} templates.`);
    } catch (e) { fail(e); }
  }
  async function importJson() {
    try {
      const p = await open({ filters: [{ name: "JSON", extensions: ["json"] }] });
      if (typeof p !== "string") return;
      const raw = JSON.parse(new TextDecoder().decode(await api.readFile(p)));
      const arr: Partial<Template>[] = Array.isArray(raw) ? raw : raw.templates;
      if (!Array.isArray(arr)) throw new Error("That file doesn't look like a template export.");
      const have = new Set(db.templates.map((t) => t.id));
      let n = 0;
      for (const t of arr) {
        if (!t || typeof t.body !== "string") continue;
        db.templates.push({
          id: t.id && !have.has(t.id) ? t.id : newId(), title: String(t.title ?? "Imported"), category: String(t.category ?? ""),
          body: t.body, keyword: String(t.keyword ?? ""), used: 0, lastUsed: 0,
        });
        n++;
      }
      await saveTemplates();
      toast(`Imported ${n} template${n === 1 ? "" : "s"}.`);
    } catch (e) { fail(e instanceof SyntaxError ? "That file isn't valid JSON." : e); }
  }

  onMount(() => { if (db.templates.length) select(list[0]?.id ?? null); flushers.add(commit); return () => { flushers.delete(commit); commit(); }; });

  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey) { e.preventDefault(); create(); }
    if (e.ctrlKey && e.key.toLowerCase() === "s") { e.preventDefault(); commit().then(() => toast("Saved.")); }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="page-head">
    <h1>Reply templates</h1>
    <span class="muted small">Press <kbd>{db.settings.hotkeys.templates}</kbd> anywhere to use them.</span>
    <div class="right row">
      <button onclick={importJson}><Upload size={15} /> Import</button>
      <button onclick={exportJson} disabled={!db.templates.length}><Download size={15} /> Export</button>
      <button class="primary" onclick={create}><Plus size={16} /> New template <kbd>N</kbd></button>
    </div>
  </div>

  <div class="split">
    <aside class="card side">
      <input type="search" placeholder="Search templates…" bind:value={query} />
      {#if categories.length}
        <div class="row wrap">
          <button class="chip" class:on={!cat} onclick={() => (cat = "")}>All</button>
          {#each categories as c}<button class="chip" class:on={cat === c} onclick={() => (cat = cat === c ? "" : c)}>{c}</button>{/each}
        </div>
      {/if}
      <div class="scroll list">
        {#each list as t (t.id)}
          <div class="item" class:sel={selId === t.id} role="button" tabindex="0" onclick={() => select(t.id)} onkeydown={(e) => e.key === "Enter" && select(t.id)}>
            <div class="grow">
              <div class="ellipsis"><strong>{@html highlight(t.title, query)}</strong></div>
              <div class="muted small ellipsis">{[t.category || "No category", t.keyword, t.used ? `used ${t.used} times` : ""].filter(Boolean).join(", ")}</div>
            </div>
          </div>
        {:else}
          <div class="empty">
            {#if db.templates.length}<strong>No match.</strong>
            {:else}<strong>No templates yet.</strong>Press <kbd>N</kbd> to write your first reply. Use <code>{"{name}"}</code> and <code>{"{date}"}</code> as blanks.{/if}
          </div>
        {/each}
      </div>
    </aside>

    <section class="card edit">
      {#if draft}
        <div class="grid">
          <label class="field">Title<input bind:this={titleEl} type="text" bind:value={draft.title} oninput={() => (dirty = true)} /></label>
          <label class="field">Category<input type="text" list="cats" bind:value={draft.category} oninput={() => (dirty = true)} /></label>
          <label class="field">Shortcut keyword (optional)<input type="text" bind:value={draft.keyword} oninput={() => (dirty = true)} placeholder="e.g. thx" /></label>
        </div>
        <datalist id="cats">{#each categories as c}<option value={c}></option>{/each}</datalist>
        <div class="row wrap small">
          <span class="muted">Insert:</span>
          {#each ["{name}", "{company}", "{date}", "{time}", "{tomorrow}"] as ph}
            <button class="chip" onclick={() => insert(ph)}>{ph}</button>
          {/each}
          <span class="muted">or type any <code>{"{field}"}</code> of your own.</span>
        </div>
        <textarea bind:this={bodyEl} class="body" bind:value={draft.body} oninput={() => (dirty = true)} placeholder={"Hi {name},\n\nThanks for your message…"}></textarea>
        <div class="muted small">Preview{unfilled.length ? ` (you'll be asked for: ${unfilled.join(", ")})` : ""}</div>
        <pre class="preview selectable">{preview || " "}</pre>
        <div class="row">
          <button class="primary" onclick={() => commit().then(() => toast("Saved."))} disabled={!dirty}>Save</button>
          <button onclick={copyTest}><Copy size={14} /> Copy preview</button>
          <button onclick={duplicate}>Duplicate</button>
          <span class="muted small">{dirty ? "Unsaved changes (saved automatically when you leave)" : "Saved"}</span>
          <button class="danger right" onclick={remove}><Trash2 size={14} /> Delete</button>
        </div>
      {:else}
        <div class="empty"><strong>Pick a template</strong>or press <kbd>N</kbd> to create one.</div>
      {/if}
    </section>
  </div>
</div>

<style>
  .split { flex: 1; min-height: 0; display: grid; grid-template-columns: 300px 1fr; gap: 16px; }
  .side { display: flex; flex-direction: column; gap: 12px; padding: 12px; min-height: 0; }
  .edit { display: flex; flex-direction: column; gap: 12px; min-height: 0; overflow: auto; }
  .grid { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr); gap: 12px; }
  .body { min-height: 150px; flex: 1; font-size: 14.5px; }
  .preview { margin: 0; padding: 12px; background: var(--panel-2); border-radius: 8px; white-space: pre-wrap; font: inherit; max-height: 150px; overflow: auto; }
  code { background: var(--panel-2); padding: 0 4px; border-radius: 4px; }
</style>
