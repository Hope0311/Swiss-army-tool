<script lang="ts">
  import { onMount } from "svelte";
  import Check from "lucide-svelte/icons/check";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import Pencil from "lucide-svelte/icons/pencil";
  import Play from "lucide-svelte/icons/play";
  import Pause from "lucide-svelte/icons/pause";
  import RotateCcw from "lucide-svelte/icons/rotate-ccw";
  import X from "lucide-svelte/icons/x";
  import Undo2 from "lucide-svelte/icons/undo-2";
  import { api, type Reminder, type Repeat } from "../lib/ipc";
  import { db } from "../lib/data.svelte";
  import { toast, fail } from "../lib/ui.svelte";
  import { fmtClock, fmtWhen, every } from "../lib/util";
  import ReminderForm from "./popups/ReminderForm.svelte";

  let tab = $state<"today" | "upcoming" | "done">("today");
  let now = $state(Date.now());
  let editing = $state<{ id: string; text: string; date: string; time: string; repeat: Repeat } | null>(null);
  let label = $state("");
  let custom = $state("");

  onMount(() => every(1000, () => (now = Date.now())));

  const endOfToday = $derived.by(() => { const d = new Date(now); return new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime(); });
  const today = $derived(db.reminders.filter((r) => !r.done && r.due < endOfToday).sort((a, b) => a.due - b.due));
  const upcoming = $derived(db.reminders.filter((r) => !r.done && r.due >= endOfToday).sort((a, b) => a.due - b.due));
  const done = $derived(db.reminders.filter((r) => r.done).sort((a, b) => (b.doneAt ?? 0) - (a.doneAt ?? 0)));
  const shown = $derived(tab === "today" ? today : tab === "upcoming" ? upcoming : done);

  const REPEATS: Record<string, string> = { none: "", daily: "Daily", weekdays: "Weekdays", weekly: "Weekly", monthly: "Monthly" };
  const pad = (n: number) => String(n).padStart(2, "0");

  function startEdit(r: Reminder) {
    const d = new Date(r.due);
    editing = { id: r.id, text: r.text, date: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`, time: `${pad(d.getHours())}:${pad(d.getMinutes())}`, repeat: r.repeat };
  }
  async function saveEdit() {
    if (!editing) return;
    const [y, mo, d] = editing.date.split("-").map(Number);
    const [h, mi] = editing.time.split(":").map(Number);
    if (!y || !editing.time) { toast("Pick a date and time.", { error: true }); return; }
    const orig = db.reminders.find((r) => r.id === editing!.id);
    try {
      await api.saveReminder({ ...(orig ?? {}), id: editing.id, text: editing.text.trim(), due: new Date(y, mo - 1, d, h, mi).getTime(), repeat: editing.repeat, done: false });
      editing = null;
    } catch (e) { fail(e); }
  }
  async function complete(r: Reminder) { await api.doneReminder(r.id).catch(fail); }
  async function reopen(r: Reminder) {
    await api.saveReminder({ ...r, done: false, due: Math.max(r.due, Date.now() + 60_000) }).catch(fail);
  }
  async function remove(r: Reminder) {
    const copy = $state.snapshot(r);
    await api.deleteReminder(r.id).catch(fail);
    toast("Reminder deleted.", { action: { label: "Undo", run: () => api.saveReminder(copy).then(() => {}).catch(fail) } });
  }

  // timers
  const left = (t: (typeof db.timers)[number]) =>
    t.kind === "stopwatch" ? (t.state === "running" ? t.elapsedMs + now - t.startedAt : t.elapsedMs)
      : t.state === "running" ? t.endAt - now : t.state === "finished" ? 0 : t.remainingMs;
  const pct = (t: (typeof db.timers)[number]) => (t.kind === "timer" && t.totalMs ? Math.max(0, Math.min(100, (100 * left(t)) / t.totalMs)) : 0);
  const start = (min: number) => api.createTimer(label, min).then(() => (label = "")).catch(fail);
  function startCustom() {
    const m = parseFloat(custom.replace(",", "."));
    if (!(m > 0)) { toast("Enter minutes, like 12 or 7.5.", { error: true }); return; }
    start(m).then(() => (custom = ""));
  }
</script>

<div class="page">
  <div class="page-head"><h1>Reminders &amp; Timers</h1></div>
  <div class="cols">
    <section class="col scroll">
      <div class="card">
        <h2>New reminder</h2>
        <ReminderForm onsaved={(m) => toast(m)} />
      </div>

      <div class="tabs">
        <button class:on={tab === "today"} onclick={() => (tab = "today")}>Today ({today.length})</button>
        <button class:on={tab === "upcoming"} onclick={() => (tab = "upcoming")}>Upcoming ({upcoming.length})</button>
        <button class:on={tab === "done"} onclick={() => (tab = "done")}>Done ({done.length})</button>
      </div>

      <div class="card list">
        {#each shown as r (r.id)}
          {#if editing?.id === r.id}
            <div class="col editbox">
              <input type="text" bind:value={editing.text} />
              <div class="row wrap">
                <input type="date" bind:value={editing.date} style="width:auto" />
                <input type="time" bind:value={editing.time} style="width:auto" />
                <select bind:value={editing.repeat} style="width:auto">
                  <option value="none">Never repeat</option><option value="daily">Daily</option><option value="weekdays">Weekdays</option>
                  <option value="weekly">Weekly</option><option value="monthly">Monthly</option>
                </select>
                <button class="primary" onclick={saveEdit}>Save</button><button onclick={() => (editing = null)}>Cancel</button>
              </div>
            </div>
          {:else}
            <div class="item" style="cursor:default">
              {#if r.done}
                <button class="icon ghost" title="Mark not done" onclick={() => reopen(r)}><Undo2 size={16} /></button>
              {:else}
                <button class="icon ghost" title="Done" onclick={() => complete(r)}><Check size={17} /></button>
              {/if}
              <div class="grow">
                <div class:strike={r.done}>{r.text}</div>
                <div class="muted small">
                  <span class:late={!r.done && r.due < now}>{fmtWhen(r.due, now)}</span>
                  {#if REPEATS[r.repeat]}<span class="badge">↻ {REPEATS[r.repeat]}</span>{/if}
                  {#if !r.done && r.due < now}<span class="badge warn">overdue</span>{/if}
                </div>
              </div>
              {#if !r.done}<button class="icon ghost" title="Edit" onclick={() => startEdit(r)}><Pencil size={15} /></button>{/if}
              <button class="icon ghost" title="Delete" onclick={() => remove(r)}><Trash2 size={15} /></button>
            </div>
          {/if}
        {:else}
          <div class="empty">
            {#if tab === "today"}<strong>Nothing due today.</strong>Add a reminder above, or press <kbd>{db.settings.hotkeys.qreminder}</kbd> anywhere.
            {:else if tab === "upcoming"}<strong>No upcoming reminders.</strong>
            {:else}<strong>Nothing completed yet.</strong>{/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="col scroll">
      <div class="card">
        <h2>Timers</h2>
        <input type="text" placeholder="Label (optional) — e.g. Tea" bind:value={label} />
        <div class="row wrap" style="margin-top:8px">
          {#each [5, 10, 15, 25, 30, 60] as m}<button onclick={() => start(m)}>{m} min</button>{/each}
        </div>
        <div class="row" style="margin-top:8px">
          <input type="text" placeholder="Custom minutes" bind:value={custom} onkeydown={(e) => e.key === "Enter" && startCustom()} style="max-width:150px" />
          <button onclick={startCustom}>Start</button>
          <button class="right" onclick={() => api.createTimer(label, 0, true).then(() => (label = "")).catch(fail)}>Stopwatch</button>
        </div>
      </div>

      {#each db.timers as t (t.id)}
        <div class="card timer" class:fin={t.state === "finished"}>
          <div class="row">
            <strong class="ellipsis">{t.label || (t.kind === "stopwatch" ? "Stopwatch" : "Timer")}</strong>
            <button class="icon ghost right" title="Remove" onclick={() => api.removeTimer(t.id)}><X size={15} /></button>
          </div>
          <div class="clock">{t.state === "finished" ? "Done!" : fmtClock(left(t))}</div>
          {#if t.kind === "timer"}<div class="progress"><div style="width:{pct(t)}%"></div></div>{/if}
          <div class="row wrap">
            {#if t.state === "running"}<button onclick={() => api.pauseTimer(t.id)}><Pause size={14} /> Pause</button>
            {:else if t.state === "paused"}<button class="primary" onclick={() => api.resumeTimer(t.id)}><Play size={14} /> Resume</button>{/if}
            <button onclick={() => api.resetTimer(t.id)}><RotateCcw size={14} /> Reset</button>
            {#if t.kind === "timer"}<button onclick={() => api.addTimer(t.id, 5)}>+5 min</button>{/if}
          </div>
        </div>
      {:else}
        <div class="empty">No timers running.<br />Press a preset above to start one — it keeps running when the window is hidden.</div>
      {/each}
    </section>
  </div>
</div>

<style>
  .cols { flex: 1; min-height: 0; display: grid; grid-template-columns: 1.4fr 1fr; gap: 16px; }
  .cols > section { padding-right: 4px; gap: 12px; }
  .strike { text-decoration: line-through; color: var(--muted); }
  .late { color: var(--danger); }
  .editbox { padding: 8px; }
  .clock { font-size: 34px; font-weight: 600; font-variant-numeric: tabular-nums; margin: 4px 0; }
  .timer { display: flex; flex-direction: column; gap: 8px; }
  .timer.fin { border-color: var(--ok); }
</style>
