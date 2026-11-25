<script lang="ts">
  // The small form for the blanks of one template. `{name}` and `{company}` suggest from Contacts (when it is there).
  import { onMount } from "svelte";
  import { fillTemplate } from "../../_shared/templateEngine";
  import { errMsg } from "../../_shared/data";
  import { companyFor, fieldsToFill, suggestions, type Person, type Template } from "./lib/model";
  import { copyFilled, settings } from "./lib/store";

  let { tpl, people, ondone, onback }: { tpl: Template; people: Person[]; ondone: (msg: string) => void; onback: () => void } = $props();

  // svelte-ignore state_referenced_locally
  const fields = fieldsToFill(tpl);
  let values = $state<Record<string, string>>(Object.fromEntries(fields.map((f) => [f, ""])));
  let dateFormat = $state("D MMM YYYY");
  let error = $state("");
  let first: HTMLInputElement | undefined = $state();

  const preview = $derived(fillTemplate(tpl.body, values, new Date(), dateFormat));
  const names = $derived(suggestions(people, "name"));
  const companies = $derived(suggestions(people, "company"));
  const listFor = (f: string) => (f === "name" ? "dl-names" : f === "company" ? "dl-companies" : undefined);

  /** A known name fills the company (only when the company is still empty). */
  function suggest(field: string) {
    if (field !== "name" || !("company" in values) || values.company) return;
    const c = companyFor(people, values.name);
    if (c) values.company = c;
  }

  async function finish() {
    try {
      const t0 = performance.now();
      await copyFilled(tpl, values);
      ok.storage.set("last-copy-ms", Math.round(performance.now() - t0)).catch(() => {});
      ondone("Copied. Paste with Ctrl+V");
    } catch (e) {
      error = errMsg(e, "Couldn't copy to the clipboard.");
    }
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      finish();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onback();
    }
  }

  onMount(() => {
    settings().then((s) => (dateFormat = s.dateFormat));
    first?.focus();
    if (fields.length === 0) finish();
  });
</script>

<div class="fill" role="presentation" onkeydown={onkey}>
  <div class="row"><h3 class="grow ellipsis">{tpl.title}</h3><span class="muted small"><kbd>Tab</kbd> next field · <kbd>Enter</kbd> copy · <kbd>Esc</kbd> back</span></div>
  <div class="grid">
    {#each fields as f, i (f)}
      <label class="col small">{f}
        {#if i === 0}
          <input bind:this={first} type="text" list={listFor(f)} bind:value={values[f]} oninput={() => suggest(f)} autocomplete="off" />
        {:else}
          <input type="text" list={listFor(f)} bind:value={values[f]} oninput={() => suggest(f)} autocomplete="off" />
        {/if}
      </label>
    {/each}
  </div>
  <datalist id="dl-names">{#each names as n}<option value={n}></option>{/each}</datalist>
  <datalist id="dl-companies">{#each companies as c}<option value={c}></option>{/each}</datalist>
  <pre class="preview">{preview}</pre>
  {#if error}<p class="small err">{error}</p>{/if}
  <div class="row">
    <button onclick={onback}>Back</button>
    <button class="primary right" onclick={finish}>Copy</button>
  </div>
</div>

<style>
  .fill {
    display: flex;
    flex-direction: column;
    gap: var(--ok-s3);
    padding: var(--ok-s4);
    height: 100%;
    min-height: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: var(--ok-s2);
  }
  .preview {
    flex: 1;
    min-height: 0;
    overflow: auto;
    margin: 0;
    padding: var(--ok-s3);
    background: var(--ok-panel-2);
    border-radius: var(--ok-radius-lg);
    white-space: pre-wrap;
    font: inherit;
  }
  .err {
    color: var(--ok-danger);
  }
</style>
