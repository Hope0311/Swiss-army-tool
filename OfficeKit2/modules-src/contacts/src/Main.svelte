<script lang="ts">
  import { onMount, tick } from "svelte";
  import { contactsToCsv, csvTemplate, importContacts } from "../../_shared/csv";
  import { errMsg } from "../../_shared/data";
  import { highlight } from "../../_shared/util";
  import { actionText, blankContact, buildIndex, companies as companyList, emptyData, search, type Contact, type Data } from "./lib/model";
  import { change, copyText, load, newContactId, publishAll, relationships } from "./lib/store";

  const PAGE = 100;
  let data = $state.raw<Data>(emptyData());
  let query = $state("");
  let rel = $state("");
  let company = $state("");
  let rels = $state<string[]>([]);
  let editing = $state<Contact | null>(null);
  let isNew = $state(false);
  let confirming = $state(false);
  let shownCount = $state(PAGE);
  let loaded = $state(false);
  let message = $state<{ text: string; undo?: () => void; error?: boolean } | null>(null);
  let messageTimer: ReturnType<typeof setTimeout>;
  let nameEl: HTMLInputElement | undefined = $state();
  let searchEl: HTMLInputElement | undefined = $state();
  let importing = $state<{ added: Omit<Contact, "id">[]; duplicates: number } | null>(null);

  const index = $derived(buildIndex(data.contacts));
  const found = $derived(search(index, query, rel, company));
  const list = $derived(found.slice(0, shownCount));
  const companies = $derived(companyList(data.contacts));
  const relChoices = $derived([...new Set([...rels, ...data.contacts.map((c) => c.relationship).filter(Boolean)])]);
  $effect(() => {
    void query;
    void rel;
    void company;
    shownCount = PAGE;
  });

  function say(text: string, opts: { undo?: () => void; error?: boolean } = {}) {
    message = { text, ...opts };
    clearTimeout(messageTimer);
    messageTimer = setTimeout(() => (message = null), opts.undo ? 10000 : 3500);
  }
  const fail = (e: unknown) => say(errMsg(e), { error: true });

  function add() {
    editing = blankContact(newContactId(), rels[0] ?? "");
    isNew = true;
    confirming = false;
    setTimeout(() => nameEl?.focus(), 30);
  }
  function edit(c: Contact) {
    editing = { ...c };
    isNew = false;
    confirming = false;
  }
  async function saveEdit() {
    if (!editing) return;
    if (!editing.name.trim() && !editing.email.trim()) return say("Add at least a name or an email.", { error: true });
    const c = $state.snapshot(editing) as Contact;
    for (const k of ["name", "company", "department", "title", "phone", "email"] as const) c[k] = c[k].trim();
    try {
      data = await change((l) => (l.some((x) => x.id === c.id) ? l.map((x) => (x.id === c.id ? c : x)) : [...l, c]));
      editing = null;
      say(isNew ? "Contact added." : "Saved.");
    } catch (e) {
      fail(e);
    }
  }
  async function remove() {
    if (!editing || isNew) return;
    const c = $state.snapshot(editing) as Contact;
    confirming = false;
    try {
      data = await change((l) => l.filter((x) => x.id !== c.id));
      editing = null;
      say("Contact deleted.", { undo: () => change((l) => [...l, c]).then((d) => ((data = d), (message = null))).catch(fail) });
    } catch (e) {
      fail(e);
    }
  }

  async function copy(c: Contact, what: "email" | "phone" | "card") {
    const label = what === "card" ? "the details" : what === "email" ? "the email" : "the phone number";
    try {
      if (await copyText(actionText(c, what))) say(`Copied ${label}.`);
      else say(`No ${what === "card" ? "name" : what} saved for this contact.`, { error: true });
    } catch (e) {
      fail(e);
    }
  }
  async function mail(c: Contact) {
    if (!c.email.trim()) return say("No email saved for this contact.", { error: true });
    await ok.os.email(c.email.trim()).catch(fail);
  }

  // ---- CSV
  async function pickCsv() {
    try {
      const picked = await ok.files.pick({ filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!picked.length) return;
      const res = importContacts(await ok.files.readPicked(picked[0].handle, { as: "text" }), data.contacts);
      if (res.error) return fail(res.error);
      if (!res.added.length && !res.duplicates.length) return say("No contacts found in that file.", { error: true });
      importing = { added: res.added, duplicates: res.duplicates.length };
      if (!res.duplicates.length) await doImport();
    } catch (e) {
      fail(e);
    }
  }
  async function doImport() {
    const imp = importing;
    importing = null;
    if (!imp) return;
    const fallback = rels.at(-1) ?? "";
    const news: Contact[] = imp.added.map((c) => ({ id: newContactId(), ...c, relationship: c.relationship || fallback }));
    try {
      data = await change((l) => [...l, ...news]);
      say(`Imported ${news.length}${imp.duplicates ? `, skipped ${imp.duplicates} duplicate${imp.duplicates === 1 ? "" : "s"}` : ""}.`);
    } catch (e) {
      fail(e);
    }
  }
  async function saveCsv(defaultName: string, text: string, done: string) {
    try {
      const r = await ok.files.saveAs({ defaultName, filters: [{ name: "CSV", extensions: ["csv"] }] }, text);
      if (r.saved) say(done);
    } catch (e) {
      fail(e);
    }
  }

  async function openItem(id: string) {
    const c = data.contacts.find((x) => "c:" + x.id === id);
    if (!c) return;
    query = "";
    rel = company = "";
    edit(c);
    await tick();
    document.getElementById("c-" + c.id)?.scrollIntoView({ block: "center" });
  }

  onMount(() => {
    (async () => {
      [data, rels] = await Promise.all([load(), relationships()]);
      loaded = true;
      publishAll(data);
      ok.ready();
    })();
    const offs = [
      ok.on("contacts.changed", async () => (data = await load())),
      ok.on("settings.changed", async (p: { key: string }) => p.key === "relationships" && (rels = await relationships())),
      ok.on("command", (p: { itemId?: string }) => (p.itemId ? openItem(p.itemId) : add())),
    ];
    searchEl?.focus();
    return () => offs.forEach((f) => f());
  });

  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey) {
      e.preventDefault();
      add();
    }
    if (e.key === "Escape" && editing) editing = null;
    if (e.ctrlKey && e.key.toLowerCase() === "s" && editing) {
      e.preventDefault();
      saveEdit();
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="row wrapping">
    <h1 class="grow">Contacts <span class="muted small">{data.contacts.length}</span></h1>
    <button onclick={pickCsv}>Import CSV</button>
    <button onclick={() => saveCsv("OfficeKit-contacts.csv", contactsToCsv(data.contacts), "Exported.")} disabled={!data.contacts.length}>Export CSV</button>
    <button onclick={() => saveCsv("OfficeKit-contacts-template.csv", csvTemplate(), "Template saved. Fill it in Excel, then Import.")}>Blank CSV template</button>
    <button class="primary" onclick={add}>New contact <kbd>N</kbd></button>
  </div>

  <div class="split">
    <aside class="side">
      <input id="contact-search" bind:this={searchEl} type="search" placeholder="Search name, company, phone, email…" bind:value={query} aria-label="Search contacts" />
      <div class="row filters">
        <select bind:value={rel} aria-label="Relationship"><option value="">Any relationship</option>{#each relChoices as r}<option value={r}>{r}</option>{/each}</select>
        <select bind:value={company} aria-label="Company"><option value="">Any company</option>{#each companies as c}<option value={c}>{c}</option>{/each}</select>
      </div>
      <div class="list" role="listbox" aria-label="Contacts">
        {#each list as c (c.id)}
          <div class="item" id={"c-" + c.id} class:selected={editing?.id === c.id} role="option" aria-selected={editing?.id === c.id} tabindex="0" onclick={() => edit(c)} onkeydown={(e) => e.key === "Enter" && edit(c)}>
            <div class="grow">
              <div class="ellipsis name">{@html highlight(c.name || c.email, query)}</div>
              <div class="muted small ellipsis">{[c.title, c.company].filter(Boolean).join(", ") || c.email}</div>
            </div>
            {#if c.relationship}<span class="badge">{c.relationship}</span>{/if}
          </div>
        {:else}
          <div class="empty">
            {#if !loaded}Loading…
            {:else if data.contacts.length}<strong>Nobody matches.</strong>
            {:else}<strong>No contacts yet.</strong>Press <kbd>N</kbd> to add one, or import a CSV file.{/if}
          </div>
        {/each}
        {#if found.length > shownCount}<button class="ghost" onclick={() => (shownCount += 300)}>Show {Math.min(300, found.length - shownCount)} more ({found.length - shownCount} left)</button>{/if}
      </div>
    </aside>

    <section class="detail scroll">
      {#if editing}
        <div class="grid">
          <label class="col small">Name<input bind:this={nameEl} type="text" bind:value={editing.name} /></label>
          <label class="col small">Company<input type="text" list="company-list" bind:value={editing.company} /></label>
          <label class="col small">Department<input type="text" bind:value={editing.department} /></label>
          <label class="col small">Job title<input type="text" bind:value={editing.title} /></label>
          <label class="col small">Relationship<input type="text" list="rel-list" bind:value={editing.relationship} /></label>
          <label class="col small">Phone<input type="text" bind:value={editing.phone} /></label>
          <label class="col small wide">Email<input type="email" bind:value={editing.email} /></label>
          <label class="col small wide">Remark<textarea rows="3" bind:value={editing.remark}></textarea></label>
        </div>
        <datalist id="company-list">{#each companies as c}<option value={c}></option>{/each}</datalist>
        <datalist id="rel-list">{#each relChoices as r}<option value={r}></option>{/each}</datalist>
        <div class="row wrapping">
          <button onclick={() => editing && copy(editing, "email")}>Copy email</button>
          <button onclick={() => editing && copy(editing, "phone")}>Copy phone</button>
          <button onclick={() => editing && copy(editing, "card")}>Copy name, title, company</button>
          <button onclick={() => editing && mail(editing)}>Start an email</button>
        </div>
        <div class="row wrapping">
          <button class="primary" onclick={saveEdit}>{isNew ? "Add contact" : "Save"} <kbd>Ctrl+S</kbd></button>
          <button onclick={() => (editing = null)}>Cancel</button>
          {#if !isNew}
            {#if confirming}
              <span class="right row"><span>Delete this contact?</span><button class="danger" onclick={remove}>Delete</button><button onclick={() => (confirming = false)}>Keep</button></span>
            {:else}
              <button class="danger right" onclick={() => (confirming = true)}>Delete</button>
            {/if}
          {/if}
        </div>
      {:else}
        <div class="empty"><strong>Pick a contact</strong>or press <kbd>N</kbd> to add one. Press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> anywhere to find one fast.</div>
      {/if}
    </section>
  </div>

  {#if importing}
    <div class="veil">
      <div class="card dialog" role="dialog" aria-label="Import">
        <p>{importing.added.length} new contact{importing.added.length === 1 ? "" : "s"} found. {importing.duplicates} look like duplicates (same email, or same name when there is no email) and will be skipped.</p>
        <div class="row"><button class="right" onclick={() => (importing = null)}>Cancel</button><button class="primary" onclick={doImport}>Import</button></div>
      </div>
    </div>
  {/if}

  {#if message}
    <div class="toast" class:bad={message.error} role="status">
      <span>{message.text}</span>
      {#if message.undo}<button class="ghost" onclick={() => message?.undo?.()}>Undo</button>{/if}
    </div>
  {/if}
</div>

<style>
  .wrapping {
    flex-wrap: wrap;
  }
  .split {
    grid-template-columns: minmax(250px, 330px) 1fr;
  }
  .filters select {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-weight: 600;
  }
  .detail {
    gap: var(--ok-s3);
    padding: var(--ok-s3);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--ok-s3);
  }
  .wide {
    grid-column: 1 / -1;
  }
  .veil {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.35);
    display: grid;
    place-items: center;
    z-index: 20;
  }
  .dialog {
    max-width: 420px;
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: 16px;
    transform: translateX(-50%);
    background: var(--ok-text);
    color: var(--ok-bg);
    border-radius: var(--ok-radius-lg);
    padding: 8px 14px;
    display: flex;
    align-items: center;
    gap: var(--ok-s3);
    z-index: 30;
  }
  .toast.bad {
    background: var(--ok-danger);
    color: #fff;
  }
  .toast button {
    color: inherit;
    font-weight: 600;
  }
</style>
