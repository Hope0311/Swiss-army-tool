<script lang="ts">
  import { api } from "../../lib/ipc";
  import { db, saveTemplates, type Template } from "../../lib/data.svelte";
  import { blankFields, fillTemplate, toHtml } from "../../lib/templateEngine";
  import { autofocus } from "../../lib/util";

  let { tpl, ondone, onback }: { tpl: Template; ondone: (msg: string) => void; onback: () => void } = $props();

  // svelte-ignore state_referenced_locally
  const fields = blankFields(tpl.body);
  let values = $state<Record<string, string>>(Object.fromEntries(fields.map((f) => [f, ""])));
  let error = $state("");

  const preview = $derived(fillTemplate(tpl.body, values, new Date(), db.settings.dateFormat));
  const names = $derived(db.contacts.map((c) => c.name).filter(Boolean));
  const companies = $derived([...new Set(db.contacts.map((c) => c.company).filter(Boolean))]);

  function suggest(field: string, v: string) {
    if (field !== "name" || !("company" in values) || values.company) return;
    const c = db.contacts.find((c) => c.name.toLowerCase() === v.trim().toLowerCase());
    if (c) values.company = c.company;
  }
  const listFor = (f: string) => (f === "name" ? "dl-names" : f === "company" ? "dl-companies" : undefined);

  async function finish() {
    try {
      const text = fillTemplate(tpl.body, values, new Date(), db.settings.dateFormat);
      if (db.settings.richCopy) await api.copyHtml(toHtml(text), text); else await api.copy(text);
      const t = db.templates.find((x) => x.id === tpl.id);
      if (t) { t.used += 1; t.lastUsed = Date.now(); await saveTemplates(); }
      ondone("Copied — paste with Ctrl+V");
    } catch (e) { error = typeof e === "string" ? e : "Couldn't copy to the clipboard."; }
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Enter") { e.preventDefault(); finish(); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onback(); }
  }
</script>

<div class="fill" role="presentation" onkeydown={onkey}>
  <div class="row"><h3>{tpl.title}</h3><span class="muted small right"><kbd>Tab</kbd> next field · <kbd>Enter</kbd> copy · <kbd>Esc</kbd> back</span></div>
  <div class="grid">
    {#each fields as f, i}
      <label class="field">{f}
        {#if i === 0}
          <input use:autofocus type="text" list={listFor(f)} bind:value={values[f]} oninput={() => suggest(f, values[f])} />
        {:else}
          <input type="text" list={listFor(f)} bind:value={values[f]} oninput={() => suggest(f, values[f])} />
        {/if}
      </label>
    {/each}
  </div>
  <datalist id="dl-names">{#each names as n}<option value={n}></option>{/each}</datalist>
  <datalist id="dl-companies">{#each companies as c}<option value={c}></option>{/each}</datalist>
  <pre class="preview selectable">{preview}</pre>
  {#if error}<p class="warn-box small">{error}</p>{/if}
</div>

<style>
  .fill { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; height: 100%; min-height: 0; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 8px; }
  .preview { flex: 1; min-height: 0; overflow: auto; margin: 0; padding: 10px; background: var(--panel-2); border-radius: 8px; white-space: pre-wrap; font: inherit; }
</style>
