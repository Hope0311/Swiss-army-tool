<script lang="ts">
  import Icon from "../../_shared/Icon.svelte";
  import { onMount, tick } from "svelte";
  import { errMsg } from "../../_shared/data";
  import { fmtWhen } from "../../_shared/util";
  import { fromParts, ymdOf } from "../../_shared/when";
  import { QUICK_TIMES, applyFilter, changedIds, counts, describeUnderstood, dueLabel, emptyData, isFiltering, isOverdue, mergePicks, monthCells, moveBefore, moveByKey, noFilter, parseQuickAdd, quickDates, tasksByDay, viewTasks, type Data, type Task, type View } from "./lib/model";
  import { add, change, clearAllDone, handleAction, load, sync, toggleDone } from "./lib/store";

  let data = $state.raw<Data>(emptyData());
  let view = $state<View>("today");
  let input = $state("");
  let remind = $state(false);
  let box: HTMLInputElement | undefined = $state();
  let now = $state(new Date());
  let loaded = $state(false);
  let message = $state<{ text: string; undo?: () => void; error?: boolean } | null>(null);
  let messageTimer: ReturnType<typeof setTimeout>;
  let editing = $state<string | null>(null);
  let confirming = $state<string | null>(null);
  let dragId = $state<string | null>(null);
  let overId = $state<string | null>(null);
  let focusId = $state<string | null>(null);

  // quick pickers under the add box
  let pDue = $state<string | undefined>();
  let pTime = $state<string | undefined>();
  let pStar = $state(false);
  // how the tasks are shown
  let mode = $state<"list" | "calendar">("list");
  let filter = $state(noFilter());
  let cal = $state({ y: new Date().getFullYear(), m: new Date().getMonth() });
  let sel = $state(ymdOf(new Date()));
  let calDrag = $state<string | null>(null);
  let calOver = $state<string | null>(null);

  const filtering = $derived(isFiltering(filter));
  const shown = $derived(applyFilter(viewTasks(data.tasks, view, now), filter, now));
  const count = $derived(counts(data.tasks, now));
  const understood = $derived(mergePicks(parseQuickAdd(input, now), { due: pDue, time: pTime, star: pStar }, now));
  const hasPicks = $derived(pDue !== undefined || pTime !== undefined || pStar);
  const dates = $derived(quickDates(now));
  const cells = $derived(monthCells(cal.y, cal.m));
  const byDay = $derived(tasksByDay(applyFilter(data.tasks, filter, now)));
  const dayList = $derived(byDay.get(sel) ?? []);
  const rowIds = $derived(mode === "list" ? shown.map((t) => t.id) : dayList.map((t) => t.id));
  const todayYmd = $derived(ymdOf(now));
  const monthName = $derived(new Date(cal.y, cal.m, 1).toLocaleDateString(undefined, { month: "long", year: "numeric" }));
  const canReorder = $derived(mode === "list" && (view === "today" || view === "all"));
  const VIEWS: { id: View; label: string }[] = [
    { id: "today", label: "Today" },
    { id: "upcoming", label: "Upcoming" },
    { id: "all", label: "All" },
    { id: "done", label: "Done" },
  ];

  function say(text: string, opts: { undo?: () => void; error?: boolean } = {}) {
    message = { text, ...opts };
    clearTimeout(messageTimer);
    messageTimer = setTimeout(() => (message = null), opts.undo ? 10000 : 4000);
  }
  const fail = (e: unknown) => say(errMsg(e), { error: true });

  async function refresh(full = false) {
    try {
      data = full ? await sync() : await load();
      now = new Date();
    } catch (e) {
      fail(e);
    } finally {
      loaded = true;
    }
  }

  /** Undo = put the whole list back as it was, then tell the rest of OfficeKit. */
  function undoTo(before: Task[]) {
    return () => change(changedIds(data.tasks, before), () => before).then((d) => ((data = d), (message = null))).catch(fail);
  }

  const pick = <T,>(cur: T | undefined, v: T): T | undefined => (cur === v ? undefined : v);

  async function addTask() {
    if (!input.trim()) return;
    try {
      const t = await add(input, remind, { due: pDue, time: pTime, star: pStar });
      if (!t) return;
      input = "";
      remind = false;
      pDue = pTime = undefined;
      pStar = false;
      if (t.due) sel = t.due;
      await refresh();
      if (view === "done") view = "today";
      if (filtering) filter = noFilter();
      focusId = t.id;
      setTimeout(() => (focusId = null), 1500);
    } catch (e) {
      fail(e);
    }
  }

  async function tick1(t: Task) {
    const before = $state.snapshot(data.tasks) as Task[];
    try {
      data = await toggleDone(t.id, !t.done);
      say(t.done ? "Moved back to your list." : "Marked done.", { undo: undoTo(before) });
    } catch (e) {
      fail(e);
    }
  }

  async function star(t: Task) {
    data = await change([t.id], (l) => l.map((x) => (x.id === t.id ? { ...x, star: !x.star } : x))).catch((e) => (fail(e), data));
  }

  async function removeTask(t: Task) {
    const before = $state.snapshot(data.tasks) as Task[];
    confirming = null;
    try {
      data = await change([t.id], (l) => l.filter((x) => x.id !== t.id));
      say("Task deleted.", { undo: undoTo(before) });
    } catch (e) {
      fail(e);
    }
  }

  async function clearDone() {
    const before = $state.snapshot(data.tasks) as Task[];
    data = await clearAllDone().catch((e) => (fail(e), data));
    say("Done tasks cleared.", { undo: undoTo(before) });
  }

  async function saveField(t: Task, patch: Partial<Task>) {
    data = await change([t.id], (l) =>
      l.map((x) => {
        if (x.id !== t.id) return x;
        const n = { ...x, ...patch };
        if (!n.due) n.time = null;
        if (!n.time) n.remind = false;
        return n;
      }),
    ).catch((e) => (fail(e), data));
  }

  // ---- order: drag with the mouse, or Alt+Up / Alt+Down
  async function dropOn(targetId: string | null) {
    const id = dragId;
    dragId = overId = null;
    if (!id || !canReorder) return;
    const visible = shown.map((t) => t.id);
    // dropping "before" a task that is hidden in this view can't happen; dropping on the empty end means after the last shown one
    const before = targetId;
    data = await change([], (l) => moveBefore(l, id, before)).catch((e) => (fail(e), data));
    void visible;
  }

  async function onRowKey(e: KeyboardEvent, t: Task) {
    const ids = rowIds;
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) return;
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      const dir = e.key === "ArrowUp" ? -1 : 1;
      if (e.altKey && canReorder) {
        data = await change([], (l) => moveByKey(l, ids, t.id, dir as -1 | 1)).catch((er) => (fail(er), data));
        await tick();
      }
      const next = ids[ids.indexOf(t.id) + dir];
      document.getElementById("t-" + (e.altKey ? t.id : next))?.focus();
    } else if (e.key === " ") {
      e.preventDefault();
      tick1(t);
    } else if (e.key === "Enter") {
      e.preventDefault();
      editing = editing === t.id ? null : t.id;
    } else if (e.key === "Delete") {
      e.preventDefault();
      confirming = t.id;
    } else if (e.key.toLowerCase() === "s") {
      star(t);
    }
  }

  async function openItem(id: string) {
    const tid = id.startsWith("task:") ? id.slice(5) : id;
    const t = data.tasks.find((x) => x.id === tid);
    if (!t) return;
    mode = "list";
    filter = noFilter();
    view = t.done ? "done" : "all";
    editing = tid;
    await tick();
    document.getElementById("t-" + tid)?.scrollIntoView({ block: "center" });
  }

  // ---- calendar
  function goMonth(delta: number) {
    const d = new Date(cal.y, cal.m + delta, 1);
    cal = { y: d.getFullYear(), m: d.getMonth() };
  }
  function goToday() {
    const d = new Date();
    cal = { y: d.getFullYear(), m: d.getMonth() };
    sel = ymdOf(d);
  }
  async function dropOnDay(ymd: string) {
    const id = calDrag;
    calDrag = calOver = null;
    const t = data.tasks.find((x) => x.id === id);
    if (t && t.due !== ymd) {
      await saveField(t, { due: ymd });
      sel = ymd;
    }
  }
  const dayNum = (ymd: string) => Number(ymd.slice(8));
  const dayLabel = (ymd: string) => new Date(Number(ymd.slice(0, 4)), Number(ymd.slice(5, 7)) - 1, dayNum(ymd)).toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  const WEEK = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

  onMount(() => {
    refresh(true).then(() => ok.ready());
    const offs = [
      ok.on("todo.changed", () => refresh()),
      ok.on("schedule.action", async (p: { jobId: string; actionId: string }) => {
        await handleAction(p.jobId, p.actionId).catch(fail);
        await refresh();
      }),
      ok.on("command", (p: { itemId?: string }) => (p.itemId ? openItem(p.itemId) : box?.focus())),
    ];
    const clock = setInterval(() => (now = new Date()), 60000);
    const onVis = () => !document.hidden && refresh(true);
    document.addEventListener("visibilitychange", onVis);
    box?.focus();
    return () => {
      offs.forEach((f) => f());
      clearInterval(clock);
      document.removeEventListener("visibilitychange", onVis);
    };
  });
