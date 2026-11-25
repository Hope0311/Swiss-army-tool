<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fmtWhen } from "../../_shared/util";
  import { REPEAT_LABEL, type Repeat, ymdOf } from "../../_shared/when";
  import { errMsg } from "../../_shared/data";
  import ReminderInput from "./ReminderInput.svelte";
  import { doneList, emptyData, repeating, timerShown, upcoming, type Data, type Reminder } from "./lib/model";
  import { changeTimer, clearDone, completeReminder, createTimer, deleteReminder, editReminder, handleAction, load, reopenReminder, restoreReminder, sync } from "./lib/store";

  let data = $state.raw<Data>(emptyData());
  let tab = $state<"upcoming" | "repeating" | "done">("upcoming");
  let now = $state(Date.now());
  let loaded = $state(false);
  let message = $state<{ text: string; undo?: () => void; error?: boolean } | null>(null);
  let messageTimer: ReturnType<typeof setTimeout>;
  let editing = $state<{ id: string; text: string; date: string; time: string; repeat: Repeat } | null>(null);
  let label = $state("");
  let custom = $state("");
  let focusId = $state<string | null>(null);
  let input: ReminderInput | undefined = $state();
  let snoozedUntil = $state<Record<string, number>>({});

  const lists = $derived({ upcoming: upcoming(data.reminders), repeating: repeating(data.reminders), done: doneList(data.reminders) });
  const shown = $derived(lists[tab]);
  const running = $derived(data.timers.some((t) => t.state === "running"));

  function say(text: string, opts: { undo?: () => void; error?: boolean } = {}) {
    message = { text, ...opts };
    clearTimeout(messageTimer);
    messageTimer = setTimeout(() => (message = null), opts.undo ? 10000 : 4000);
  }
  const fail = (e: unknown) => say(errMsg(e), { error: true });

  async function refresh(fromDisk = true) {
    try {
      data = fromDisk ? await sync() : await load();
      const jobs = (await ok.schedule.list()) as { id: string; snoozed?: number }[];
      snoozedUntil = Object.fromEntries(jobs.filter((j) => j.snoozed && j.snoozed > Date.now()).map((j) => [j.id, j.snoozed!]));
    } catch (e) {
      fail(e);
    } finally {
      loaded = true;
    }
  }

  // The clock: once a second only while a timer is running, otherwise twice a minute (for "overdue" and times like "Today 15:00").
  $effect(() => {
    const every = running ? 1000 : 30000;
    const t = setInterval(() => (now = Date.now()), every);
    return () => clearInterval(t);
  });

  const pad = (n: number) => String(n).padStart(2, "0");
  function startEdit(r: Reminder) {
    const d = new Date(r.due);
    editing = { id: r.id, text: r.text, date: ymdOf(d), time: `${pad(d.getHours())}:${pad(d.getMinutes())}`, repeat: r.repeat };
  }
  async function saveEdit() {
    if (!editing) return;
    const [y, mo, d] = editing.date.split("-").map(Number);
    const [h, mi] = editing.time.split(":").map(Number);
    if (!y || !editing.time || !editing.text.trim()) return say("Fill in the text, the date and the time.", { error: true });
    try {
      await editReminder(editing.id, { text: editing.text, due: new Date(y, mo - 1, d, h, mi).getTime(), repeat: editing.repeat });
      editing = null;
      await refresh(false);
    } catch (e) {
      fail(e);
    }
  }
  async function complete(r: Reminder) {
    await completeReminder(r.id).catch(fail);
    await refresh(false);
  }
  async function reopen(r: Reminder) {
    await reopenReminder(r.id).catch(fail);
    await refresh(false);
  }
  async function remove(r: Reminder) {
    const copy = { ...r };
    await deleteReminder(r.id).catch(fail);
    await refresh(false);
    say("Reminder deleted.", { undo: () => restoreReminder(copy).then(() => refresh(false)).catch(fail) });
  }
  async function clearAllDone() {
    await clearDone().catch(fail);
    await refresh(false);
  }

  // ---- timers
  const startTimer = (min: number) =>
    createTimer(label, min)
      .then(() => ((label = ""), refresh(false)))
      .catch(fail);
  function startCustom() {
    const m = parseFloat(custom.replace(",", "."));
    if (!(m > 0 && m <= 1440)) return say("Enter minutes, like 12 or 7.5.", { error: true });
    startTimer(m).then(() => (custom = ""));
  }
  const timerAction = (id: string, how: Parameters<typeof changeTimer>[1]) => changeTimer(id, how).then(() => refresh(false)).catch(fail);

  async function openItem(id: string) {
    const rid = id.startsWith("r:") ? id.slice(2) : id;
    const r = data.reminders.find((x) => x.id === rid);
    if (!r) return;
    tab = r.done ? "done" : r.repeat !== "none" ? "repeating" : "upcoming";
    focusId = rid;
    await tick();
    document.getElementById("r-" + rid)?.scrollIntoView({ block: "center" });
    setTimeout(() => (focusId = null), 2500);
  }

  onMount(() => {
    refresh().then(() => ok.ready());
    const offs = [
      ok.on("reminders.changed", () => refresh(false)),
      ok.on("schedule.fired", () => refresh()),
      ok.on("schedule.action", async (p: { jobId: string; actionId: string }) => {
        await handleAction(p.jobId, p.actionId).catch(fail);
        await refresh(false);
      }),
      ok.on("command", (p: { commandId?: string; itemId?: string }) => {
        if (p.itemId) openItem(p.itemId);
        else input?.focus();
      }),
    ];
    const onVis = () => !document.hidden && refresh();
    document.addEventListener("visibilitychange", onVis);
    return () => {
      offs.forEach((f) => f());
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

<div class="page">
  <div class="row">
    <h1 class="grow">Reminders &amp; Timers</h1>
    <span class="muted small">Quick reminder from anywhere: <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd></span>
  </div>
  <div class="cols">
    <section class="col scroll">
      <div class="card">
        <h2>New reminder</h2>
        <ReminderInput bind:this={input} onsaved={(m) => (say(m), refresh(false))} />
      </div>

      <div class="row tabs" role="tablist">
        <button role="tab" class="chip" class:on={tab === "upcoming"} onclick={() => (tab = "upcoming")}>Upcoming ({lists.upcoming.length})</button>
        <button role="tab" class="chip" class:on={tab === "repeating"} onclick={() => (tab = "repeating")}>Repeating ({lists.repeating.length})</button>
        <button role="tab" class="chip" class:on={tab === "done"} onclick={() => (tab = "done")}>Done ({lists.done.length})</button>
        {#if tab === "done" && lists.done.length}<button class="right ghost" onclick={clearAllDone}>Clear done</button>{/if}
      </div>

      <div class="card items">
        {#each shown as r (r.id)}
          {#if editing?.id === r.id}
            <div class="col edit">
              <input type="text" bind:value={editing.text} aria-label="Text" />
              <div class="row wrapping">
                <input type="date" bind:value={editing.date} aria-label="Date" />
                <input type="time" bind:value={editing.time} aria-label="Time" />
                <select bind:value={editing.repeat} aria-label="Repeat">
                  <option value="none">Never repeat</option><option value="daily">Daily</option><option value="weekdays">Weekdays</option>
                  <option value="weekly">Weekly</option><option value="monthly">Monthly</option><option value="yearly">Yearly</option>
                </select>
                <button class="primary" onclick={saveEdit}>Save</button><button onclick={() => (editing = null)}>Cancel</button>
              </div>
            </div>
          {:else}
            <div class="item" class:focus={focusId === r.id} id={"r-" + r.id}>
              {#if r.done}
                <button class="icon ghost" title="Mark not done" aria-label="Mark not done" onclick={() => reopen(r)}>↩</button>
              {:else}
                <button class="icon ghost done-btn" title="Done" aria-label="Done" onclick={() => complete(r)}>✓</button>
              {/if}
              <div class="grow">
                <div class:strike={r.done} class="text">{r.text}</div>
                <div class="muted small">
                  <span class:late={!r.done && r.due < now}>{fmtWhen(r.due, now)}</span>
                  {#if r.repeat !== "none"}<span class="badge">↻ {REPEAT_LABEL[r.repeat]}</span>{/if}
                  {#if !r.done && r.due < now}<span class="badge danger">overdue</span>{/if}
                  {#if snoozedUntil["r:" + r.id]}<span class="badge warn">snoozed until {fmtWhen(snoozedUntil["r:" + r.id], now).replace("Today ", "")}</span>{/if}
                </div>
              </div>
              {#if !r.done}<button class="icon ghost" title="Edit" aria-label="Edit" onclick={() => startEdit(r)}>✎</button>{/if}
              <button class="icon ghost" title="Delete" aria-label="Delete" onclick={() => remove(r)}>🗑</button>
            </div>
          {/if}
        {:else}
          <div class="empty">
            {#if !loaded}Loading…
            {:else if tab === "upcoming"}<strong>Nothing coming up.</strong>Add a reminder above, or press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> anywhere.
            {:else if tab === "repeating"}<strong>No repeating reminders.</strong>Choose “Daily”, “Weekly” and so on when you set one.
            {:else}<strong>Nothing completed yet.</strong>{/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="col scroll">
      <div class="card">
        <h2>Timers</h2>
        <input type="text" placeholder="Label (optional), e.g. Tea" bind:value={label} aria-label="Timer label" />
        <div class="row presets">
          {#each [5, 10, 15, 25, 30, 60] as m}<button onclick={() => startTimer(m)}>{m} min</button>{/each}
        </div>
        <div class="row">
          <input type="text" placeholder="Custom minutes" bind:value={custom} onkeydown={(e) => e.key === "Enter" && startCustom()} style="max-width: 150px" aria-label="Custom minutes" />
          <button onclick={startCustom}>Start</button>
          <button class="right" onclick={() => createTimer(label, 0, true).then(() => ((label = ""), refresh(false))).catch(fail)}>Stopwatch</button>
        </div>
      </div>

      {#each data.timers as t (t.id)}
        <div class="card timer" class:fin={t.kind === "timer" && t.state === "finished"}>
          <div class="row">
            <strong class="ellipsis">{t.label || (t.kind === "stopwatch" ? "Stopwatch" : "Timer")}</strong>
            <button class="icon ghost right" title="Remove" aria-label="Remove" onclick={() => timerAction(t.id, "remove")}>✕</button>
          </div>
          <div class="clock">{timerShown(t, now)}</div>
          {#if t.kind === "timer" && t.totalMs}<div class="bar"><div style="width:{Math.max(0, Math.min(100, (100 * (t.state === 'finished' ? 0 : t.state === 'running' ? Math.max(0, t.endAt - now) : t.remainingMs)) / t.totalMs))}%"></div></div>{/if}
          <div class="row presets">
            {#if t.state === "running"}<button onclick={() => timerAction(t.id, "pause")}>Pause</button>
            {:else if t.state === "paused"}<button class="primary" onclick={() => timerAction(t.id, "resume")}>Resume</button>{/if}
            <button onclick={() => timerAction(t.id, "reset")}>Reset</button>
            {#if t.kind === "timer"}<button onclick={() => timerAction(t.id, "plus1")}>+1 min</button><button onclick={() => timerAction(t.id, "plus5")}>+5 min</button>{/if}
          </div>
        </div>
      {:else}
        <div class="empty">No timers running.<br />Press a preset to start one. It keeps going when OfficeKit is in the background.</div>
      {/each}
    </section>
  </div>

  {#if message}
    <div class="toast" class:bad={message.error} role="status">
      <span>{message.text}</span>
      {#if message.undo}<button class="ghost" onclick={() => (message?.undo?.(), (message = null))}>Undo</button>{/if}
    </div>
  {/if}
</div>

<style>
  .cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1.5fr 1fr;
    gap: var(--ok-s4);
  }
  .cols > section {
    gap: var(--ok-s3);
    padding-right: 4px;
  }
  .tabs {
    flex-wrap: wrap;
  }
  .items {
    padding: var(--ok-s1);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: var(--ok-s2);
    padding: 6px 8px;
    border-radius: var(--ok-radius);
  }
  .item:hover {
    background: var(--ok-panel-2);
  }
  .item.focus {
    background: color-mix(in srgb, var(--ok-primary) 16%, var(--ok-panel));
  }
  .text {
    overflow-wrap: anywhere;
  }
  .strike {
    text-decoration: line-through;
    color: var(--ok-dim);
  }
  .late {
    color: var(--ok-danger);
  }
  .done-btn {
    color: var(--ok-success);
    font-weight: 700;
  }
  .edit {
    padding: var(--ok-s2);
  }
  .wrapping {
    flex-wrap: wrap;
  }
  .presets {
    flex-wrap: wrap;
    margin-top: var(--ok-s2);
  }
  .timer {
    display: flex;
    flex-direction: column;
    gap: var(--ok-s2);
  }
  .timer.fin {
    border-color: var(--ok-success);
  }
  .clock {
    font-size: 34px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .bar {
    height: 6px;
    background: var(--ok-panel-2);
    border-radius: 3px;
    overflow: hidden;
  }
  .bar > div {
    height: 100%;
    background: var(--ok-primary);
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: 16px;
    transform: translateX(-50%);
    background: var(--ok-text);
    color: var(--ok-bg);
    border-radius: var(--ok-radius-lg);
    padding: 8px 14px;
    display: flex;
    align-items: center;
    gap: var(--ok-s3);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.3);
    z-index: 10;
  }
  .toast.bad {
    background: var(--ok-danger);
    color: #fff;
  }
  .toast button {
    color: inherit;
    font-weight: 600;
  }
</style>
