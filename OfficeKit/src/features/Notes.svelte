<script lang="ts">
  import { onMount, tick } from "svelte";
  import Plus from "lucide-svelte/icons/plus";
  import Pin from "lucide-svelte/icons/pin";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Eye from "lucide-svelte/icons/eye";
  import Undo2 from "lucide-svelte/icons/undo-2";
  import { api } from "../lib/ipc";
  import { db, saveNotesMeta, reloadNotes } from "../lib/data.svelte";
  import { nav, toast, fail, flushers } from "../lib/ui.svelte";
  import { fuzzy, highlight, noteTitle, fmtWhen } from "../lib/util";
  import { renderMarkdown } from "../lib/markdown";

  let query = $state("");
  let showTrash = $state(false);
  let selected = $state<string | null>(null); // file name, null = new unsaved note
  let text = $state("");
  let preview = $state(false);
  let saved = $state(true);
  let composing = $state(false); // a brand-new note that has no file yet
  let editor: HTMLTextAreaElement | undefined = $state();
  let searchEl: HTMLInputElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let busy = false;

  const pinned = $derived(new Set(db.notesMeta.pinned));
  const list = $derived.by(() => {
    const base = db.notes.filter((n) => n.trashed === showTrash);
    const scored = base
      .map((n) => ({ n, s: query.trim() ? fuzzy(query, n.content) : 0 }))
      .filter((x) => x.s >= 0);
    scored.sort((a, b) => Number(pinned.has(b.n.file)) - Number(pinned.has(a.n.file)) || b.n.mtime - a.n.mtime);
    return scored.map((x) => x.n);
  });
  const current = $derived(db.notes.find((n) => n.file === selected));

  async function flush() {
    clearTimeout(timer);
    if (saved || busy) return;
    busy = true;
    try {
      const f = await api.noteWrite(selected, text);
      if (f) selected = f;
      saved = true;
    } catch (e) { fail(e); } finally { busy = false; }
  }
  function onInput() {
    saved = false;
    clearTimeout(timer);
    timer = setTimeout(flush, 600);
  }
  async function open(file: string | null) {
    await flush();
    selected = file;
    composing = file === null;
    text = file ? (db.notes.find((n) => n.file === file)?.content ?? "") : "";
    saved = true;
    preview = false;
    await tick();
    if (!file) editor?.focus();
  }
  async function newNote() {
    showTrash = false;
    await open(null);
    editor?.focus();
  }
  async function togglePin(file: string) {
    const p = db.notesMeta.pinned;
    db.notesMeta.pinned = p.includes(file) ? p.filter((f) => f !== file) : [...p, file];
    await saveNotesMeta();
  }
  async function trash(file: string) {
    await flush();
    try {
      await api.noteTrash(file, true);
      await reloadNotes();
      if (selected === file) { selected = null; text = ""; }
      toast("Note moved to the trash.", { action: { label: "Undo", run: () => restore(file) } });
    } catch (e) { fail(e); }
  }
  async function restore(file: string) {
    try { await api.noteTrash(file, false); await reloadNotes(); toast("Note restored."); } catch (e) { fail(e); }
  }

  onMount(() => {
    const id = nav.params.id as string | undefined;
    if (id) open(id); else if (list.length) open(list[0].file);
    flushers.add(flush);
    return () => { flushers.delete(flush); flush(); };
  });

  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey && !e.altKey) { e.preventDefault(); newNote(); }
    if (e.ctrlKey && e.key.toLowerCase() === "f") { e.preventDefault(); searchEl?.focus(); }
    if (e.ctrlKey && e.key.toLowerCase() === "s") { e.preventDefault(); flush(); }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="page-head">
    <h1>Notes</h1>
    <span class="badge">{db.notes.filter((n) => !n.trashed).length}</span>
    <div class="right row">
      <button class="chip" class:on={showTrash} onclick={() => (showTrash = !showTrash)}><Trash2 size={14} /> Trash ({db.notes.filter((n) => n.trashed).length})</button>
      <button class="primary" onclick={newNote}><Plus size={16} /> New note <kbd>N</kbd></button>
    </div>
  </div>

  <div class="split">
    <aside class="card side">
      <input bind:this={searchEl} type="search" placeholder="Search all notes…  (Ctrl+F)" bind:value={query} />
      <div class="scroll list">
        {#each list as n (n.file)}
          <div class="item" class:sel={selected === n.file} role="button" tabindex="0"
            onclick={() => open(n.file)} onkeydown={(e) => e.key === "Enter" && open(n.file)}>
            <div class="grow">
              <div class="row"><strong class="ellipsis">{@html highlight(noteTitle(n.content), query)}</strong>{#if pinned.has(n.file)}<Pin size={12} />{/if}</div>
              <div class="muted small ellipsis">{fmtWhen(n.mtime)}, {n.content.replace(/\s+/g, " ").slice(0, 60)}</div>
            </div>
            {#if showTrash}
              <button class="icon ghost" title="Restore" onclick={(e) => { e.stopPropagation(); restore(n.file); }}><Undo2 size={15} /></button>
            {/if}
          </div>
        {:else}
          <div class="empty">
            {#if query}<strong>No notes match “{query}”.</strong>Try fewer words.
            {:else if showTrash}<strong>Trash is empty.</strong>
            {:else}<strong>No notes yet.</strong>Press <kbd>N</kbd> to write one, or use <kbd>Ctrl+Alt+N</kbd> from anywhere.{/if}
          </div>
        {/each}
      </div>
    </aside>

    <section class="card editor">
      {#if selected === null && !composing && !list.length}
        <div class="empty"><strong>Nothing selected.</strong>Press <kbd>N</kbd> to start a note.</div>
      {:else}
        <div class="row">
          <span class="muted small">{saved ? "Saved" : "Saving…"}{current ? `, ${fmtWhen(current.mtime)}` : ""}</span>
          <div class="right row">
            <button class="chip" class:on={preview} onclick={() => (preview = !preview)}><Eye size={14} /> Preview</button>
            {#if selected}
              <button class="icon ghost" title={pinned.has(selected) ? "Unpin" : "Pin to Home"} onclick={() => selected && togglePin(selected)}><Pin size={16} fill={pinned.has(selected) ? "currentColor" : "none"} /></button>
              {#if !current?.trashed}<button class="icon ghost danger" title="Move to trash" onclick={() => selected && trash(selected)}><Trash2 size={16} /></button>{/if}
            {/if}
          </div>
        </div>
        {#if preview}
          <div class="scroll md selectable">{@html renderMarkdown(text)}</div>
        {:else}
          <textarea bind:this={editor} bind:value={text} oninput={onInput} readonly={current?.trashed}
            placeholder="Start typing… the first line becomes the title. Markdown works."></textarea>
        {/if}
      {/if}
    </section>
  </div>
</div>

<style>
  .split { flex: 1; min-height: 0; display: grid; grid-template-columns: 300px 1fr; gap: var(--s-4); }
  .side { display: flex; flex-direction: column; gap: 12px; padding: 12px; min-height: 0; }
  .editor { display: flex; flex-direction: column; gap: 8px; min-height: 0; padding: 12px; }
  textarea { flex: 1; resize: none; border: none; box-shadow: none !important; background: transparent; font-size: 15px; padding: 4px; }
  .md { flex: 1; padding: 4px 8px; line-height: 1.6; }
  .md :global(h1), .md :global(h2), .md :global(h3) { margin: 16px 0 8px; }
  .md :global(code), .md :global(pre) { background: var(--panel-2); border-radius: 5px; padding: 1px 4px; }
  .md :global(pre) { padding: 12px; overflow: auto; }
  .md :global(blockquote) { margin: 8px 0; padding-left: 12px; border-left: 3px solid var(--border); color: var(--muted); }
  .md :global(.link) { color: var(--accent); text-decoration: underline; }
</style>
