<script lang="ts">
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Plus from "lucide-svelte/icons/plus";
  import Mail from "lucide-svelte/icons/mail";
  import Phone from "lucide-svelte/icons/phone";
  import Copy from "lucide-svelte/icons/copy";
  import User from "lucide-svelte/icons/users";
  import Upload from "lucide-svelte/icons/upload";
  import Download from "lucide-svelte/icons/download";
  import { api } from "../lib/ipc";
  import { db, saveContacts, saveSettings, newId } from "../lib/data.svelte";
  import { ask, toast, fail, nav } from "../lib/ui.svelte";
  import { contactsToCsv, csvTemplate, importContacts, type Contact } from "../lib/csv";
  import { fuzzy, highlight } from "../lib/util";

  let query = $state("");
  let rel = $state("");
  let company = $state("");
  let editing = $state<Contact | null>(null);
  let isNew = $state(false);
  let editRels = $state(false);
  let relText = $state("");
  let nameEl: HTMLInputElement | undefined = $state();
  let searchEl: HTMLInputElement | undefined = $state();

  const blank = (): Contact => ({ id: newId(), name: "", company: "", department: "", title: "", relationship: db.settings.relationships[0] ?? "", phone: "", email: "", remark: "" });

  const companies = $derived([...new Set(db.contacts.map((c) => c.company).filter(Boolean))].sort((a, b) => a.localeCompare(b)));
  const rels = $derived([...new Set(db.contacts.map((c) => c.relationship).filter(Boolean))]);
  const list = $derived.by(() => {
    const r = db.contacts
      .filter((c) => (!rel || c.relationship === rel) && (!company || c.company === company))
      .map((c) => ({ c, s: fuzzy(query, `${c.name} ${c.company} ${c.department} ${c.title} ${c.relationship} ${c.phone} ${c.email} ${c.remark}`) }))
      .filter((x) => x.s >= 0);
    r.sort((a, b) => b.s - a.s || a.c.name.localeCompare(b.c.name));
    return r.map((x) => x.c);
  });

  function add() {
    editing = blank(); isNew = true;
    setTimeout(() => nameEl?.focus(), 30);
  }
  function edit(c: Contact) { editing = { ...c }; isNew = false; }
  async function saveEdit() {
    if (!editing) return;
    if (!editing.name.trim() && !editing.email.trim()) { toast("Add at least a name or an email.", { error: true }); return; }
    const c = $state.snapshot(editing);
    const i = db.contacts.findIndex((x) => x.id === c.id);
    if (i >= 0) db.contacts[i] = c; else db.contacts.push(c);
    await saveContacts().catch(fail);
    editing = null;
  }
  async function remove() {
    if (!editing || isNew) return;
    const c = $state.snapshot(editing);
    if (!(await ask(`Delete ${c.name || c.email}?`))) return;
    db.contacts = db.contacts.filter((x) => x.id !== c.id);
    await saveContacts().catch(fail);
    editing = null;
    toast("Contact deleted.", { action: { label: "Undo", run: async () => { db.contacts.push(c); await saveContacts(); } } });
  }

  async function copy(text: string, what: string) {
    if (!text) { toast(`No ${what} saved for this contact.`, { error: true }); return; }
    try { await api.copy(text); toast(`Copied ${what}.`); } catch (e) { fail(e); }
  }
  const card = (c: Contact) => [c.name, [c.title, c.company].filter(Boolean).join(", ")].filter(Boolean).join(", ");

  async function importCsv() {
    try {
      const p = await open({ filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (typeof p !== "string") return;
      const res = importContacts(new TextDecoder().decode(await api.readFile(p)), db.contacts);
      if (res.error) { fail(res.error); return; }
      if (!res.added.length && !res.duplicates.length) { toast("No contacts found in that file.", { error: true }); return; }
      if (res.duplicates.length) {
        const ok = await ask(`${res.added.length} new contact(s) found. ${res.duplicates.length} look like duplicates (same email, or same name) and will be skipped. Continue?`, "Import");
        if (!ok) return;
      }
      for (const c of res.added) db.contacts.push({ id: newId(), ...c, relationship: c.relationship || db.settings.relationships.at(-1) || "" });
      await saveContacts();
      toast(`Imported ${res.added.length}${res.duplicates.length ? `, skipped ${res.duplicates.length} duplicate(s)` : ""}.`);
    } catch (e) { fail(e); }
  }
  async function exportCsv() {
    try {
      const p = await save({ defaultPath: "OfficeKit-contacts.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (p) { await api.writeFile(p, new TextEncoder().encode(contactsToCsv(db.contacts))); toast("Exported."); }
    } catch (e) { fail(e); }
  }
  async function saveTemplateCsv() {
    try {
      const p = await save({ defaultPath: "OfficeKit-contacts-template.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (p) { await api.writeFile(p, new TextEncoder().encode(csvTemplate())); toast("Template saved. Fill it in Excel, then Import."); }
    } catch (e) { fail(e); }
  }
  async function saveRels() {
    const items = [...new Set(relText.split(/\r?\n/).map((s) => s.trim()).filter(Boolean))];
    if (!items.length) { toast("Keep at least one option.", { error: true }); return; }
    db.settings.relationships = items;
    await saveSettings();
    editRels = false;
  }

  onMount(() => {
    if (nav.params.id === "new") add();
    else searchEl?.focus();
  });
  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey) { e.preventDefault(); add(); }
    if (e.key === "Escape" && editing) { editing = null; }
    if (e.ctrlKey && e.key.toLowerCase() === "s" && editing) { e.preventDefault(); saveEdit(); }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="page-head">
    <h1>Contacts</h1><span class="badge">{db.contacts.length}</span>
    <div class="right row">
      <button onclick={importCsv}><Upload size={15} /> Import CSV</button>
      <button onclick={exportCsv} disabled={!db.contacts.length}><Download size={15} /> Export</button>
      <button class="ghost" onclick={saveTemplateCsv} title="A blank CSV with the right columns to fill in Excel">Get CSV template</button>
      <button class="primary" onclick={add}><Plus size={16} /> New contact <kbd>N</kbd></button>
    </div>
  </div>

  <input bind:this={searchEl} type="search" placeholder="Search name, company, phone, email, remarks…" bind:value={query} />
  {#if rels.length > 1 || companies.length > 1}
    <div class="row wrap">
      {#each rels as r}<button class="chip" class:on={rel === r} onclick={() => (rel = rel === r ? "" : r)}>{r}</button>{/each}
      {#if companies.length > 1}
        <select style="width:auto" bind:value={company}>
          <option value="">All companies</option>
          {#each companies as c}<option value={c}>{c}</option>{/each}
        </select>
      {/if}
    </div>
  {/if}

  <div class="body" class:two={!!editing}>
    <div class="scroll card listbox">
      {#each list as c (c.id)}
        <div class="item" class:sel={editing?.id === c.id} role="button" tabindex="0" onclick={() => edit(c)} onkeydown={(e) => e.key === "Enter" && edit(c)}>
          <div class="grow">
            <div class="row"><strong>{@html highlight(c.name || c.email, query)}</strong>{#if c.relationship}<span class="badge">{c.relationship}</span>{/if}</div>
            <div class="muted small ellipsis">{[c.title, c.company, c.department].filter(Boolean).join(", ")}</div>
            <div class="muted small ellipsis">{[c.email, c.phone].filter(Boolean).join(", ")}</div>
          </div>
          <div class="row acts">
            <button class="icon ghost" title="Copy email" onclick={(e) => { e.stopPropagation(); copy(c.email, "email"); }}><Copy size={15} /></button>
            <button class="icon ghost" title="Copy phone" onclick={(e) => { e.stopPropagation(); copy(c.phone, "phone number"); }}><Phone size={15} /></button>
            <button class="icon ghost" title="Copy “name, title, company”" onclick={(e) => { e.stopPropagation(); copy(card(c), "name & title"); }}><User size={15} /></button>
            <button class="icon ghost" title="Write an email" disabled={!c.email} onclick={(e) => { e.stopPropagation(); api.mailto(c.email).catch(fail); }}><Mail size={15} /></button>
          </div>
        </div>
      {:else}
        <div class="empty">
          {#if db.contacts.length}<strong>No contacts match.</strong>Try fewer words, or clear the filters.
          {:else}<strong>No contacts yet</strong>Press <kbd>N</kbd> to add one, or import a CSV from Excel.{/if}
        </div>
      {/each}
    </div>

    {#if editing}
      <aside class="card panel scroll">
        <h2>{isNew ? "New contact" : "Edit contact"}</h2>
        <label class="field">Name<input bind:this={nameEl} type="text" bind:value={editing.name} /></label>
        <div class="two-col">
          <label class="field">Company<input type="text" list="companies" bind:value={editing.company} /></label>
          <label class="field">Department<input type="text" bind:value={editing.department} /></label>
        </div>
        <datalist id="companies">{#each companies as c}<option value={c}></option>{/each}</datalist>
        <label class="field">Job title<input type="text" bind:value={editing.title} /></label>
        <label class="field">Relationship
          <div class="row">
            <select bind:value={editing.relationship}>
              {#if editing.relationship && !db.settings.relationships.includes(editing.relationship)}<option>{editing.relationship}</option>{/if}
              {#each db.settings.relationships as r}<option>{r}</option>{/each}
            </select>
            <button class="ghost" onclick={() => { editRels = !editRels; relText = db.settings.relationships.join("\n"); }}>Edit list</button>
          </div>
        </label>
        {#if editRels}
          <div class="col rels">
            <span class="muted small">One option per line.</span>
            <textarea rows="6" bind:value={relText}></textarea>
            <div class="row"><button class="primary" onclick={saveRels}>Save options</button><button onclick={() => (editRels = false)}>Cancel</button></div>
          </div>
        {/if}
        <div class="two-col">
          <label class="field">Phone<input type="text" bind:value={editing.phone} /></label>
          <label class="field">Email<input type="text" bind:value={editing.email} /></label>
        </div>
        <label class="field">Remark<textarea rows="5" bind:value={editing.remark}></textarea></label>
        <div class="row">
          <button class="primary" onclick={saveEdit}>Save</button>
          <button onclick={() => (editing = null)}>Cancel</button>
          {#if !isNew}<button class="danger right" onclick={remove}>Delete</button>{/if}
        </div>
      </aside>
    {/if}
  </div>
</div>

<style>
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--s-4); }
  .body.two { grid-template-columns: minmax(0, 1fr) 360px; }
  .listbox { padding: 8px; }
  .panel { display: flex; flex-direction: column; gap: 12px; }
  .two-col { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: var(--s-3); }
  .acts { opacity: 0.35; }
  .item:hover .acts, .item.sel .acts { opacity: 1; }
  .rels { padding: var(--s-3); background: var(--panel-2); border-radius: var(--radius-sm); }
  .rels { padding: var(--s-3); background: var(--panel-2); border-radius: var(--radius-sm); }
</style>
