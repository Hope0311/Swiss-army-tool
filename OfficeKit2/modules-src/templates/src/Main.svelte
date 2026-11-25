<script lang="ts">
  import { onMount } from "svelte";
  import { errMsg } from "../../_shared/data";
  import { fillTemplate } from "../../_shared/templateEngine";
  import { highlight } from "../../_shared/util";
  import { categories, emptyData, fieldsToFill, find, type Data, type Template } from "./lib/model";
  import { change, load, newTemplate, settings } from "./lib/store";

  let data = $state.raw<Data>(emptyData());
  let query = $state("");
  let cat = $state("");
  let selId = $state<string | null>(null);
  let draft = $state<Template | null>(null);
  let dirty = $state(false);
  let confirming = $state(false);
  let dateFormat = $state("D MMM YYYY");
  let message = $state<{ text: string; undo?: () => void; error?: boolean } | null>(null);
  let messageTimer: ReturnType<typeof setTimeout>;
  let bodyEl: HTMLTextAreaElement | undefined = $state();
  let titleEl: HTMLInputElement | undefined = $state();

  const cats = $derived(categories(data.templates));
  const list = $derived(find(data.templates, query, cat));
  const preview = $derived(draft ? fillTemplate(draft.body, {}, new Date(), dateFormat) : "");
  const unfilled = $derived(draft ? fieldsToFill(draft) : []);

  function say(text: string, opts: { undo?: () => void; error?: boolean } = {}) {
    message = { text, ...opts };
    clearTimeout(messageTimer);
    messageTimer = setTimeout(() => (message = null), opts.undo ? 10000 : 3500);
  }
  const fail = (e: unknown) => say(errMsg(e), { error: true });

  async function commit() {
    if (!draft || !dirty) return;
    const d = $state.snapshot(draft) as Template;
    if (!d.title.trim()) d.title = "Untitled template";
    dirty = false;
    data = await change((l) => (l.some((t) => t.id === d.id) ? l.map((t) => (t.id === d.id ? { ...t, ...d, used: t.used, lastUsed: t.lastUsed } : t)) : [...l, d])).catch((e) => (fail(e), data));
  }

  async function select(id: string | null) {
    await commit();
    selId = id;
    const t = data.templates.find((x) => x.id === id);
    draft = t ? { ...t } : null;
    dirty = false;
    confirming = false;
  }

  async function create() {
    await commit();
    const t = newTemplate(cat);
    selId = t.id;
    draft = t;
    dirty = true;
    setTimeout(() => titleEl?.focus(), 30);
  }

  async function duplicate() {
    if (!draft) return;
    await commit();
    const t: Template = { ...($state.snapshot(draft) as Template), id: newTemplate().id, title: draft.title + " (copy)", keyword: "", used: 0, lastUsed: 0 };
    data = await change((l) => [...l, t]).catch((e) => (fail(e), data));
    await select(t.id);
  }

  async function remove() {
    if (!draft) return;
    const t = $state.snapshot(draft) as Template;
    confirming = false;
    data = await change((l) => l.filter((x) => x.id !== t.id)).catch((e) => (fail(e), data));
    selId = null;
    draft = null;
    dirty = false;
    say("Template deleted.", { undo: () => change((l) => [...l, t]).then((d) => ((data = d), select(t.id), (message = null))).catch(fail) });
  }

  function insert(ph: string) {
    if (!draft || !bodyEl) return;
    const s = bodyEl.selectionStart;
    const e = bodyEl.selectionEnd;
    draft.body = draft.body.slice(0, s) + ph + draft.body.slice(e);
    dirty = true;
    setTimeout(() => {
      bodyEl?.focus();
      bodyEl?.setSelectionRange(s + ph.length, s + ph.length);
    }, 0);
  }

  async function copyPreview() {
    if (!draft) return;
    await ok.clipboard.writeText(preview).then(() => say("Copied the preview."), fail);
  }

  async function reload() {
    if (dirty) return;
    data = await load();
    if (selId && !data.templates.some((t) => t.id === selId)) {
      selId = null;
      draft = null;
    }
  }

  onMount(() => {
    (async () => {
      data = await load();
      dateFormat = (await settings()).dateFormat;
      if (data.templates.length) select(find(data.templates, "")[0]?.id ?? null);
      ok.ready();
    })();
    const offs = [
      ok.on("templates.changed", reload),
      ok.on("settings.changed", (p: { key: string; value: unknown }) => p.key === "dateFormat" && (dateFormat = String(p.value))),
      ok.on("command", (p: { itemId?: string }) => {
        const t = p.itemId ? data.templates.find((x) => "tpl:" + x.id === p.itemId) : null;
        if (t) select(t.id);
        else create();
      }),
    ];
    return () => {
      offs.forEach((f) => f());
      commit();
    };
  });

  // a page that is about to be hidden saves what is in the editor
  $effect(() => {
    const onHide = () => document.hidden && commit();
    document.addEventListener("visibilitychange", onHide);
    return () => document.removeEventListener("visibilitychange", onHide);
  });

  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey) {
      e.preventDefault();
      create();
    }
    if (e.ctrlKey && e.key.toLowerCase() === "s") {
      e.preventDefault();
      commit().then(() => say("Saved."));
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="row">
    <h1 class="grow">Reply templates</h1>
    <span class="muted small">Use them anywhere: <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>T</kbd></span>
    <button class="primary" onclick={create}>New template <kbd>N</kbd></button>
  </div>

  <div class="split">
    <aside class="side">
      <input type="search" placeholder="Search templates…" bind:value={query} aria-label="Search templates" />
      {#if cats.length}
        <div class="row cats">
          <button class="chip" class:on={!cat} onclick={() => (cat = "")}>All</button>
          {#each cats as c}<button class="chip" class:on={cat === c} onclick={() => (cat = cat === c ? "" : c)}>{c}</button>{/each}
        </div>
      {/if}
      <div class="list" role="listbox" aria-label="Templates">
        {#each list as t (t.id)}
          <div class="item" class:selected={selId === t.id} role="option" aria-selected={selId === t.id} tabindex="0" onclick={() => select(t.id)} onkeydown={(e) => e.key === "Enter" && select(t.id)}>
            <div class="grow">
              <div class="ellipsis title">{@html highlight(t.title, query)}</div>
              <div class="muted small ellipsis">{[t.category || "No category", t.keyword, t.used ? `used ${t.used} time${t.used === 1 ? "" : "s"}` : ""].filter(Boolean).join(" · ")}</div>
            </div>
          </div>
        {:else}
          <div class="empty">
            {#if data.templates.length}<strong>No match.</strong>
            {:else}<strong>No templates yet.</strong>Press <kbd>N</kbd> to write your first reply. Use <code>{"{name}"}</code> and <code>{"{date}"}</code> as blanks.{/if}
          </div>
        {/each}
      </div>
    </aside>

    <section class="detail scroll">
      {#if draft}
        <div class="grid">
          <label class="col small">Title<input bind:this={titleEl} type="text" bind:value={draft.title} oninput={() => (dirty = true)} /></label>
          <label class="col small">Category<input type="text" list="cats" bind:value={draft.category} oninput={() => (dirty = true)} /></label>
          <label class="col small">Shortcut keyword (optional)<input type="text" bind:value={draft.keyword} oninput={() => (dirty = true)} placeholder="e.g. thx" /></label>
        </div>
        <datalist id="cats">{#each cats as c}<option value={c}></option>{/each}</datalist>
        <div class="row small wrapping">
          <span class="muted">Insert:</span>
          {#each ["{name}", "{company}", "{date}", "{time}", "{tomorrow}"] as ph}<button class="chip" onclick={() => insert(ph)}>{ph}</button>{/each}
          <span class="muted">or type any <code>{"{field}"}</code> of your own.</span>
        </div>
        <textarea bind:this={bodyEl} class="body" bind:value={draft.body} oninput={() => (dirty = true)} placeholder={"Hi {name},\n\nThanks for your message…"}></textarea>
        <div class="muted small">Preview{unfilled.length ? ` (you'll be asked for: ${unfilled.join(", ")})` : ""}</div>
        <pre class="preview">{preview || " "}</pre>
        <div class="row wrapping">
          <button class="primary" onclick={() => commit().then(() => say("Saved."))} disabled={!dirty}>Save</button>
          <button onclick={copyPreview}>Copy preview</button>
          <button onclick={duplicate}>Duplicate</button>
          <span class="muted small">{dirty ? "Unsaved changes (saved when you leave)" : "Saved"}</span>
          {#if confirming}
            <span class="right row"><span>Delete this template?</span><button class="danger" onclick={remove}>Delete</button><button onclick={() => (confirming = false)}>Keep it</button></span>
          {:else}
            <button class="danger right" onclick={() => (confirming = true)}>Delete</button>
          {/if}
        </div>
      {:else}
        <div class="empty"><strong>Pick a template</strong>or press <kbd>N</kbd> to create one.</div>
      {/if}
    </section>
  </div>

  {#if message}
    <div class="toast" class:bad={message.error} role="status">
      <span>{message.text}</span>
      {#if message.undo}<button class="ghost" onclick={() => message?.undo?.()}>Undo</button>{/if}
    </div>
  {/if}
</div>

<style>
  .split {
    grid-template-columns: minmax(240px, 300px) 1fr;
  }
  .cats {
    flex-wrap: wrap;
  }
  .detail {
    gap: var(--ok-s3);
    padding: var(--ok-s3);
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--ok-s3);
  }
  .body {
    min-height: 150px;
    flex: 1;
    font-size: 14.5px;
  }
  .preview {
    margin: 0;
    padding: var(--ok-s3);
    background: var(--ok-panel-2);
    border-radius: var(--ok-radius-lg);
    white-space: pre-wrap;
    font: inherit;
    max-height: 150px;
    overflow: auto;
  }
  .wrapping {
    flex-wrap: wrap;
  }
  .title {
    font-weight: 600;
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
    z-index: 10;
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
