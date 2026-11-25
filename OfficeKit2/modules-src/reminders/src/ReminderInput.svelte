<script lang="ts">
  // One text box with a live preview of what was understood ("Friday 28 Nov, 10:00 AM"). Enter saves.
  import { onMount } from "svelte";
  import { parseReminder } from "../../_shared/reminderParser";
  import { describeLong, describeDay, type Repeat } from "../../_shared/when";
  import { errMsg } from "../../_shared/data";
  import { createReminder } from "./lib/store";

  let { onsaved, compact = false }: { onsaved: (message: string) => void; compact?: boolean } = $props();

  let input = $state("");
  let repeat = $state<Repeat>("none");
  let pickTime = $state("");
  let error = $state("");
  let box: HTMLInputElement | undefined = $state();
  let busy = false;

  const parsed = $derived(parseReminder(input, new Date()));
  /** The time from the words, or else the day that was understood plus the time picked by hand. */
  const due = $derived.by(() => {
    if (parsed.due) return parsed.due;
    if (!pickTime) return null;
    const [h, m] = pickTime.split(":").map(Number);
    const base = parsed.day ?? new Date();
    const d = new Date(base.getFullYear(), base.getMonth(), base.getDate(), h, m);
    if (!parsed.day && d.getTime() <= Date.now()) d.setDate(d.getDate() + 1);
    return d;
  });

  export function focus() {
    box?.focus();
  }

  async function save() {
    if (busy) return;
    error = "";
    if (!parsed.text) return void (error = "Type what to be reminded about.");
    if (!due) return void (error = "Say when: for example “3pm”, “in 20m” or “fri 10am”.");
    busy = true;
    try {
      await createReminder(parsed.text, due.getTime(), repeat);
      onsaved(`Reminder set for ${describeLong(due)}`);
      input = "";
      pickTime = "";
      repeat = "none";
    } catch (e) {
      error = errMsg(e, "Couldn't save the reminder.");
    } finally {
      busy = false;
    }
  }

  function onkey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      save();
    }
  }
  onMount(() => box?.focus());
</script>

<div class="col" class:compact role="presentation" onkeydown={onkey}>
  <input id="reminder-input" bind:this={box} type="text" bind:value={input} placeholder="e.g. “in 20m check booking”, “3pm call Ahmad”, “tomorrow 9am send report”" autocomplete="off" />
  <div class="row wrap">
    {#if due}
      <span class="badge primary" id="preview">{describeLong(due)}</span>
      {#if parsed.text}<span class="muted small ellipsis">“{parsed.text}”</span>{/if}
    {:else if input.trim()}
      <span class="muted small">No time found{parsed.day ? ` (${describeDay(parsed.day)})` : ""}. Pick one:</span>
      <input type="time" bind:value={pickTime} aria-label="Time" />
    {:else}
      <span class="muted small">Say when, in plain English. <kbd>Enter</kbd> saves.</span>
    {/if}
    <span class="right row">
      <select bind:value={repeat} aria-label="Repeat">
        <option value="none">Never repeat</option>
        <option value="daily">Daily</option>
        <option value="weekdays">Weekdays</option>
        <option value="weekly">Weekly</option>
        <option value="monthly">Monthly</option>
        <option value="yearly">Yearly</option>
      </select>
      <button class="primary" onclick={save}>Set reminder</button>
    </span>
  </div>
  {#if error}<div class="small err" id="error">{error}</div>{/if}
</div>

<style>
  .wrap {
    flex-wrap: wrap;
  }
  .err {
    color: var(--ok-danger);
  }
  .compact {
    padding: 14px 16px;
  }
</style>
