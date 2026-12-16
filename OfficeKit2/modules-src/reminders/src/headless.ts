// The hidden page. OfficeKit starts it for:
//   * a typed command in Quick Search: `r 3pm call Ahmad` (a reminder) or `t 10 tea` (a 10-minute timer)
//   * a button on an alert (Done, +5 min) when no Reminders page is open
// It does the one job, then says it is done and OfficeKit closes it.

import { parseReminder } from "../../_shared/reminderParser";
import { describeLong } from "../../_shared/when";
import { errMsg } from "../../_shared/data";
import { parseTimerText } from "./lib/model";
import { createReminder, createTimer, handleAction } from "./lib/store";

async function typed(commandId: string, text: string) {
  if (commandId === "remind") {
    const p = parseReminder(text, new Date());
    if (!p.text) return ok.ui.toast("Type what to be reminded about, for example: r 3pm call Ahmad");
    if (!p.due) return ok.ui.toast("Say when, for example: r 3pm call Ahmad");
    await createReminder(p.text, p.due.getTime());
    return ok.ui.toast(`Reminder set for ${describeLong(p.due)}`);
  }
  if (commandId === "timer") {
    const t = parseTimerText(text);
    if (!t) return ok.ui.toast("Say how long, for example: t 10 tea (10 minutes)");
    await createTimer(t.label, t.minutes);
    return ok.ui.toast(`Timer started: ${t.label || "Timer"} (${Math.round(t.minutes * 10) / 10} min)`);
  }
}

async function run(job: () => Promise<unknown>) {
  try {
    await job();
  } catch (e) {
    await ok.ui.toast(errMsg(e, "That didn't work.")).catch(() => {});
  } finally {
    await ok.done().catch(() => {});
  }
}

ok.on("command", (p: { commandId?: string; text?: string }) => run(() => typed(p.commandId ?? "", p.text ?? "")));
ok.on("schedule.action", (p: { jobId: string; actionId: string }) => run(() => handleAction(p.jobId, p.actionId)));
