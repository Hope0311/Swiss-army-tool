<script lang="ts">
  import Icon from "../../_shared/Icon.svelte";
  import { onMount, tick } from "svelte";
  import { fuzzyLower, highlight, fmtWhen } from "./lib/util";
  import { renderMarkdown } from "./lib/markdown";
  import { dailyHeader, dailyName, makeNote, sortNotes, type Note } from "./lib/notes";
  import { appendToday, getPinned, loadAll, loadOne, publishAll, restoreNote, setPinned, trashNote, updateIndex, writeNote } from "./lib/store";
  import { announce } from "./lib/actions";

  // The list of notes is replaced as a whole when it changes ($state.raw), which keeps 1,000+ notes cheap.
  let notes = $state.raw<Note[]>([]);
  let pinned = $state<string[]>([]);
  let query = $state("");
  let showTrash = $state(false);
  let selected = $state<string | null>(null); // file name; null = a new note that has no file yet
  let text = $state("");
  let preview = $state(false);
  /** The list line under a title: the rest of the note, without the title it repeats or Markdown symbols. */
  function snip(n: { title: string; preview: string }): string {
    let p = n.preview.replace(/^#{1,6}\s*/, "");
    if (p.startsWith(n.title)) p = p.slice(n.title.length);
    return p.replace(/[#*_`>]+/g, "").replace(/\s+/g, " ").trim().slice(0, 60);
  }
  let saved = $state(true);
  let composing = $state(false);
  let loaded = $state(false);
  let message = $state("");
  let editor: HTMLTextAreaElement | undefined = $state();
  let searchEl: HTMLInputElement | undefined = $state();
  let autosaveMs = 600;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let busy = false;
  let pendingOpen: string | null = null;
  let publishTimer: ReturnType<typeof setTimeout> | undefined;

  const pinnedSet = $derived(new Set(pinned));
  const q = $derived(query.trim().toLowerCase());
  const list = $derived.by(() => {
    const base = notes.filter((n) => n.trashed === showTrash);
    const scored = q ? base.map((n) => ({ n, s: fuzzyLower(q, n.content.toLowerCase()) })).filter((x) => x.s >= 0).map((x) => x.n) : base;
    return sortNotes(scored, pinned);
  });
  // Drawing 1,000 rows costs time and memory, so show the first 150 and let "Show more" add the rest.
  let limit = $state(150);
  const shown = $derived(list.length > limit ? list.slice(0, limit) : list);
  $effect(() => {
    query;
    showTrash;
    limit = 150;
  });
  const liveCount = $derived(notes.filter((n) => !n.trashed).length);
  const trashCount = $derived(notes.length - liveCount);
  const current = $derived(notes.find((n) => n.file === selected));

  function say(t: string) {
    message = t;
    ok.ui.toast(t).catch(() => {});
  }
  const fail = (e: unknown) => say((e as { message?: string })?.message ?? "Something went wrong.");

  function replaceNote(n: Note) {
    const i = notes.findIndex((x) => x.file === n.file);
    notes = i < 0 ? [...notes, n] : notes.map((x, j) => (j === i ? n : x));
  }

  /** Quick Search is brought up to date a moment after the last change (and always from the same place: the index in storage). */
  function schedulePublish() {
    clearTimeout(publishTimer);
    publishTimer = setTimeout(() => publishAll(notes).catch(() => {}), 400);
  }

  async function flush() {
    clearTimeout(timer);
    if (saved || busy) return;
    busy = true;
    const mine = text;
    const was = selected;
    try {
      const file = await writeNote(selected, mine);
      if (file) {
        if (selected === was) selected = file;
        replaceNote(makeNote(file, Date.now(), mine, false));
        composing = false;
        announce([file]);
        updateIndex([{ file, note: notes.find((n) => n.file === file) ?? null }]).catch(() => {});
      }
      if (text === mine) saved = true;
      else {
        saved = false;
        timer = setTimeout(flush, autosaveMs);
      }
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  function onInput() {
    saved = false;
    clearTimeout(timer);
    timer = setTimeout(flush, autosaveMs);
  }

  async function open(file: string | null) {
    await flush();
    selected = file;
    composing = file === null;
    text = file ? (notes.find((n) => n.file === file)?.content ?? "") : "";
    saved = true;
    preview = false;
    await tick();
    if (!file) editor?.focus();
  }

  async function newNote() {
    showTrash = false;
    query = "";
    await open(null);
    editor?.focus();
  }

  async function openDaily() {
    showTrash = false;
    const name = dailyName(new Date());
    if (!notes.some((n) => n.file === name && !n.trashed)) {
      try {
        await ok.files.write(name, dailyHeader(new Date()));
        const n = await loadOne(name);
        if (n) replaceNote(n);
        announce([name]);
      } catch (e) {
        return fail(e);
      }
    }
    query = "";
    await open(name);
  }

  async function togglePin(file: string) {
    pinned = pinned.includes(file) ? pinned.filter((f) => f !== file) : [...pinned, file];
    try {
      await setPinned(pinned);
      ok.broadcast("notes.changed", { files: [], pinned: true }).catch(() => {});
    } catch (e) {
      fail(e);
    }
  }

  async function trash(file: string) {
    await flush();
    try {
      await trashNote(file);
      const n = notes.find((x) => x.file === file);
      if (n) replaceNote({ ...n, trashed: true });
      if (selected === file) {
        selected = null;
        text = "";
        composing = false;
      }
      announce([file]);
      updateIndex([{ file, note: null }]).catch(() => {});
      say("Note moved to the trash. Open Trash to get it back.");
    } catch (e) {
      fail(e);
    }
  }

  async function restore(file: string) {
    try {
      await restoreNote(file);
      const n = notes.find((x) => x.file === file);
      if (n) replaceNote({ ...n, trashed: false });
      announce([file]);
      updateIndex([{ file, note: n ? { ...n, trashed: false } : null }]).catch(() => {});
      say("Note restored.");
    } catch (e) {
      fail(e);
    }
  }

  /** Another page (the Quick note pop-up, or a typed command) saved something: pick it up. */
  async function onChanged(p: { files?: string[]; pinned?: boolean }) {
    if (p?.pinned) pinned = await getPinned();
    for (const file of p?.files ?? []) {
      const fresh = await loadOne(file);
      if (!fresh) {
        notes = notes.filter((n) => n.file !== file);
        continue;
      }
      // don't pull the rug from under what is being typed right now
      if (file === selected && !saved) continue;
      replaceNote(fresh);
      if (file === selected && !busy) text = fresh.content;
    }
    schedulePublish();
  }

  function goto(file: string) {
    const n = notes.find((x) => x.file === file);
    if (!n) return false;
    showTrash = n.trashed;
    query = "";
    open(file);
    return true;
  }

  function onCommand(p: { commandId?: string; itemId?: string }) {
    if (p.itemId) {
      if (!loaded || !goto(p.itemId)) pendingOpen = p.itemId;
    } else if (p.commandId === "new-note") newNote();
    else if (p.commandId === "daily-log") openDaily();
  }

  onMount(() => {
    const offs = [
      ok.on("notes.changed", onChanged),
      ok.on("command", onCommand),
      ok.on("settings.changed", (p: { key: string; value: unknown }) => {
        if (p.key === "autosaveMs") autosaveMs = Number(p.value) || 600;
      }),
    ];
    const hide = () => {
      if (document.hidden) flush();
    };
    document.addEventListener("visibilitychange", hide);
    window.addEventListener("pagehide", flush);
    (async () => {
      autosaveMs = Number(await ok.settings.get("autosaveMs").catch(() => 600)) || 600;
      const [all, pins] = await Promise.all([loadAll(), getPinned()]);
      notes = all;
      pinned = pins;
      loaded = true;
      if (pendingOpen) {
        const f = pendingOpen;
        pendingOpen = null;
        if (!goto(f)) say("That note isn't there any more.");
      } else if (list.length) open(list[0].file);
      await tick();
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      ok.ready(); // the list is drawn
      publishAll(all).catch(() => {});
    })();
    return () => {
      offs.forEach((f) => f());
      document.removeEventListener("visibilitychange", hide);
      window.removeEventListener("pagehide", flush);
      flush();
    };
  });

  function onkey(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement | null)?.matches?.("input, textarea, select");
    if (!typing && e.key.toLowerCase() === "n" && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      newNote();
    } else if (e.ctrlKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      searchEl?.focus();
      searchEl?.select();
    } else if (e.ctrlKey && e.key.toLowerCase() === "s") {
      e.preventDefault();
      flush();
    } else if (e.key === "Escape" && preview) {
      e.preventDefault();
      preview = false;
      tick().then(() => editor?.focus());
    }
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="page">
  <div class="row">
    <h1>Notes</h1>
    <span class="badge" id="count">{liveCount}</span>
    <div class="right row">
      <button class="chip" class:on={showTrash} onclick={() => (showTrash = !showTrash)}><Icon name="trash" size={14} /> Trash ({trashCount})</button>
      <button class="primary" id="new" onclick={newNote}>＋ New note <kbd>N</kbd></button>
    </div>
  </div>

  <div class="split">
    <aside class="side">
      <div class="search"><input bind:this={searchEl} type="search" placeholder="Search all notes…  (Ctrl+F)" bind:value={query} /></div>
      <ul class="list">
        {#each shown as n (n.file)}
          <li class="note" class:selected={selected === n.file} onclick={() => open(n.file)} onkeydown={(e) => e.key === "Enter" && open(n.file)} role="option" aria-selected={selected === n.file} tabindex="0">
            <div class="grow">
              <div class="row"><strong class="ellipsis">{@html highlight(n.title, query)}</strong>{#if pinnedSet.has(n.file)}<span title="Pinned" role="img" aria-label="Pinned"><Icon name="pin" size={13} /></span>{/if}</div>
              <div class="muted small ellipsis">{fmtWhen(n.mtime)}{snip(n) ? " · " + snip(n) : ""}</div>
            </div>
            {#if showTrash}
              <button class="icon ghost" title="Restore" aria-label="Restore note" onclick={(e) => { e.stopPropagation(); restore(n.file); }}><Icon name="undo" /></button>
            {/if}
          </li>
        {/each}
        {#if list.length > shown.length}
          <li class="more"><button onclick={() => (limit += 300)}>Show {Math.min(300, list.length - shown.length)} more ({list.length - shown.length} hidden)</button></li>
        {/if}
        {#if list.length === 0}
          <li class="empty">
            {#if !loaded}<strong>Loading…</strong>
            {:else if query}<strong>No notes match “{query}”.</strong>Try fewer words.
            {:else if showTrash}<strong>Trash is empty.</strong>
            {:else}<strong>No notes yet.</strong>Press <kbd>N</kbd> to write one, or use <kbd>Ctrl+Alt+N</kbd> from anywhere.{/if}
          </li>
        {/if}
      </ul>
    </aside>

    <section class="detail">
      {#if selected === null && !composing}
        <div class="empty"><strong>Nothing selected.</strong>Press <kbd>N</kbd> to start a note.</div>
      {:else}
        <div class="row">
          <span class="muted small" id="status">{saved ? "Saved" : "Saving…"}{current ? `, ${fmtWhen(current.mtime)}` : ""}</span>
          <div class="right row">
            <button class="chip" class:on={preview} onclick={() => (preview = !preview)}><Icon name="eye" size={14} /> Preview</button>
            {#if selected}
              <button class="icon ghost" title={pinnedSet.has(selected) ? "Unpin" : "Pin to the top"} onclick={() => selected && togglePin(selected)} aria-label={pinnedSet.has(selected) ? "Unpin" : "Pin to the top"} aria-pressed={pinnedSet.has(selected)}><Icon name={pinnedSet.has(selected) ? "pin" : "pin-off"} /></button>
              {#if !current?.trashed}<button class="icon ghost danger" title="Move to trash" aria-label="Move to trash" onclick={() => selected && trash(selected)}><Icon name="trash" /></button>{/if}
            {/if}
          </div>
        </div>
        {#if preview}
          <div class="scroll prose grow">{@html renderMarkdown(text)}</div>
        {:else}
          <textarea class="fill editor" bind:this={editor} bind:value={text} oninput={onInput} readonly={current?.trashed} placeholder="Start typing… the first line becomes the title. Markdown works."></textarea>
        {/if}
      {/if}
      {#if message}<div class="muted small">{message}</div>{/if}
    </section>
  </div>
</div>
