<script lang="ts">
  // The Ctrl+Alt+T pop-up: type to search, Enter picks, a small form for the blanks, Enter copies and closes.
  import { onMount, tick } from "svelte";
  import { errMsg } from "../../_shared/data";
  import Fill from "./Fill.svelte";
  import { emptyData, find, fieldsToFill, type Data, type Person, type Template } from "./lib/model";
  import { copyFilled, load, people as loadPeople } from "./lib/store";

  let data = $state.raw<Data>(emptyData());
  let people = $state<Person[]>([]);
  let q = $state("");
  let sel = $state(0);
  let filling = $state<Template | null>(null);
  let flash = $state("");
  let box: HTMLInputElement | undefined = $state();

  const results = $derived(find(data.templates, q));
  $effect(() => {
    void q;
    sel = 0;
  });
  $effect(() => {
    void sel;
    document.querySelector(".r.sel")?.scrollIntoView({ block: "nearest" });
  });

  async function pick(t: Template) {
    if (fieldsToFill(t).length) {
      filling = t;
      return;
    }
    try {
      await copyFilled(t, {});
      finish("Copied. Paste with Ctrl+V");
    } catch (e) {
      flash = errMsg(e, "Couldn't copy.");
    }
  }

  function finish(msg: string) {
    flash = msg;
    setTimeout(() => ok.ui.close().catch(() => {}), 650);
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      sel = Math.min(sel + 1, results.length - 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      sel = Math.max(sel - 1, 0);
    } else if (e.key === "Enter" && results[sel]) {
      e.preventDefault();
      pick(results[sel]);
    }
  }

  /** The pop-up window is reused, so every time it appears: a clean picker with the cursor in it. */
  async function shown() {
    flash = "";
    filling = null;
    q = "";
    [data, people] = await Promise.all([load(), loadPeople()]);
    await tick();
    box?.focus();
  }

  onMount(() => {
    shown().then(() => ok.ready());
    const offs = [
      // a template chosen in Quick Search arrives here
      ok.on("command", async (p: { itemId?: string }) => {
        if (!p.itemId) return;
        data = await load();
        const t = data.templates.find((x) => "tpl:" + x.id === p.itemId);
        if (t) await pick(t);
      }),
      ok.on("share.changed", async () => (people = await loadPeople())),
      ok.on("templates.changed", async () => (data = await load())),
    ];
    const onVis = () => !document.hidden && shown();
    window.addEventListener("focus", () => !filling && !flash && box?.focus());
    document.addEventListener("visibilitychange", onVis);
    return () => {
      offs.forEach((f) => f());
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

<div class="wrap">
  {#if flash}
    <div class="flash" id="flash">{flash}</div>
  {:else if filling}
    <Fill tpl={filling} {people} ondone={finish} onback={() => ((filling = null), tick().then(() => box?.focus()))} />
  {:else}
    <div class="top"><input id="picker" bind:this={box} type="text" placeholder="Find a reply template…" bind:value={q} onkeydown={onkey} autocomplete="off" /></div>
    <div class="list scroll">
      {#each results as t, i (t.id)}
        <div class="item r" class:sel={i === sel} role="button" tabindex="-1" onclick={() => pick(t)} onmousemove={() => (sel = i)} onkeydown={() => {}}>
          <div class="grow">
            <div class="row"><strong class="ellipsis">{t.title}</strong>{#if t.category}<span class="badge">{t.category}</span>{/if}{#if t.keyword}<kbd>{t.keyword}</kbd>{/if}</div>
            <div class="muted small ellipsis">{t.body.replace(/\s+/g, " ")}</div>
          </div>
        </div>
      {:else}
        <div class="empty">{data.templates.length ? "No template matches." : "No templates yet. Add some on the Templates page."}</div>
      {/each}
    </div>
    <div class="foot muted small"><span><kbd>↑</kbd> <kbd>↓</kbd> choose</span><span><kbd>Enter</kbd> use &amp; copy</span><span><kbd>Esc</kbd> close</span></div>
  {/if}
</div>

<style>
  .wrap {
    height: 100vh;
    background: var(--ok-panel);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .top {
    padding: var(--ok-s3);
    border-bottom: 1px solid var(--ok-line);
  }
  .top input {
    width: 100%;
  }
  .list {
    flex: 1;
    padding: var(--ok-s2);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    display: flex;
    padding: 7px 10px;
    border-radius: var(--ok-radius);
    cursor: pointer;
    border: 1px solid transparent;
  }
  .item.sel {
    background: color-mix(in srgb, var(--ok-primary) 14%, var(--ok-panel));
    border-color: color-mix(in srgb, var(--ok-primary) 35%, transparent);
  }
  .foot {
    display: flex;
    gap: var(--ok-s4);
    padding: var(--ok-s2) var(--ok-s4);
    border-top: 1px solid var(--ok-line);
    background: var(--ok-bg);
  }
  .flash {
    margin: auto;
    font-size: 17px;
    font-weight: 600;
    color: var(--ok-success);
  }
</style>
