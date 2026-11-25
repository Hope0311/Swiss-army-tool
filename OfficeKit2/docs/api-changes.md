# Module API changes (Phase 2: Notes, Phase 3: Reminders, To-do, Templates, Contacts)

Phase 3 additions are at the **top** (sections P1 to P7). The Phase 2 write-up follows unchanged. Everything is **backward compatible**: `api` stays `1`, and modules written for Phase 1 and 2 run as before.

## Phase 3

### P1. `ok.schedule` and the permission `schedule`

**What was needed.** Reminders must fire on time when the Reminders module isn't open, the main window is closed to the tray, or the module was unloaded for being idle. A module page can't do that (it may not exist), so the timing has to be a **core service**. 1.0 had this in Rust; 2.0 had nothing.

**Change.** `ok.schedule.set / cancel / list`, events `schedule.action` and `schedule.fired`, the core's own alert window, snooze handled by the core, missed jobs grouped, jobs stored in `data\<id>\.core\schedule.json`. Full description in `module-api.md` ("Alerts that fire on time").

**Security.** Every job belongs to the **calling window's module** (from the webview label), so a module can't cancel, list or overwrite another's jobs, whatever it claims (`nosy` 9b to 9e, and the core checks afterwards that Sample's job is untouched). The alert window is drawn **by the core** with plain text only (HTML and script look like text; `nosy` 9g plus a core-side check of the alert window's DOM). It has its **own tiny capability** (`alert.json`: four commands) and can't approve or open modules. The schedule file is outside `ok.files`' reach (`nosy` 13). Alerts of a module that is off or unapproved never fire. The permission text says it plainly: “Show reminders and alerts at times it sets, even when OfficeKit is in the background”. Because of this, **`schedule` implies Windows notifications for its alerts**; a module doesn't need `notify` for that.

### P2. Shared data between modules: `contributes.shares`, `uses`, `ok.share`

**What was needed.** Templates (1.0) suggests names and companies from Contacts when you fill in `{name}` and `{company}`. In 2.0 those are separate, isolated modules.

**Change.** A provider declares `contributes.shares: [{id, title, fields}]` and calls `ok.share.publish(id, rows)`. A consumer lists `"uses": ["module/share"]` and calls `ok.share.get("module/share")`. `uses` entries appear in the permission prompt in plain words and are approved like permissions (stored as `uses:module/share`, so approving one never approves another). `share.changed` is sent to consumers when the provider republishes.

**Security.** The consumer must declare **and** have approval for the exact `module/share`; the provider can only publish what it declares; rows are cut down to the declared fields as limited text (up to 300 characters, 20,000 rows). A provider that is off or missing gives `[]`. Rust tests cover declared / undeclared / unapproved / provider missing / approval for a different share; `nosy` 10a to 10e try them from a real page, and the core reads the file on disk to confirm extra fields were dropped.

### P3. `ok.clipboard.writeHtml(html, text)` (permission `clipboard`)

**What was needed.** Templates in 1.0 copies **formatted and plain text** so pasting into Outlook keeps line breaks and the font. `writeText` can't do that.

**Change.** Puts both on the clipboard. **Security.** The HTML is rebuilt tag by tag in Rust before it is written: `<script>`, `<style>`, `<iframe>`, `<object>`, `<embed>` and form elements are removed with their content, every `on…=` attribute is dropped, and `javascript:`, `vbscript:` and non-image `data:` addresses are dropped even when disguised (`java&#115;cript:`, tabs, newlines, entities). Up to 1 MB. Rust tests cover the disguises; `nosy` 12a/12b.

### P4. `ok.os.email(address, {subject?})` (permission `email`)

**What was needed.** Contacts' “start an email”, as in 1.0.

**Change.** Opens a `mailto:` link in the person's email app (Windows' own handler, no shell involved). **Security.** The address must be **one plain email address**: no names, no second address (`,` or `;`), no `%`, `?`, spaces, quotes or line breaks, and no other kind of link (`javascript:`, `file:`, `https:`, `mailto:` are all refused). The subject is cut to 200 characters, line breaks removed and the whole thing percent-encoded, so it can't add headers (`Bcc:`) or a body. 20 bad addresses are tested in Rust; `nosy` 11a tries 12 from a page and the core checks the one link it built.

### P5. `ok.ui.badge(count)`

A number next to the module's sidebar entry (To-do shows “due today + overdue”). No permission: it only changes a number next to the module's own name. The value is clamped to 0 to 999 and the entry is chosen from the calling window. `nosy` 12c; the core checks it was recorded for Nosy only.

