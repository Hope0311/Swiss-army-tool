<script lang="ts">
  import { api } from "../../lib/ipc";
  import { db, saveTemplates, type Template } from "../../lib/data.svelte";
  import { blankFields, fillTemplate, toHtml } from "../../lib/templateEngine";
  import { autofocus, fuzzy } from "../../lib/util";
  import TemplateFill from "./TemplateFill.svelte";

  let q = $state("");
  let sel = $state(0);
  let filling = $state<Template | null>(null);
  let flash = $state("");

  const results = $derived.by(() => {
    const t = q.trim().toLowerCase();
    const scored = db.templates
      .map((x) => {
        let s = fuzzy(q, `${x.title} ${x.category} ${x.keyword} ${x.body}`);
        if (s >= 0 && t && x.keyword && x.keyword.toLowerCase() === t) s += 1000;
        return { x, s };
      })
      .filter((r) => r.s >= 0);
    scored.sort((a, b) => b.s - a.s || b.x.used - a.x.used || b.x.lastUsed - a.x.lastUsed);
    return scored.map((r) => r.x);
  });
  $effect(() => { void q; sel = 0; });
  $effect(() => { void sel; document.querySelector(".r.sel")?.scrollIntoView({ block: "nearest" }); });

  async function pick(t: Template) {
    if (blankFields(t.body).length) { filling = t; return; }
    try {
      const text = fillTemplate(t.body, {}, new Date(), db.settings.dateFormat);
      if (db.settings.richCopy) await api.copyHtml(toHtml(text), text); else await api.copy(text);
      const rec = db.templates.find((y) => y.id === t.id);
      if (rec) { rec.used += 1; rec.lastUsed = Date.now(); await saveTemplates(); }
      finish("Copied — paste with Ctrl+V");
    } catch (e) { flash = typeof e === "string" ? e : "Couldn't copy."; }
  }
  function finish(msg: string) {
    flash = msg;
    setTimeout(() => api.hidePopup(), 650);
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); api.hidePopup(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); sel = Math.min(sel + 1, results.length - 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sel = Math.max(sel - 1, 0); }
    else if (e.key === "Enter" && results[sel]) { e.preventDefault(); pick(results[sel]); }
  }
</script>

{#if flash}
  <div class="flash">{flash}</div>
{:else if filling}
  <TemplateFill tpl={filling} ondone={finish} onback={() => (filling = null)} />
{:else}
  <div class="top"><input use:autofocus type="text" placeholder="Find a reply template…" bind:value={q} onkeydown={onkey} /></div>
  <div class="scroll list">
    {#each results as t, i (t.id)}
      <div class="item r" class:sel={i === sel} role="button" tabindex="-1" onclick={() => pick(t)} onmousemove={() => (sel = i)} onkeydown={() => {}}>
        <div class="grow">
          <div class="row"><strong>{t.title}</strong>{#if t.category}<span class="badge">{t.category}</span>{/if}{#if t.keyword}<kbd>{t.keyword}</kbd>{/if}</div>
          <div class="muted small ellipsis">{t.body.replace(/\s+/g, " ")}</div>
        </div>
      </div>
    {:else}
      <div class="empty">{db.templates.length ? "No template matches." : "No templates yet — add some in the Templates screen."}</div>
    {/each}
  </div>
  <div class="foot muted small"><span><kbd>↑</kbd> <kbd>↓</kbd> choose</span><span><kbd>Enter</kbd> use &amp; copy</span><span><kbd>Esc</kbd> close</span></div>
{/if}

<style>
  .top { padding: 12px; border-bottom: 1px solid var(--border); }
  .list { flex: 1; padding: 6px; }
  .foot { display: flex; gap: 16px; padding: 7px 14px; border-top: 1px solid var(--border); background: var(--panel-2); }
  .flash { margin: auto; font-size: 17px; font-weight: 600; color: var(--ok); }
</style>
