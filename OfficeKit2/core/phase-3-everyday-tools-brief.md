# OfficeKit 2.0 — Phase 3: everyday tools (Reminders, To-do, Templates, Contacts)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

## Goal

Build four everyday tools as OfficeKit 2.0 modules, each with its own global shortcut:

| Tool | Module id | Shortcut (default, rebindable) | Typed in Quick Search |
| --- | --- | --- | --- |
| Reminders & Timers | `reminders` | `Ctrl+Alt+R`: quick reminder pop-up | `r 3pm call Ahmad`, `t 10` (10-minute timer) |
| To-do list (**new**, not in 1.0) | `todo` | `Ctrl+Alt+D`: quick add pop-up | `td send report fri` |
| Templates | `templates` | `Ctrl+Alt+T`: pick, fill and copy pop-up | — |
| Contacts | `contacts` | `Ctrl+Alt+C`: quick find and copy pop-up | — |

To make them possible, add two new core services: a **scheduler with alerts**, and **shared data between modules**. Add two small API additions as well: **HTML clipboard** and **start an email**.

## Background

- **OfficeKit 1.0** (`OfficeKit/`, don't modify): Tauri v2 + Svelte 5 + Rust, a fully offline Windows office toolkit with every tool built in.
- **OfficeKit 2.0** = a small core plus drop-in **modules**. Read these first, from branch `v2-notes`:
  - `OfficeKit2/RESULTS-phase2.md` and `OfficeKit2/core/RESULTS-phase1.md`: what exists, the security model, measurements and gotchas
  - `OfficeKit2/docs/module-api.md` and `OfficeKit2/docs/api-changes.md`: the module API so far
  - `OfficeKit2/modules-src/notes/`: the reference for a real Svelte module; copy its structure
- **Key facts:**
  - Each open module is its own Tauri child webview (`mod-<id>…`), with its own renderer.
  - Module pages have an opaque origin: no browser storage, no network, no inline scripts.
  - The only door to the core is `module_call`. Rust takes the caller's identity from the webview label and checks permissions (declared **and** user-approved).
  - Hidden "typed command" pages exist (`prefix`, `ok.done()`, 10-second limit).
  - `ok.broadcast` syncs a module's own pages.
  - `ok.css` gives the shared look, `templates/module-svelte` is the starter, and `tools/okpack` checks and packs modules.
  - `nosy` (33 attack checks) must stay 100% PASS: `core/scripts/measure.ps1 -Mode nosy`.
- **Constraints:**
  - Modules will be shared with other people, and open-sourced later. Never loosen security for convenience. Every new call is checked in Rust, scoped to the calling module, and tested by `nosy`.
  - Fully offline, light and fast. The idle target is about 75 MB without the pop-up and about 90 MB with it, and it must not grow when these four modules are installed but closed. A normal Svelte module costs about 30-50 MB while open.
- **API version:** keep `api: 1`. Every addition must be backward compatible.
- **Branch:** create `v3-everyday` from `v2-notes`.
- **No importing from 1.0.** Don't build any import of OfficeKit 1.0 data files. Contacts keeps its normal CSV import and export, which is a feature in its own right.

Port logic from 1.0 instead of rewriting it, with its tests:
- `OfficeKit/src/lib/reminderParser.ts`, `templateEngine.ts` and `csv.ts`
- the repeat maths (`advance`) and timer logic in `src-tauri/src/sched.rs`
- the screens in `src/features/` (`Reminders.svelte`, `Templates.svelte`, `Contacts.svelte`, and `popups/QuickReminder.svelte`, `ReminderForm.svelte`, `TemplatePicker.svelte`, `TemplateFill.svelte`)
- `src/windows/AlertWindow.svelte`

## Part A: core service, scheduler and alerts (Rust)

Reminders must fire on time even when the Reminders module isn't open, the main window is closed to the tray, or the module was unloaded for being idle. So timing lives in the core.

**New permission `schedule`**, worded "Show reminders and alerts at times it sets, even when OfficeKit is in the background".

SDK:

| Call | Does |
| --- | --- |
| `ok.schedule.set({id, at, repeat?, title, body?, actions?, snooze?})` | Creates or replaces this module's job `id`. `at` = ms since epoch. `repeat` = `none`, `daily`, `weekdays`, `weekly`, `monthly` or `yearly`, with calendar maths in local time (port `advance()` from 1.0's `sched.rs`, with its tests). `actions` = up to 3 `{id, label}` buttons. `snooze` = a list of minutes offered as snooze buttons, for example `[10, 60]`. |
| `ok.schedule.cancel(id)` / `ok.schedule.list()` | Only ever this module's own jobs. |
| `ok.on("schedule.action", ({jobId, actionId}) => …)` | The user pressed one of the module's action buttons on an alert. |
| `ok.on("schedule.fired", ({jobId}) => …)` | A job fired. Optional, for updating an open page. |