</script>

{#snippet taskRow(t: Task, drag: boolean)}
  <li
    id={"t-" + t.id}
    class="task"
    role="option"
    aria-selected={editing === t.id}
    class:late={isOverdue(t, now)}
    class:over={overId === t.id}
    class:focus={focusId === t.id}
    class:isdone={t.done}
    tabindex="0"
    draggable={drag && canReorder && editing !== t.id}
    ondragstart={() => drag && (dragId = t.id)}
    ondragend={() => (dragId = overId = null)}
    ondragover={(e) => drag && dragId && canReorder && (e.preventDefault(), e.stopPropagation(), (overId = t.id))}
    ondrop={(e) => drag && (e.stopPropagation(), dropOn(t.id))}
    onkeydown={(e) => onRowKey(e, t)}
  >
    <div class="row line">
      <input type="checkbox" checked={t.done} onchange={() => tick1(t)} aria-label={t.done ? "Mark not done" : "Mark done"} />
      <button class="ghost icon star" class:on={t.star} title="Important" aria-label="Important" aria-pressed={t.star} onclick={() => star(t)}><Icon name={t.star ? "star-fill" : "star"} /></button>
      <span class="grow title" ondblclick={() => (editing = editing === t.id ? null : t.id)} role="presentation">{t.title}</span>
      {#if t.due}<span class="badge" class:danger={isOverdue(t, now)}>{dueLabel(t, now)}</span>{/if}
      {#if t.remind && !t.done}<span class="badge" title="You'll get an alert" role="img" aria-label="You'll get an alert"><Icon name="bell" size={13} /></span>{/if}
      <button class="ghost icon" title="Edit (Enter)" aria-label="Edit" onclick={() => (editing = editing === t.id ? null : t.id)}><Icon name="edit" /></button>
      <button class="ghost icon" title="Delete" aria-label="Delete" onclick={() => (confirming = t.id)}><Icon name="trash" /></button>
    </div>
    {#if confirming === t.id}
      <div class="row confirm">
        <span>Delete “{t.title.slice(0, 40)}”?</span>
        <button class="danger" onclick={() => removeTask(t)}>Delete</button>
        <button onclick={() => (confirming = null)}>Keep it</button>
      </div>
    {/if}
    {#if editing === t.id}
      <div class="col edit">
        <input type="text" value={t.title} aria-label="Title" onchange={(e) => e.currentTarget.value.trim() && saveField(t, { title: e.currentTarget.value.trim() })} />
        <textarea rows="3" placeholder="Notes" aria-label="Notes" value={t.notes} onchange={(e) => saveField(t, { notes: e.currentTarget.value })}></textarea>
        <div class="row wrapping">
          <label class="check">Due <input type="date" value={t.due ?? ""} onchange={(e) => saveField(t, { due: e.currentTarget.value || null })} /></label>
          <label class="check">at <input type="time" value={t.time ?? ""} disabled={!t.due} onchange={(e) => saveField(t, { time: e.currentTarget.value || null })} /></label>
          <label class="check"><input type="checkbox" checked={t.remind} disabled={!t.time} onchange={(e) => saveField(t, { remind: e.currentTarget.checked })} /> Remind me</label>
          <button class="right" onclick={() => (editing = null)}>Close</button>
        </div>
        <div class="muted small">Created {fmtWhen(t.created)}{t.completed ? ` · done ${fmtWhen(t.completed)}` : ""}</div>
      </div>
    {/if}
  </li>
{/snippet}

<div class="page">
  <div class="row">
    <h1 class="grow">To-do</h1>
    <span class="muted small">Quick add from anywhere: <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>D</kbd></span>
  </div>

  <div class="card add">
    <div class="row">
      <input id="add-input" bind:this={box} type="text" class="grow" bind:value={input} placeholder="Add a task… e.g. “send report fri” or “call Sam tomorrow 3pm”" autocomplete="off" onkeydown={(e) => e.key === "Enter" && addTask()} />
      <button class="primary" onclick={addTask}>Add</button>
    </div>
    <div class="row wrapping picks" role="group" aria-label="Quick pick a date, time and importance">
      <span class="muted small label">Date</span>
      {#each dates as d}
        <button class="chip" class:on={pDue === d.ymd} aria-pressed={pDue === d.ymd} onclick={() => (pDue = pick(pDue, d.ymd))}>{d.label}</button>
      {/each}
      <input type="date" class="small-input" aria-label="Pick another date" value={pDue ?? ""} onchange={(e) => (pDue = e.currentTarget.value || undefined)} />
      <span class="sep"></span>
      <span class="muted small label">Time</span>
      {#each QUICK_TIMES as t}
        <button class="chip" class:on={pTime === t.hm} aria-pressed={pTime === t.hm} onclick={() => (pTime = pick(pTime, t.hm))}>{t.label}</button>
      {/each}
      <input type="time" class="small-input" aria-label="Pick another time" value={pTime ?? ""} onchange={(e) => (pTime = e.currentTarget.value || undefined)} />
      <span class="sep"></span>
      <button class="chip" class:on={pStar} aria-pressed={pStar} onclick={() => (pStar = !pStar)}><Icon name={pStar ? "star-fill" : "star"} size={14} /> Important</button>
      {#if hasPicks}<button class="ghost" onclick={() => ((pDue = pTime = undefined), (pStar = false))}>Clear</button>{/if}
    </div>
    <div class="row small">
      {#if input.trim()}
        <span class="badge primary" id="understood">{describeUnderstood(understood, now)}</span>
        {#if understood.time}<label class="check"><input type="checkbox" bind:checked={remind} /> Remind me at that time</label>{/if}
      {:else if hasPicks}
        <span class="badge primary">{describeUnderstood(understood, now)}</span><span class="muted">Now type the task.</span>
      {:else}
        <span class="muted">Type a task, then tap a date, time or Important, or just write it in plain English. <kbd>Enter</kbd> adds it.</span>
      {/if}
    </div>
  </div>

  <div class="row wrapping bar">
    <div class="row seg" role="group" aria-label="View">
      <button class="chip" class:on={mode === "list"} aria-pressed={mode === "list"} onclick={() => (mode = "list")}>List</button>
      <button class="chip" class:on={mode === "calendar"} aria-pressed={mode === "calendar"} onclick={() => (mode = "calendar")}>Calendar</button>
    </div>
    <input type="search" class="grow find" placeholder="Filter tasks…" aria-label="Filter tasks" bind:value={filter.q} />
    <button class="chip" class:on={filter.star} aria-pressed={filter.star} onclick={() => (filter.star = !filter.star)}><Icon name={filter.star ? "star-fill" : "star"} size={14} /> Important</button>
    <button class="chip" class:on={filter.overdue} aria-pressed={filter.overdue} onclick={() => (filter.overdue = !filter.overdue)}>Overdue</button>
    {#if filtering}<button class="ghost" onclick={() => (filter = noFilter())}>Clear filter</button>{/if}
  </div>

  {#if mode === "list"}
    <div class="body">
      <nav class="tabs col" aria-label="Views">
        {#each VIEWS as v}
          <button class="chip tab" class:on={view === v.id} onclick={() => (view = v.id)}><span>{v.label}</span><span class="badge">{count[v.id]}</span></button>
        {/each}
        {#if view === "done" && count.done}<button class="ghost" onclick={clearDone}>Clear done</button>{/if}
      </nav>

      <div class="card list-wrap scroll">
        <ul class="tasks" role="listbox" aria-label="Tasks" ondragover={(e) => canReorder && dragId && (e.preventDefault(), (overId = "__end"))} ondrop={() => overId === "__end" && dropOn(null)}>
          {#each shown as t (t.id)}
            {@render taskRow(t, true)}
          {:else}
            <li class="empty">
              {#if !loaded}Loading…
              {:else if filtering}<strong>Nothing matches the filter.</strong>
              {:else if view === "today"}<strong>Nothing for today.</strong>Add a task above, or give one a date.
              {:else if view === "upcoming"}<strong>Nothing coming up.</strong>Tasks with a later date show here.
              {:else if view === "all"}<strong>No tasks yet.</strong>Type one above and press Enter.
              {:else}<strong>Nothing done yet.</strong>{/if}
            </li>
          {/each}
        </ul>
        {#if canReorder && shown.length > 1}<div class="muted small hint">Drag to reorder, or <kbd>Alt</kbd>+<kbd>↑</kbd>/<kbd>↓</kbd>. <kbd>Space</kbd> ticks it done.</div>{/if}
      </div>
    </div>
  {:else}
    <div class="body cal-body">
      <div class="card calendar">
        <div class="row cal-head">
          <button class="ghost icon" aria-label="Previous month" onclick={() => goMonth(-1)}><Icon name="left" /></button>
          <h2 class="grow">{monthName}</h2>
          <button onclick={goToday}>Today</button>
          <button class="ghost icon" aria-label="Next month" onclick={() => goMonth(1)}><Icon name="right" /></button>
        </div>
        <div class="dow">{#each WEEK as w}<span>{w}</span>{/each}</div>
        <div class="grid" style:grid-template-rows={`repeat(${cells.length / 7}, minmax(0, 1fr))`}>
          {#each cells as ymd (ymd)}
            {@const items = byDay.get(ymd) ?? []}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div
              class="cell"
              class:other={Number(ymd.slice(5, 7)) - 1 !== cal.m}
              class:today={ymd === todayYmd}
              class:sel={ymd === sel}
              class:drop={calOver === ymd}
              onclick={() => (sel = ymd)}
              ondblclick={() => ((pDue = ymd), box?.focus())}
              ondragover={(e) => calDrag && (e.preventDefault(), (calOver = ymd))}
              ondrop={() => dropOnDay(ymd)}
            >
              <button class="num" aria-label={dayLabel(ymd)} aria-pressed={ymd === sel} onclick={(e) => (e.stopPropagation(), (sel = ymd))}>{dayNum(ymd)}</button>
              {#each items.slice(0, 3) as t (t.id)}
                <button
                  class="pill"
                  class:isdone={t.done}
                  class:late={isOverdue(t, now)}
                  draggable="true"
                  title={t.title}
                  ondragstart={() => (calDrag = t.id)}
                  ondragend={() => (calDrag = calOver = null)}
                  onclick={(e) => (e.stopPropagation(), (sel = ymd), (editing = t.id))}
                >{#if t.star}<Icon name="star-fill" size={11} />{/if}{#if t.time}<span class="t">{t.time}</span>{/if}<span class="ellipsis">{t.title}</span></button>
              {/each}
              {#if items.length > 3}<button class="more" onclick={(e) => (e.stopPropagation(), (sel = ymd))}>+{items.length - 3} more</button>{/if}
            </div>
          {/each}
        </div>
      </div>

      <div class="card list-wrap scroll day">
        <h2>{dayLabel(sel)}</h2>
        <ul class="tasks" role="listbox" aria-label="Tasks on this day">
          {#each dayList as t (t.id)}
            {@render taskRow(t, false)}
          {:else}
            <li class="empty"><strong>Nothing on this day.</strong>Double-click a day to give the next new task that date.</li>
          {/each}
        </ul>
        <div class="muted small hint">Drag a task onto another day to move it.</div>
      </div>
    </div>
  {/if}

  {#if message}
    <div class="toast" class:bad={message.error} role="status">
      <span>{message.text}</span>
      {#if message.undo}<button class="ghost" id="undo" onclick={() => message?.undo?.()}>Undo</button>{/if}
    </div>
  {/if}
</div>

<style>
  .add {
    display: flex;
    flex-direction: column;
    gap: var(--ok-s2);
  }
  .picks {
    gap: 6px;
    align-items: center;
  }
  .label {
    min-width: 32px;
  }
  .sep {
    width: 1px;
    align-self: stretch;
    background: var(--ok-line);
    margin: 0 var(--ok-s1);
  }
  .small-input {
    width: auto;
    flex: none;
  }
  .bar {
    gap: var(--ok-s2);
  }
  .seg {
    gap: 4px;
  }
  .find {
    min-width: 140px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 170px 1fr;
    gap: var(--ok-s3);
  }
  .cal-body {
    grid-template-columns: minmax(0, 1fr) minmax(260px, 340px);
  }
  .tabs {
    align-items: stretch;
  }
  .tab {
    justify-content: space-between;
  }
  .list-wrap {
    padding: var(--ok-s1);
  }
  .day {
    padding: var(--ok-s2);
  }
  .tasks {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .task {
    border: 1px solid transparent;
    border-radius: var(--ok-radius);
    padding: 4px 8px;
    outline-offset: -2px;
  }
  .task:hover {
    background: var(--ok-panel-2);
  }
  .task.over {
    border-top: 2px solid var(--ok-primary);
  }
  .task.focus {
    background: color-mix(in srgb, var(--ok-primary) 16%, var(--ok-panel));
  }
  .task.isdone .title {
    text-decoration: line-through;
    color: var(--ok-dim);
  }
  .title {
    overflow-wrap: anywhere;
  }
  .star.on {
    color: #e0a000;
  }
  .confirm {
    padding: 4px 0 4px 28px;
    flex-wrap: wrap;
  }
  .edit {
    padding: 6px 0 6px 28px;
  }
  .wrapping {
    flex-wrap: wrap;
  }
  .hint {
    padding: var(--ok-s2);
  }

  /* calendar */
  .calendar {
    display: flex;
    flex-direction: column;
    gap: var(--ok-s2);
    min-height: 0;
    min-width: 0;
  }
  .cal-head h2 {
    margin: 0;
  }
  .dow {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    text-align: center;
    font-size: 12px;
    color: var(--ok-dim);
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 1px;
    background: var(--ok-line);
    border: 1px solid var(--ok-line);
    border-radius: var(--ok-radius);
    overflow: hidden;
  }
  .cell {
    background: var(--ok-panel);
    padding: 2px 3px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    cursor: default;
  }
  .cell.other {
    background: var(--ok-panel-2);
  }
  .cell.other .num {
    color: var(--ok-dim);
  }
  .cell.sel {
    outline: 2px solid var(--ok-primary);
    outline-offset: -2px;
  }
  .cell.drop {
    background: color-mix(in srgb, var(--ok-primary) 16%, var(--ok-panel));
  }
  .num {
    align-self: flex-start;
    border: 0;
    background: transparent;
    padding: 0 5px;
    font-size: 12px;
    border-radius: 99px;
    min-width: 22px;
    line-height: 20px;
  }
  .cell.today .num {
    background: var(--ok-primary);
    color: #fff;
  }
  .pill {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 11px;
    line-height: 16px;
    padding: 0 4px;
    border: 0;
    border-radius: 4px;
    background: color-mix(in srgb, var(--ok-primary) 18%, var(--ok-panel));
    color: var(--ok-text);
    text-align: left;
    min-width: 0;
    width: 100%;
  }
  .pill .t {
    color: var(--ok-dim);
    flex: none;
  }
  .pill.late {
    background: color-mix(in srgb, var(--ok-danger) 22%, var(--ok-panel));
  }
  .pill.isdone {
    text-decoration: line-through;
    opacity: 0.6;
  }
  .more {
    border: 0;
    background: transparent;
    font-size: 11px;
    color: var(--ok-dim);
    text-align: left;
    padding: 0 4px;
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
  @media (max-width: 700px) {
    .body,
    .cal-body {
      grid-template-columns: 1fr;
    }
  }
</style>
