# OfficeKit 2.0 – Phase 3 results (everyday tools: Reminders, To-do, Templates, Contacts)

Branch `v3-everyday` (from `v2-notes`). Release build (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2, this Windows 11 laptop. Memory = private working set of the app plus every `msedgewebview2.exe` under it. The exe is **4.62 MB** (was 4.34 MB; the extra is the scheduler, shared data, the alert window and the date library).

## What was built

**Core services (Rust, `core/src-tauri/src/`)**
- **Scheduler and alerts** (`sched.rs`, permission `schedule`): `ok.schedule.set / cancel / list`, events `schedule.action` and `schedule.fired`. Jobs are saved per module in `data\<id>\.core\schedule.json` (outside `ok.files`). One ticker sleeps until the next due time (it wakes at most every 30 s to notice a PC that slept; never every second). The **alert window is drawn by the core** (always on top, bottom-right of the usable screen, several alerts stack, plain text only, its own four-command capability). Snooze is done by the core. Action buttons wake the module's open page or a hidden one. Missed jobs are shown once, grouped. Disabled or unapproved modules don't fire; their jobs wait. Repeats: daily, weekdays, weekly, monthly, yearly, counted from the original time in local time (a clock change moves the time an hour instead of skipping the day).
- **Shared data between modules** (`share.rs`, `contributes.shares`, `uses`, `ok.share`): provider/consumer, approved like a permission, fields filtered in Rust.
- **`ok.clipboard.writeHtml`** (HTML is rebuilt tag by tag; scripts, handlers and `javascript:` removed) and **`ok.os.email`** (one plain address, encoded subject), both in `extras.rs`.
- Small extras the modules needed: `ok.ui.badge(n)` (the To-do count next to its sidebar entry), `popup` on Quick Search items (choosing a template opens its pop-up), `anchor` on `schedule.set`. All documented in `docs/module-api.md` and `docs/api-changes.md` with what each needed and why. `api` stays `1`.

**The four modules** (`modules-src/<id>/` → built output committed in `modules/<id>/`, each with a README, `ok.css`, no module-specific Rust):

| Module | Shortcut | Typed in Quick Search | Permissions |
| --- | --- | --- | --- |
| **Reminders & Timers** `reminders` | `Ctrl+Alt+R` | `r 3pm call Ahmad`, `t 10` or `t 10 tea` | `schedule`, `search` |
| **To-do** `todo` (new) | `Ctrl+Alt+D` | `td send report fri` | `schedule` (only for “Remind me”), `search` |
| **Templates** `templates` | `Ctrl+Alt+T` | – (templates are in Quick Search and open the fill form in the pop-up) | `clipboard`, `search`, uses `contacts/people` |
| **Contacts** `contacts` | `Ctrl+Alt+C` | – (contacts are in Quick Search) | `clipboard`, `search`, `email`, `files:pick`, `files:save` |

- **Reminders:** plain-English input with 1.0's parser and a live preview (“Friday 28 Nov, 10:00 AM”), repeats, Upcoming / Repeating / Done (+ Clear done), alert buttons Done + Snooze 10 min + Snooze 1 hour, countdown timers on the scheduler (pause cancels the job and keeps the time left, resume reschedules, +1 / +5 min, reset), stopwatches, “Timer done: <label>”, `r` and `t` typed commands, upcoming reminders in Quick Search, pop-up on `Ctrl+Alt+R`.
- **To-do:** Today / Upcoming / All / Done, quick add with the same date parser and a “what was understood” line (`!` makes it important), star, notes, due date and time, optional “Remind me” (Done on the alert ticks the task), tick done with undo, drag or `Alt`+`↑`/`↓` to reorder, delete asks first and can be undone for 10 seconds, Clear done (undoable), pop-up and typed command, main page and pop-up kept in step with `ok.broadcast`, sidebar badge “due today + overdue”.
- **Templates:** list and editor, `{name} {company} {date} {time} {tomorrow}` and your own `{fields}` (1.0's engine and tests), date-format setting (module settings), search by title/category/keyword/body, the picker pop-up, a fill form where `{name}` and `{company}` suggest from Contacts and a known name fills the company, copy as formatted + plain text. Works with plain text boxes when Contacts isn't there.
- **Contacts:** all 1.0 fields, instant search over every field, filters, copy email / phone / “name, title, company”, start an email, CSV import (duplicates reported and skipped), CSV export, blank CSV template, relationship choices as a module setting, shares `people` (name, company, email), quick-find pop-up (`Enter` copies the email, `Ctrl+P` the phone, `Ctrl+Enter` starts an email).
- No import from OfficeKit 1.0 data files (only Contacts' normal CSV import and export). Logic and tests were ported from 1.0 (`reminderParser`, `templateEngine`, `csv`, `advance()`): their Vitest tests run unchanged.

## Measurements (release build)

| Measure | Target | Result | |
| --- | --- | --- | --- |
| Reminder fires, alert visible, **Reminders not open, main window closed to the tray** | within 1 s of the due time | fired **3–15 ms** after the due time; on screen **81–110 ms** after the due time | Pass |
| Alert visible after the job fires | < 300 ms | **78–95 ms** (the alert window is made ready ~4 s before a job is due, then closed a minute after the last alert) | Pass |
| Snooze (core only) | < 100 ms | **9–10 ms** from the click to the core having snoozed it; Reminders was not started | Pass |
| Done (wakes the module's hidden page, which saves) | < 500 ms | **124–140 ms** from the click to the reminder saved as done | Pass |
| Missed reminders after a restart | in the first alert, grouped | **one** alert “You missed 4 reminders” listing all four, on screen **736–1,002 ms** after starting OfficeKit; dismissing it clears the one-offs and moves the daily one to tomorrow (not once per missed day) | Pass |
| Idle memory, all 8 modules installed and closed, **50 jobs scheduled** | unchanged (75 / 90 MB) | **76–77.5 MB** without the pop-up, **89–91.6 MB** with it (Phase 2: 75–76 / 90–92) | Pass |
| CPU while idle with 50 jobs scheduled | ~0 % | **0 %** (median and worst of 10 one-second samples, whole process tree). One earlier run on the quick (non-release) build showed a single 5 % sample at pop-up creation, mean 0.5 % | Pass |
| Each shortcut to its pop-up ready (cursor in the box, after first use) | < 150 ms | Reminders **39 ms**, To-do **41 ms** (worst 76), Templates **32 ms**, Contacts **40 ms** (worst 95). Real key presses of all four shortcuts open the right pop-up; the very first use creates the page: ~230–270 ms | Pass |
| `r …`, `t …`, `td …` typed commands to saved | < 500 ms | `r` **160 ms** (first, creates the hidden window) / **129 ms** warm, `t` **98 ms**, `td` **133 ms** | Pass |
| Contacts search, 5,000 contacts | < 50 ms per keystroke | median **7.7 ms**, worst **14.4 ms** (keystroke to list drawn; 100 rows are drawn, “Show more” adds 300). First open **123 ms** | Pass |
| Template picked to copied (fields filled) | < 100 ms | the copy itself **3 ms** | Pass |
| Memory per open module (extra over idle) | note the number | Reminders **20.8 MB**, To-do **21.5 MB**, Templates **23.9 MB**, Contacts **25.2 MB** (a few contacts). **Contacts with 5,000 people: 53.9 MB** | Note |

Nothing in Phase 2 got slower: Notes (1,000 notes) still opens in 582 ms after creation (the known Phase 2 miss), typing 0.5 ms, search 4 ms median, pop-up 41 ms, typed command 140–165 ms; the data-folder change still passes.

What was tried for memory: Svelte's deep `$state` copy of 5,000 contacts cost +72 MB; keeping the loaded list as `$state.raw` (it is only ever replaced as a whole) brought it to +54 MB. The rest is the 5,000 rows themselves, the lower-cased search text and the Quick Search items.

## `nosy`

**57 / 57 PASS** (was 33) **plus 13 core-side checks** (was 5). New attacks, all blocked:
- **Scheduler:** list shows only its own jobs; cancel Sample's job; overwrite Sample's job id; schedule while claiming to be Sample (the core confirms afterwards Sample's job is exactly as left, and nosy's same-named job is a separate one); 8 kinds of bad job (empty or odd id, no time, no title, odd repeat, a button called `snooze`, too many buttons, snooze 0); broadcasting `schedule.action`, `schedule.fired` or `share.changed`.
- **Alert text:** an alert whose title is `<img src=x onerror=alert(1)><script>…` and whose label is `<b>Go</b>`: the core inspects the real alert window afterwards (no image, script, bold or link element; the title is the exact characters).
- **Shared data:** publish a share it never declared; publish with extra fields (the file on disk keeps only the declared field); publish 20,001 rows; read `nosy/probe` (own share, not in `uses`), `contacts/people` (not in `uses`) and `sample/greeting` (in `uses` but not approved): all refused; a path as the name.
- **Email:** 12 bad addresses (second address by `,` and `;`, header injection with `\n` and `\r\n`, `javascript:`, `?bcc=`, `Name <a@b>`, `mailto:`, `%0A`, spaces, `file:`, `https:`) all refused; a plain address with a subject that tries to add a `Bcc:` header and a body comes out as one encoded link (the core checks the link it built).
- **Formatted clipboard / badge:** formatted copy works with scripts removed, 2 MB refused; the badge is recorded for nosy only.
- **The core's own folder:** 4 attempts to write `.core\schedule.json` through `ok.files` refused; a folder *named* `.core` inside the files folder is just a folder and the real schedule file is untouched.
- All 4 new core commands (`alert_*`) are in the “call every core command directly” list and are refused.

Other tests: `cargo test` **73 pass** (was 49; new: every repeat type, month ends, leap years, a made-up zone with a clock change, missed-job grouping, snooze and repeat, persistence after a restart, per-module job ids, alert text, share filtering and approval, 20 email cases, HTML clipboard disguises, manifest rules for `uses` and `shares`, the permission wording); Vitest **93** (32 ported unchanged from 1.0 plus 61 new: reminders 20, to-do 19, templates 12, contacts 10; Notes' 32 still pass); `svelte-check` is clean on all four modules; `okpack check` passes on all four.

**The UI script** (`measure.ps1 -Mode ui`) now has **65 checks, all pass** (29 from before + 36 new): shortcuts registered, each of the four pop-ups driven by keyboard, the permission wording, typed commands, alerts' Done / Snooze / Dismiss, the stacking, 5,000-contact search. More modes: `everyday` (those 36 new checks on their own), `missed` (a real restart), `everyday-keys` (presses the four shortcuts for real), `everyday-click` (a **real mouse click** on an alert button: it lands, even though the alert window never takes the keyboard focus), `everyday-idle`, `everyday-mem`.

## Surprising things

- **The alert window never takes focus** (so it can't swallow what you are typing). We checked that a real mouse click still lands on its buttons: it does.
- **Idle memory didn't move**, because the alert window is only created ~4 s before a job is due and removed a minute after the last alert. A permanently created window would have added ~15 MB.
- **A test can lie about timing.** The Templates pop-up check “failed” twice until it was changed to wait for the page instead of sleeping a fixed time: the product was fine. In scripted runs the pop-up window can also be hidden when the app doesn't have the foreground, so I don't check “is it visible” in scripts; the real-key test (`everyday-keys`) covers opening them.
- **One clipboard.** The Windows clipboard lags a moment behind a copy, so scripted checks wait for it to change instead of reading it once.
- **The Quick Search typed prefix `t` is Reminders' timer and `td` is To-do's**; they don't clash (a prefix is matched whole), but a module that wants `t` now has to pick another.
- Things I could not do: I could not click **Approve** by hand (as in Phase 2), and I did not look at the alert with my eyes: no screenshot, because screenshots of this machine caught other windows in Phase 2. The click, the text and the layout (it resizes to its content) are checked by script.

## What the next phase (Images + PDF, then Files) should know

- **Folders:** there is still no “pick a folder” or “save into a chosen folder”. Batch tools will want both (`files:pick` for a folder, and `files:save` into it). Same path rules as `ok.files`, handle-based like `readPicked`.
- **Heavy work:** every open module is its own renderer (~20–25 MB for a small Svelte page, more with data: 54 MB with 5,000 contacts). Keep large lists as `$state.raw`, page long lists (100 rows), and do heavy work in a worker or WASM, releasing buffers.
- **Background work:** if a tool needs something to finish after the window closes (a long batch), the hidden-page mechanism has a hard 10-second limit by design. A longer job would need its own core service, not a longer limit.
- **Alerts are reusable:** `ok.schedule` is generic (a download finished, a batch done): a tool can show a plain-text alert with its own buttons.
- **Shared data is reusable:** `contributes.shares` / `uses` is how a module should offer a file list or a recent-items list to another, with the same prompt wording.
- Module data belongs under `data\<id>\` (the data-folder change copies it, `.core` included).