**Behaviour:**
- **Storage.** Jobs are stored by the core in `data\<id>\.core\schedule.json`, **outside** `ok.files`' reach, written atomically. One ticker for all modules wakes at the next due time; never poll every second while idle.
- **When a job fires,** show the core's own **alert window** (always on top, near the tray corner): module icon and name, title, body, the action buttons, the snooze buttons and "Dismiss". Several alerts stack. Also send a Windows notification, so it shows in the action centre if the alert is missed (`notify` is implied by `schedule`; document that).
- **The alert window is drawn by the core, never by the module.** Title and body are shown as **plain text only** (escaped, length-limited, no HTML or links), so a module can't use alerts to fake core UI or phish.
- **Snooze** is handled entirely by the core, with no module needed.
- **Action buttons** start the module's **hidden page** if it isn't open (the same mechanism as typed commands) and deliver `schedule.action`. Repeating jobs move to their next time when the alert is answered (an action or Dismiss).
- **Missed jobs** (the PC was asleep or OfficeKit was closed) are shown on the next start as **one** grouped alert, "You missed 3 reminders", with the list. Repeating jobs don't fire once for every missed occurrence.
- **Modules that are disabled or unapproved** don't fire. Their jobs are kept and resume when the module is turned back on.

## Part B: core service, shared data between modules

Templates in 1.0 suggests contact names and companies when filling `{name}` and `{company}`. In 2.0, Contacts and Templates are separate, isolated modules, so add a narrow, user-approved way for one module to **offer** data and another to **use** it.

- **Provider** manifest: `contributes.shares: [{ "id": "people", "title": "names, companies and emails", "fields": ["name", "company", "email"] }]`. It publishes with `ok.share.publish("people", rows)`. The core keeps only the declared fields (strings, length-limited, up to 20,000 rows) and saves them in the core area of the provider's data folder, so they're available without opening the provider.
- **Consumer** manifest: `"uses": ["contacts/people"]`. This is shown in the permission prompt like a permission, in plain words: "Read names, companies and emails from Contacts". It reads with `ok.share.get("contacts/people")` and gets `[]` when the provider isn't installed or turned on, so the consumer must work without it. It can subscribe with `ok.on("share.changed", ...)`.
- **Enforcement in Rust:** the consumer must declare **and** have approval for the exact `module/share`. The provider can only publish shares it declares. The fields are filtered to the declared list.

## Part C: two small API additions

1. **`ok.clipboard.writeHtml(html, text)`** (permission `clipboard`): puts both formatted and plain text on the clipboard, as 1.0 did for templates, so pasting into Outlook keeps the formatting. Strip `<script>`, event-handler attributes and `javascript:` URLs before writing.
2. **`ok.os.email(address, {subject?})`**: new permission `email`, worded "Start an email in your email app". It opens a `mailto:` link. Rust checks the address is one plain email address (no extra headers, no other schemes, no newlines), and the subject is length-limited and encoded.

Document both, add them to `docs/api-changes.md` with the reason, and add `nosy` checks.

## Part D: the four modules

Each lives in `modules-src/<id>/`, builds into `modules/<id>/` (built output committed) and uses `ok.css`. Each has a README covering what it does and its shortcuts. Each publishes its items to Quick Search (`search` permission). Data is kept as human-readable JSON in the module's own folder (`ok.files`, for example `reminders.json`), never as one opaque blob.

### 1. Reminders & Timers (`reminders`)

**Permissions:** `schedule`, `search`.

**Feature parity with 1.0:**
- **Plain-English input,** using 1.0's `reminderParser`: `in 20m …`, `tomorrow 9am …`, `fri 10am …`, `25/11 2pm …`, with dates read as day/month. A live preview shows "Friday 28 Nov, 10:00 AM".
- **Repeats, done, snooze and missed catch-up** run through the scheduler. Alert buttons are Done plus Snooze 10 min and 1 hour.
- **Lists:** Upcoming, Repeating and Done (with "clear done").
- **Timers and stopwatches:** countdown timers run on the scheduler (pause cancels the job and keeps the remaining time; resume reschedules), with +1 and +5 minutes, reset and dismiss. Stopwatches are module-side only. Timer alerts say "Timer done: <label>".
- **`Ctrl+Alt+R`** opens the quick reminder pop-up: one text box with the live preview. Enter saves; Esc closes.
- **Typed commands** in Quick Search: `r <text>` saves a reminder from text, and `t <minutes> [label]` starts a timer. Both run headless.
- **Quick Search** shows upcoming reminders.

### 2. To-do list (`todo`): new, so design it simply and well

**Permissions:** `schedule` (only for optional reminders), `search`.

