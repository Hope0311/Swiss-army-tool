// The hidden page behind Quick Search's typed command: typing `n buy toner` and pressing Enter saves "buy toner"
// as a new note without opening any window. OfficeKit starts this page, sends {commandId, text}, and closes it
// when we say we're done (or after 10 seconds).

import { saveNewNote } from "./lib/actions";

ok.on("command", async (p: { commandId?: string; text?: string }) => {
  try {
    if (p.commandId === "new-note" && p.text && p.text.trim()) {
      const file = await saveNewNote(p.text);
      if (file) await ok.ui.toast(`Note saved: ${p.text.trim().slice(0, 60)}`);
    }
  } catch (e) {
    await ok.ui.toast((e as { message?: string })?.message ?? "Couldn't save the note.").catch(() => {});
  } finally {
    await ok.done().catch(() => {});
  }
});
