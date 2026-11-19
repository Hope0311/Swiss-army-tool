<script lang="ts">
  import AlarmClock from "lucide-svelte/icons/alarm-clock";
  import { api, msg, type Repeat } from "../../lib/ipc";
  import { parseReminder, describeDue } from "../../lib/reminderParser";
  import { autofocus } from "../../lib/util";

  let { onsaved, oncancel, compact = false }: { onsaved: (text: string) => void; oncancel?: () => void; compact?: boolean } = $props();

  let input = $state("");
  let repeat = $state<Repeat>("none");
  let pickDay = $state<"today" | "tomorrow">("today");
  let pickTime = $state("");
  let error = $state("");

  const now = () => new Date();
  const parsed = $derived(parseReminder(input, now()));

  /** Final due time: parsed from the text, else from the manual picker. */
  const due = $derived.by(() => {
    if (parsed.due) return parsed.due;
    if (!pickTime) return null;
    const [h, m] = pickTime.split(":").map(Number);
    const base = parsed.day ?? now();
    const d = new Date(base.getFullYear(), base.getMonth(), base.getDate() + (parsed.day ? 0 : pickDay === "tomorrow" ? 1 : 0), h, m);
    return d;
  });

  async function save() {
    error = "";
    if (!parsed.text) { error = "Type what to be reminded about."; return; }
    if (!due) { error = "Pick a time."; return; }
    try {
      await api.saveReminder({ text: parsed.text, due: due.getTime(), repeat });
      onsaved(`Reminder set for ${describeDue(due)}`);
      input = ""; pickTime = ""; repeat = "none";
    } catch (e) { error = msg(e); }
  }
  function onkey(e: KeyboardEvent) {
    if (e.key === "Enter") { e.preventDefault(); save(); }
    else if (e.key === "Escape" && oncancel) { e.preventDefault(); oncancel(); }
  }
</script>

<div class="form" class:compact role="presentation" onkeydown={onkey}>
  <input use:autofocus type="text" bind:value={input} placeholder='e.g. "in 20m check booking", "3pm call Ahmad", "tomorrow 9am send report"' />
  <div class="row wrap">
    {#if due}
      <span class="badge ok-badge"><AlarmClock size={13} /> {describeDue(due)}</span>
    {:else if input.trim()}
      <span class="muted small">No time found. Pick one:</span>
      {#if !parsed.day}
        <select bind:value={pickDay} style="width:auto"><option value="today">Today</option><option value="tomorrow">Tomorrow</option></select>
      {/if}
      <input type="time" bind:value={pickTime} style="width:auto" />
    {:else}
      <span class="muted small">Say when, in plain English. <kbd>Enter</kbd> saves.</span>
    {/if}
    <span class="right row">
      <span class="muted small">Repeat</span>
      <select bind:value={repeat} style="width:auto">
        <option value="none">Never</option><option value="daily">Daily</option><option value="weekdays">Weekdays</option>
        <option value="weekly">Weekly</option><option value="monthly">Monthly</option>
      </select>
      <button class="primary" onclick={save}>Set reminder</button>
    </span>
  </div>
  {#if parsed.text && due}<div class="muted small">“{parsed.text}”</div>{/if}
  {#if error}<div class="small" style="color:var(--danger)">{error}</div>{/if}
</div>

<style>
  .form { display: flex; flex-direction: column; gap: 12px; }
  .compact { padding: 16px 16px; }
  .ok-badge { display: inline-flex; align-items: center; gap: var(--s-1); background: var(--accent-soft); color: var(--accent-ink); font-size: var(--t-sm); padding: var(--s-1) var(--s-3); }
</style>