- **A task** has: title, optional notes, optional due date, optional due time, "important" star, done, created, completed.
- **Views:** **Today** (overdue + due today + starred), **Upcoming** (by date), **All**, **Done**. Tasks can be dragged to reorder within a view; the keyboard works too.
- **Quick add** parses dates with the same parser as Reminders, so `send report fri` gets a due date of Friday. Show what was understood before saving.
- **"Remind me":** a task with a due **time** can turn on a reminder. It uses `ok.schedule` in the To-do module itself, with Done and Snooze buttons. Pressing Done on the alert marks the task done.
- **Ticking done** moves a task to Done, with undo. Done tasks can be cleared, but deleting asks first and can be undone for 10 seconds.
- **`Ctrl+Alt+D`** opens the quick add pop-up. **`td <text>`** in Quick Search adds a task headless. Quick Search shows open tasks; choosing one opens it.
- **The main page and the pop-up stay in sync** with `ok.broadcast`.
- A small count badge for "due today + overdue" next to the sidebar entry would be nice. If you add it, make it a **generic** API, a manifest-free `ok.ui.badge(number)`, and document it.

### 3. Templates (`templates`)

**Permissions:** `clipboard`, `search`, plus `"uses": ["contacts/people"]`.

- **Feature parity with 1.0,** using `templateEngine.ts` and its tests: a template list and editor; fields `{name}`, `{company}`, `{date}`, `{time}` and `{tomorrow}` plus the user's own `{fields}`; a date format setting.
- **`Ctrl+Alt+T`** opens the picker pop-up: type to search, Enter picks, then a small form for the blank fields. `{name}` and `{company}` suggest from Contacts via `ok.share` and fill the company when a known name is chosen. Enter copies (HTML + text) and closes, with a "Copied" note.
- If Contacts isn't installed, the form still works with plain text fields.
- **Quick Search** lists templates; choosing one opens the fill form in the pop-up.

### 4. Contacts (`contacts`)

**Permissions:** `clipboard`, `search`, `email`, `files:pick`, `files:save`.

- **Feature parity with 1.0,** using `csv.ts` and its tests:
  - fields: name, company, department, job title, relationship, phone, email, remark
  - instant search across every field
  - one-click copy of email, phone, and "name, title, company"
  - start an email
  - CSV import with duplicate detection, CSV export, and a blank CSV template
- **Shares** `people` (name, company, email) for Templates. Republish after every change.
- **`Ctrl+Alt+C`** opens the quick find pop-up: type a name, arrow keys to choose, `Enter` copies the email, `Ctrl+P` copies the phone, `Ctrl+Enter` starts an email.
- **Quick Search** shows contacts; choosing one opens the contact.

## Tests and measurements

- **Vitest:** the ported 1.0 tests (reminder parser, template engine, CSV), plus new tests for To-do date parsing, views, ordering and undo.
- **Rust tests:**
  - scheduler: `advance` for every repeat type, month ends, leap years and the DST-free local time used in Malaysia (still test a DST zone in code); missed-job grouping; persistence after restart; per-module isolation of job ids
  - alert text escaping
  - share filtering and approval
  - email address validation
  - HTML clipboard sanitising
- **`nosy` (new checks, all PASS):**
  - cancel, list or overwrite another module's job
  - schedule without permission
  - alert title containing HTML or script (it must show as text)
  - `share.get` without `uses` or without approval
  - `share.publish` for an undeclared share or with extra fields
  - `os.email` with `javascript:`, a second address, injected headers or a newline
  - writing to `.core\` through `ok.files`
- **The UI script** (`measure.ps1 -Mode ui`) also covers: each of the four pop-ups opens from its shortcut and works by keyboard; an alert's Done, Snooze and Dismiss buttons; the "missed reminders" alert after a restart.
- **Measure** with a release build on this machine:

| Measure | Target |
| --- | --- |
| Reminder fires (alert visible), Reminders module **not open**, main window closed to the tray | within 1 s of the due time |
| Alert visible after the job fires | under 300 ms |
| Snooze (core only) / Done (wakes the hidden page) | under 100 ms / under 500 ms |
| Missed reminders shown after a restart | in the first alert, grouped |
| Idle memory with all modules installed and closed, including 50 scheduled jobs | unchanged: about 75 / 90 MB |
| CPU while idle with 50 jobs scheduled | effectively 0% (no per-second polling) |
| Each shortcut to its pop-up ready (after first use) | under 150 ms |
| `r …`, `t …`, `td …` typed commands to saved | under 500 ms |
| Contacts search, 5,000 contacts | under 50 ms per keystroke |
| Template picked to copied (with fields filled) | instant once filled: under 100 ms |
| Memory per open module | note the number (expect about 30-50 MB) |

## Hand back

1. Commit on branch `v3-everyday` (from `v2-notes`) and push it.
2. Write `OfficeKit2/RESULTS-phase3.md` with:
   - what was built
   - the measurement table with real numbers
   - `nosy` results
   - the API and service changes (and add them to `docs/api-changes.md` with "what it needed and why")
   - anything surprising
   - what the next phase (Images + PDF tools, which need picking or saving into a **folder**, heavy libraries and WASM; then Files) should know
3. Give Ivan a summary of three or four sentences in plain English, including the shortcuts.

## Out of scope

Images, PDF and Files tools; installing `.okmod` files; signing; and updates.
