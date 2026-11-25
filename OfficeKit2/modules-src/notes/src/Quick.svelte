<script lang="ts">
  import { onMount, tick } from "svelte";
  import { saveNewNote, saveToDailyLog } from "./lib/actions";

  const NEW = "New note";
  const LOG = "Today's daily log";

  let text = $state("");
  let append = $state(false);
  let status = $state("");
  let box: HTMLTextAreaElement | undefined = $state();
  let saving = false;
  let target = NEW;

  /** Save what was typed. Nothing typed means nothing saved. Returns true when there is nothing left unsaved. */
  async function save(): Promise<boolean> {
    const t = text;
    if (!t.trim()) return true;
    if (saving) return false;
    saving = true;
    try {
      const file = append ? await saveToDailyLog(t) : await saveNewNote(t);
      if (file && text === t) text = "";
      status = file ? "Saved" : "";
      return true;
    } catch (e) {
      status = (e as { message?: string })?.message ?? "Couldn't save the note.";
      return false;
    } finally {
      saving = false;
    }
  }

  async function close() {
    if (await save()) ok.ui.close().catch(() => {});
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Enter" && e.ctrlKey) {
      e.preventDefault();
      close();
    } else if (e.key === "Tab") {
      e.preventDefault();
      append = !append;
    }
  }

  /** The pop-up window is reused, so every time it appears: a clean box with the cursor in it. */
  async function shown() {
    status = "";
    append = target === LOG;
    await tick();
    box?.focus();
  }

  onMount(() => {
    (async () => {
      target = String(await ok.settings.get("quickTarget").catch(() => NEW));
      append = target === LOG;
      box?.focus();
      ok.ready();
    })();
    const offs = [
      ok.on("settings.changed", (p: { key: string; value: unknown }) => {
        if (p.key === "quickTarget") target = String(p.value);
      }),
    ];
    // Losing focus hides the pop-up, so whatever was typed is saved first.
    const onBlur = () => {
      save();
    };
    const onVis = () => {
      if (document.hidden) save();
      else shown();
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", shown);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      offs.forEach((f) => f());
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", shown);
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

<div class="wrap">
  <textarea class="fill" bind:this={box} bind:value={text} onkeydown={onkey} oninput={() => (status = "")} placeholder={append ? "Add a line to today's log…" : "Type your note…"}></textarea>
  <div class="foot muted small">
    <label class="check"><input type="checkbox" bind:checked={append} tabindex="-1" /> Append to today's daily log <kbd>Tab</kbd></label>
    <span class="right" id="status">{status}</span>
    <span><kbd>Esc</kbd> or <kbd>Ctrl+Enter</kbd> saves</span>
  </div>
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--ok-panel);
  }
  textarea {
    padding: 16px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px;
    border-top: 1px solid var(--ok-line);
    background: var(--ok-panel-2);
  }
</style>
