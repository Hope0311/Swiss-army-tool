<script lang="ts">
  // The Ctrl+Alt+C pop-up: type a name, arrow keys to choose, Enter copies the email, Ctrl+P the phone, Ctrl+Enter starts an email.
  import { onMount, tick } from "svelte";
  import { errMsg } from "../../_shared/data";
  import { actionText, buildIndex, emptyData, search, type Contact, type Data } from "./lib/model";
  import { copyText, load } from "./lib/store";

  let data = $state.raw<Data>(emptyData());
  let q = $state("");
  let sel = $state(0);
  let flash = $state("");
  let box: HTMLInputElement | undefined = $state();

  const index = $derived(buildIndex(data.contacts));
  const results = $derived(search(index, q).slice(0, 60));
  $effect(() => {
    void q;
    sel = 0;
  });
  $effect(() => {
    void sel;
    document.querySelector(".r.sel")?.scrollIntoView({ block: "nearest" });
  });

  function done(msg: string) {
    flash = msg;
    setTimeout(() => ok.ui.close().catch(() => {}), 650);
  }

  async function act(c: Contact | undefined, what: "email" | "phone" | "mail") {
    if (!c) return;
    try {
      if (what === "mail") {
        if (!c.email.trim()) {
          flash = "No email saved for this contact.";
          setTimeout(() => (flash = ""), 1500);
          return;
        }
        await ok.os.email(c.email.trim());
        return done("Starting an email…");
      }
      const text = actionText(c, what);
      if (!(await copyText(text))) {
        flash = `No ${what} saved for ${c.name || c.email}.`;
        setTimeout(() => (flash = ""), 1500);
        return;
      }
      done(`Copied ${what === "email" ? "the email" : "the phone number"}. Paste with Ctrl+V`);
    } catch (e) {
      flash = errMsg(e, "That didn't work.");
      setTimeout(() => (flash = ""), 2500);
    }
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      sel = Math.min(sel + 1, results.length - 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      sel = Math.max(sel - 1, 0);
    } else if (e.key === "Enter" && e.ctrlKey) {
      e.preventDefault();
      act(results[sel], "mail");
    } else if (e.key === "Enter") {
      e.preventDefault();
      act(results[sel], "email");
    } else if (e.ctrlKey && e.key.toLowerCase() === "p") {
      e.preventDefault();
      act(results[sel], "phone");
    }
  }

  async function shown() {
    flash = "";
    q = "";
    data = await load();
    await tick();
    box?.focus();
  }

  onMount(() => {
    shown().then(() => ok.ready());
    const offs = [ok.on("contacts.changed", async () => (data = await load()))];
    const onVis = () => !document.hidden && shown();
    const onFocus = () => box?.focus();
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      offs.forEach((f) => f());
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

<div class="wrap">
  <div class="top"><input id="finder" bind:this={box} type="text" placeholder="Find a contact…" bind:value={q} onkeydown={onkey} autocomplete="off" /></div>
  <div class="list scroll" role="listbox">
    {#each results as c, i (c.id)}
      <div class="item r" class:sel={i === sel} role="option" aria-selected={i === sel} tabindex="-1" onclick={() => act(c, "email")} onmousemove={() => (sel = i)} onkeydown={() => {}}>
        <div class="grow">
          <div class="ellipsis"><strong>{c.name || c.email}</strong> <span class="muted small">{[c.title, c.company].filter(Boolean).join(", ")}</span></div>
          <div class="muted small ellipsis">{[c.email, c.phone].filter(Boolean).join("  ·  ")}</div>
        </div>
      </div>
    {:else}
      <div class="empty">{data.contacts.length ? "Nobody matches." : "No contacts yet. Add some on the Contacts page."}</div>
    {/each}
  </div>
  <div class="foot small muted">
    {#if flash}<span class="msg" id="flash">{flash}</span>{:else}<span><kbd>↑</kbd> <kbd>↓</kbd> choose</span><span><kbd>Enter</kbd> copy email</span><span><kbd>Ctrl</kbd>+<kbd>P</kbd> copy phone</span><span><kbd>Ctrl</kbd>+<kbd>Enter</kbd> start an email</span>{/if}
  </div>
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
    padding: 6px 10px;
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
    min-height: 34px;
    align-items: center;
  }
  .msg {
    color: var(--ok-text);
    font-weight: 600;
  }
</style>
