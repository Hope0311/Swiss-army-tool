<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api } from "../../lib/ipc";
  import { autofocus } from "../../lib/util";

  let text = $state("");
  let append = $state(false);
  let status = $state("");
  let saving = false;

  /** Returns true when there is nothing left unsaved. */
  async function save(): Promise<boolean> {
    const t = text.trim();
    if (!t) return true;
    if (saving) return false;
    saving = true;
    try {
      if (append) await api.noteAppendToday(t); else await api.noteWrite(null, text);
      text = "";
      status = "Saved";
      return true;
    } catch (e) {
      status = typeof e === "string" ? e : "Couldn't save the note.";
      return false;
    } finally { saving = false; }
  }
  async function close() {
    if (await save()) api.hidePopup();
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); close(); }
    else if (e.key === "Enter" && e.ctrlKey) { e.preventDefault(); close(); }
    else if (e.key === "Tab") { e.preventDefault(); append = !append; }
  }
  onMount(() => {
    // Safety net: losing focus hides the window, so save whatever was typed.
    const un = getCurrentWindow().onFocusChanged(({ payload }) => { if (!payload) save(); });
    return () => { un.then((f) => f()); };
  });
</script>

<div class="wrap">
  <textarea use:autofocus bind:value={text} onkeydown={onkey} oninput={() => (status = "")}
    placeholder={append ? "Add a line to today's log…" : "Type your note…"}></textarea>
  <div class="foot muted small">
    <label class="check"><input type="checkbox" bind:checked={append} tabindex="-1" /> Append to today's note <kbd>Tab</kbd></label>
    <span class="right">{status}</span>
    <span><kbd>Esc</kbd> or <kbd>Ctrl+Enter</kbd> saves</span>
  </div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; height: 100%; }
  textarea { flex: 1; border: none; border-radius: 0; resize: none; padding: 16px; font-size: 15px; box-shadow: none !important; background: var(--panel); }
  .foot { display: flex; align-items: center; gap: 16px; padding: 8px 16px; border-top: 1px solid var(--border); background: var(--panel-2); }
</style>
