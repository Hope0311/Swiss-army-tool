// The hidden page. OfficeKit starts it for:
//   * a typed command in Quick Search: `td send report fri` adds a task, no window
//   * the Done button on a task's alert, when no To-do page is open
// It does the one job, then says it is done and OfficeKit closes it.

import { errMsg } from "../../_shared/data";
import { describeUnderstood, parseQuickAdd } from "./lib/model";
import { add, handleAction } from "./lib/store";

async function typed(text: string) {
  if (!text.trim()) return ok.ui.toast("Type a task, for example: td send report fri");
  const u = parseQuickAdd(text);
  const t = await add(text);
  if (t) await ok.ui.toast(`Task added: ${t.title}${t.due ? ` (${describeUnderstood(u).toLowerCase()})` : ""}`);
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

ok.on("command", (p: { commandId?: string; text?: string }) => run(() => typed(p.text ?? "")));
ok.on("schedule.action", (p: { jobId: string; actionId: string }) => run(() => handleAction(p.jobId, p.actionId)));