### P6. Quick Search items can ask for a pop-up: `popup` on `ok.search.publish` items

**What was needed.** “Choosing a template in Quick Search opens its fill form in the pop-up.” Until now choosing an item always opened the module's main page.

**Change.** An item may carry `popup: "<one of your pop-up ids>"`. The core opens that pop-up and sends it `command {itemId}`. **Security.** The core checks the id is a real pop-up of that module, and takes it from what the module **published**, not from anything the shell passes.

### P7. Smaller things

- `ok.schedule.set` takes an optional `anchor` (the original time repeating jobs are counted from).
- The SDK reserves the event names `schedule.action`, `schedule.fired` and `share.changed` (a module can't `broadcast` them).
- A module's data folder may now contain a **`.core`** folder written only by OfficeKit (schedule, shared data). It is copied with the rest when the data folder is changed. A folder *named* `.core` inside `files\` is just an ordinary folder.

### What is **not** changed in Phase 3

- `api` stays `1`. No new Rust for any of the four modules: each is ordinary module code on `ok.files`, `ok.storage`, `ok.search`, `ok.schedule`, `ok.share`, `ok.clipboard`, `ok.os`, `ok.broadcast`.
- No loosening: the single door, the label-based identity, declared-and-approved permissions, the module CSP and the file path checks are unchanged. `nosy` went from 33 to 57 checks plus 12 core-side checks, all PASS.

---

# Phase 2 (Notes)

Notes was the first real module. Porting it showed what the API 1 of Phase 1 got wrong or left out. Each change below says **what Notes needed and why**. All of them are **backward compatible** (`api` stays `1`): the `sample` module and every module written for Phase 1 run unchanged, and nothing was loosened for convenience (see "Security" under each).

## 1. `ok.files.list` returns `modified`; new `ok.files.move(from, to)`

**What Notes needed.** Notes sorts by "newest first" and shows "Today 09:05". In 1.0 the core listed the folder and returned each note's modified time. The Phase 1 `files.list` returned only `{name, isDir, size}`, so a module could not order its own files without reading each one and keeping its own dates. And the 1.0 trash is "move the file into `.trash`, move it back to restore": with only `read`, `write` and `delete`, a module would have to read, write and delete (not atomic: a crash between the steps loses or duplicates the note, and a big file is copied through the page).

**Change.**
- `files.list` entries now have `modified` (milliseconds since 1970). Extra field only.
- `files.move(from, to)`: a single `rename` inside the module's own folder. Missing folders on the target side are created. It never replaces an existing file (`exists` error) and refuses to move a folder into itself.

**Security.** Both paths go through the same `resolve_in_files` as every other file call (no `..`, no `\`, no `:` or drive letters, no absolute paths, no Windows device names, no symlink or junction that leads out). `move` can't be used to move anything out of the module's folder, or to take something from another module's folder. Rust tests cover moves with every escape on both ends and through a junction. `nosy` checks 7a to 7d try the same from a real module page, and the core checks afterwards that the file it planted in Sample's folder never moved.

## 2. `ok.broadcast(name, data)`: events between a module's own pages

**What Notes needed.** The Quick note pop-up and the Notes page are separate webviews of one module. When the pop-up saves, an open Notes page must show the new note straight away. Phase 1 had no way for a module's pages to talk (storage is shared, but a page can't be told that it changed; polling storage every second would wake a hidden page and burn the idle budget).

**Change.** `ok.broadcast(name, data)` delivers `ok.on(name, ...)` to the module's **other** open webviews (pages, pop-ups and hidden typed-command pages). The sender doesn't get its own message. Names are 1 to 64 characters of letters, digits and `. - _ :` and can't be `command`, `settings.changed` or `theme.changed`. Data is JSON, up to 256 KB.

**Security.** The recipients are chosen by the Rust side from the **calling window's label** (the module id comes from the label, never from the arguments), so a module can't aim a broadcast at another module, whatever it claims in the call. Reserved names stop a module faking a core event to another of its own pages. A Rust test checks the target list (other modules and the sender are never included). `nosy` check 7f broadcasts while claiming to be Sample, and the core confirms afterwards that Sample heard nothing, with a control that proves Sample's listener works.

## 3. Typed commands: `"prefix"` on a command, and the hidden run (`entry`, `ok.done()`)

**What Notes needed.** In 1.0, typing `n buy toner` in Quick Search and pressing Enter saves "buy toner" as a note **without opening the main window**. Phase 1 commands could only open the module and send it a `command` event, which means a visible window and a page that loads the whole app just to write one file.

**Change.**
- A manifest command may declare `"prefix"` (1 to 3 lowercase letters). Quick Search recognises `<prefix> <text>` and shows **"<command title>: <text>"** first. Enter sends the module `{commandId, text, source: "typed"}`.
- The command runs in a **hidden page**: the core creates a webview in a hidden background window (`entry` in the command, default: the module's first page), delivers the event once the page says hello, and closes the page when it calls `ok.done()`. The core closes it after **10 seconds** regardless. No "not responding" prompt for hidden pages.
- Prefixes must be unique. Within one module a repeat is a manifest error. Between modules the first (by id) keeps it, the later one is ignored, and Settings → Modules shows a plain-English note on that module.
- `entry` is validated like any page entry (safe path, an `.html` file that exists) and is only allowed together with a `prefix`.

**Security.** A hidden page is a normal module webview: same `mod-<id>…` label, same CSP and sandbox, same single door, same permission checks. It is created only for modules that are switched on **and** approved. It can't be started with text of the module's choosing from outside: Quick Search (the shell) starts it. Nothing is trusted from the typed text except that it is shown and passed as data.

## 4. Opening a specific item when the module isn't open yet

**What Notes needed.** Choosing a note in Quick Search must open Notes on that note, including right after OfficeKit started, after the module was unloaded for being idle, and after the main window was closed to the tray.

**What was wrong.** The event path (`command` with `{itemId}`) was already there, and queued until the page's first `hello`. But when the main window had been closed to the tray, the core tried to create the page in a window that didn't exist ("The OfficeKit window isn't open") and the click did nothing.

**Change.** Running a command or opening an item now first makes sure the main window exists (creating it hidden, then showing it once its shell has drawn), then opens or wakes the module's page and queues the event. Behaviour is documented in the "`command` event" section of `module-api.md`: **the event arrives when the page calls `ok.on("command", ...)`, whenever that is**, so a module should finish loading its data and then act on the event. The SDK keeps events that arrive before anyone listens and replays them on `ok.on`.

## 5. Theme: `<html data-theme>` set by the SDK, `ok.on("theme.changed")`

**What Notes needed.** A module that only uses `ok.css` has to look right in light and dark, and follow the theme switch in Settings without being reloaded.

**Change.** The core puts the current theme in front of `/_sdk/ok.js` (so the **first paint** is already right, with no flash), the SDK sets `data-theme` on `<html>`, and `theme.changed {theme}` is sent to every open module window when the setting changes. `/_sdk/ok.css` (served by the core like `ok.js`) uses `data-theme`, and follows Windows when it is `system`.

**Security.** The theme string is checked against `system | light | dark` before it is written into the script, so the file can't be used to inject code (a Rust test tries a hostile value).

## 6. Smaller things

- **Typed overloads in the SDK types.** `ok.files.read(path)` is typed as `string` and `ok.files.read(path, {as: "bytes"})` as `Uint8Array`, so TypeScript modules need no casts. `core/sdk/ok.d.ts` is generated from `ok.ts` (`npm run build:types`) so it can't drift.
- **Module icons.** The manifest `icon` is now drawn in the sidebar and in Settings → Modules. The shell reads the file itself (svg, png, jpg, webp or ico, up to 200 KB, inside the module folder only) and draws it as an `<img>`, so an icon can never run code. Modules without an icon get a neutral box.
- **Dev reload and `okpack`.** Not API changes; see `module-api.md`.

## What is **not** changed

- `api` stays `1`. A module that works today keeps working. Old cores ignore nothing silently: a module that uses `files.move` on an older core gets the plain "OfficeKit doesn't have a call named “files.move”" error, and a manifest with `prefix` on an older core shows as **Broken** ("module.json has a field OfficeKit doesn't know"), so the author finds out at once rather than seeing odd behaviour.
- No Notes-specific Rust. Everything Notes does is module code on `ok.files`, `ok.storage`, `ok.search`, `ok.broadcast` and `ok.settings`.
- No new permissions. Moving and broadcasting stay inside the module, like the rest of its own folder.

## For the next tools (Phase 3 hints)

- Images and PDF need `files:pick` / `files:save` (already there) and probably a way to **save into a user-chosen folder** or to open a picked folder; Phase 2 didn't need that, so it isn't built.
- Heavy libraries and WASM: the module CSP allows `wasm-unsafe-eval`; the core has no limit on module script size, but every module is a separate renderer process, so measure memory (Notes costs about what `sample` does).
- Anything that needs the module's data to survive a rename of the data folder relies on the copy done by Settings → General → Change; module data lives entirely under `data\<id>\`.
