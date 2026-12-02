<script lang="ts">
  // The alert window. It belongs to the core: a module only supplies text, and everything here is drawn as plain text
  // (Svelte escapes it), so a module can't make this window show anything but words.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import ModIcon from "./ModIcon.svelte";

  type Action = { id: string; label: string };
  type Missed = { moduleName: string; title: string; at: number };
  type AlertV = { id: number; module: string; moduleName: string; icon: string | null; title: string; body: string; at: number; actions: Action[]; snooze: number[]; missed: Missed[] };

  let alerts = $state<AlertV[]>([]);
  let wrap: HTMLElement;
  let error = $state("");

  const snoozeLabel = (m: number) => (m % 60 === 0 ? (m === 60 ? "1 hour" : `${m / 60} hours`) : `${m} min`);
  function when(ms: number) {
    const d = new Date(ms);
    const t = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return d.toDateString() === new Date().toDateString() ? t : `${d.toLocaleDateString([], { day: "numeric", month: "short" })} ${t}`;
  }

  async function answer(id: number, kind: "action" | "snooze" | "dismiss", arg?: string) {
    error = "";
    try {
      await invoke("alert_answer", { id, kind, arg: arg ?? null });
    } catch (e) {
      error = String(e);
    }
  }

  async function settle() {
    await tick();
    await new Promise((r) => requestAnimationFrame(() => r(null)));
    if (wrap) await invoke("alert_resize", { height: Math.ceil(wrap.getBoundingClientRect().height) + 2 });
    await invoke("alert_ready", { shown: alerts.length });
  }

  onMount(() => {
    const un = listen<AlertV[]>("alerts-changed", (e) => {
      alerts = e.payload;
      settle();
    });
    (async () => {
      const s = await invoke<{ alerts: AlertV[]; theme: string }>("alert_state");
      document.documentElement.dataset.theme = s.theme;
      alerts = s.alerts;
      settle();
    })();
    return () => {
      un.then((f) => f());
    };
  });
</script>

<div class="wrap" bind:this={wrap}>
  {#each alerts as a (a.id)}
    <section class="card" aria-label="Alert">
      <header>
        <ModIcon data={a.icon} size={16} />
        <span class="who">{a.moduleName}</span>
        {#if a.missed.length === 0}<span class="when">{when(a.at)}</span>{/if}
      </header>
      <div class="title">{a.title}</div>
      {#if a.body}<div class="body">{a.body}</div>{/if}
      {#if a.missed.length}
        <ul class="missed">
          {#each a.missed.slice(0, 8) as m}<li><span>{m.title}</span><small>{m.moduleName} · {when(m.at)}</small></li>{/each}
          {#if a.missed.length > 8}<li><small>and {a.missed.length - 8} more</small></li>{/if}
        </ul>
      {/if}
      <div class="row">
        {#each a.actions as act, i (act.id)}
          <button class="btn" class:primary={i === 0} onclick={() => answer(a.id, "action", act.id)}>{act.label}</button>
        {/each}
        {#each a.snooze as m (m)}
          <button class="btn" onclick={() => answer(a.id, "snooze", String(m))}>Snooze {snoozeLabel(m)}</button>
        {/each}
        <button class="btn dismiss" class:primary={a.actions.length === 0 && a.missed.length === 0} onclick={() => answer(a.id, "dismiss")}>Dismiss</button>
      </div>
    </section>
  {/each}
  {#if error}<div class="err">{error}</div>{/if}
</div>

<style>
  :global(html),
  :global(body) {
    background: var(--bg);
    overflow: hidden;
  }
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px;
    box-sizing: border-box;
    max-height: 100vh;
    overflow: auto;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--line);
    border-left: 4px solid var(--primary);
    border-radius: 10px;
    padding: 10px 12px 10px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.25);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--dim);
  }
  .who {
    flex: 1;
    font-weight: 600;
  }
  .title {
    font-size: 15px;
    font-weight: 650;
    word-break: break-word;
    user-select: text;
  }
  .body {
    font-size: 13px;
    color: var(--dim);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 90px;
    overflow: auto;
    user-select: text;
  }
  .missed {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 13px;
  }
  .missed li {
    display: flex;
    flex-direction: column;
    word-break: break-word;
  }
  small {
    color: var(--dim);
    font-size: 11.5px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }
  .btn {
    padding: 4px 10px;
    font-size: 12.5px;
  }
  .primary {
    background: var(--primary-fill);
    color: var(--primary-text);
    border-color: var(--primary);
  }
  .dismiss {
    margin-left: auto;
  }
  .err {
    color: var(--danger);
    font-size: 13px;
    padding: 0 6px;
  }
</style>
