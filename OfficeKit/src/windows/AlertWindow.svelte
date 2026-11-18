<script lang="ts">
  import { onMount } from "svelte";
  import { api, msg } from "../lib/ipc";
  import { db, loadAll, startSync } from "../lib/data.svelte";
  import { applyTheme, beep, fmtWhen } from "../lib/util";

  const seen = new Set<string>();
  let error = $state("");
  let now = $state(Date.now());

  $effect(() => applyTheme(db.settings.theme));

  // Sound once per new alert.
  $effect(() => {
    let fresh = false;
    for (const a of db.alerts) {
      const k = `${a.kind}:${a.id}:${a.due}`;
      if (!seen.has(k)) { seen.add(k); fresh = true; }
    }
    if (fresh && db.settings.sound) beep(3);
  });

  onMount(() => {
    loadAll().then(startSync).then(() => { if (db.alerts.length) api.alertReady(); });
    const t = setInterval(() => (now = Date.now()), 15000);
    return () => clearInterval(t);
  });

  async function act(fn: () => Promise<unknown>) {
    error = "";
    try { await fn(); } catch (e) { error = msg(e); }
  }
</script>

<div class="wrap">
  <div class="head row">
    <strong>{db.alerts.some((a) => a.kind === "reminder") ? "Reminder" : "Timer"}</strong>
    <span class="muted small right">{db.alerts.length > 1 ? `${db.alerts.length} waiting` : ""}</span>
  </div>
  <div class="scroll list">
    {#each db.alerts as a (a.kind + a.id)}
      <div class="card a">
        <div class="txt selectable">{a.text}</div>
        <div class="muted small">
          {#if a.kind === "reminder"}{now - a.due > 120000 ? "Missed · " : ""}{fmtWhen(a.due, now)}{:else}Timer finished{/if}
        </div>
        <div class="row wrap">
          {#if a.kind === "reminder"}
            <button class="primary" onclick={() => act(() => api.doneReminder(a.id))}>Done</button>
            <span class="muted small">Snooze</span>
            <button onclick={() => act(() => api.snoozeReminder(a.id, 5))}>5m</button>
            <button onclick={() => act(() => api.snoozeReminder(a.id, 15))}>15m</button>
            <button onclick={() => act(() => api.snoozeReminder(a.id, 60))}>1h</button>
          {:else}
            <button class="primary" onclick={() => act(() => api.dismissTimer(a.id))}>OK</button>
            <button onclick={() => act(() => api.addTimer(a.id, 5))}>+5 min</button>
          {/if}
        </div>
      </div>
    {/each}
  </div>
  {#if error}<div class="small" style="color:var(--danger);padding:6px 12px">{error}</div>{/if}
</div>

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--accent); border-radius: 12px; overflow: hidden; }
  .head { padding: 10px 14px; background: var(--accent-soft); color: var(--accent); }
  .list { flex: 1; padding: 10px; display: flex; flex-direction: column; gap: 8px; }
  .a { display: flex; flex-direction: column; gap: 8px; padding: 12px; }
  .txt { font-size: 16px; font-weight: 600; word-break: break-word; }
</style>
