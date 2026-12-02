<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { Hit } from "./api";

  let mode = $state<"search" | "module">("search");
  let q = $state("");
  let hits = $state<Hit[]>([]);
  let sel = $state(0);
  let input: HTMLInputElement;
  let seq = 0;
  let benchDone = false;

  async function run(text: string) {
    const my = ++seq;
    const r = await invoke<Hit[]>("search_query", { q: text });
    if (my !== seq) return;
    hits = r;
    sel = 0;
  }

  function choose(h: Hit | undefined) {
    if (!h) return;
    invoke("search_run", { kind: h.kind, module: h.module, id: h.id, text: h.text ?? null });
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      sel = Math.min(sel + 1, hits.length - 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      sel = Math.max(sel - 1, 0);
      e.preventDefault();
    } else if (e.key === "Enter") choose(hits[sel]);
    else if (e.key === "Escape") invoke("popup_hide");
  }

  // Self-measurement (automated runs only): keystroke -> results drawn, the whole way round.
  async function bench() {
    const times: number[] = [];
    for (const text of ["i", "in", "inv", "invo", "invoice 4", "cust 3", "iv99", "sample", "open", "set"]) {
      const t = performance.now();
      q = text;
      await run(text);
      await tick();
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      times.push(performance.now() - t);
    }
    times.sort((a, b) => a - b);
    await invoke("log_line", { msg: `SEARCH-UI keystroke to results drawn: median ${times[5].toFixed(1)} ms, worst ${times[9].toFixed(1)} ms (${hits.length} shown)` });
    q = "";
    await run("");
  }

  async function opened(p: { mode: string }) {
    if (p.mode === "module") {
      mode = "module";
      return;
    }
    mode = "search";
    q = "";
    await tick();
    input?.focus();
    await run("");
    await tick();
    await new Promise((r) => requestAnimationFrame(() => r(null)));
    invoke("log_line", { msg: "POPUP-DRAWN" });
    const s = await invoke<{ autotest: boolean; theme: string }>("popup_state");
    document.documentElement.dataset.theme = s.theme;
    if (s.autotest && !benchDone) {
      benchDone = true;
      setTimeout(bench, 300);
    }
  }

  onMount(() => {
    const un = listen<{ mode: string }>("popup-open", (e) => opened(e.payload));
    (async () => {
      const s = await invoke<{ mode: string }>("popup_state");
      if (s.mode === "search") opened({ mode: "search" });
    })();
    return () => {
      un.then((f) => f());
    };
  });
</script>

{#if mode === "search"}
  <div class="box">
    <input role="combobox" aria-expanded="true" aria-controls="hits" aria-activedescendant={hits[sel] ? "hit-" + sel : undefined} aria-label="Search" bind:this={input} bind:value={q} oninput={() => run(q)} onkeydown={key} placeholder="Search tools, commands and items…" spellcheck="false" />
    <ul id="hits" role="listbox" aria-label="Results">
      {#each hits as h, i (h.kind + (h.module ?? "") + h.id)}
        <!-- Keyboard use goes through the search box above (arrow keys + Enter, announced with aria-activedescendant), so the rows need no key handler of their own. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id={"hit-" + i} class:sel={i === sel} onmousemove={() => (sel = i)} onclick={() => choose(h)} role="option" aria-selected={i === sel}>
          <span class="t">{h.title}</span>
          <span class="s">{h.subtitle}</span>
        </li>
      {/each}
      {#if hits.length === 0}<li class="none">Nothing found</li>{/if}
    </ul>
  </div>
{/if}

<style>
  .box {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--line);
    box-sizing: border-box;
    border-radius: 10px;
    overflow: hidden;
  }
  input {
    border: 0;
    border-bottom: 1px solid var(--line);
    padding: 16px 18px;
    font-size: 18px;
    background: transparent;
    color: var(--text);
    outline: none;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 6px;
    overflow: auto;
    flex: 1;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 7px;
    cursor: default;
  }
  li.sel {
    background: color-mix(in srgb, var(--primary) 16%, var(--panel));
  }
  .s {
    color: var(--dim);
    font-size: 13px;
    white-space: nowrap;
    align-self: center;
  }
  .none {
    color: var(--dim);
    justify-content: center;
  }
</style>
