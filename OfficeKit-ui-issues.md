# OfficeKit 2.0 — UI audit (anti-ui-slop) — updated after fixes

> **Update:** the first version of this file was written from code and docs only. This version adds what I found by running the real app (light and dark, empty and with data) and records what was fixed. Screenshots are in `OfficeKit2/docs/screenshots/`.

## Round 2: making the core app feel like OfficeKit, not a template

**What was generic:** an alphabetical sidebar of identical rows, a green dot on every row, a blank "Welcome to OfficeKit" page, a plain-text logo, and default blue buttons and white cards. Nothing said what the app is *for*.

**What is distinctive about the product** (and what the design now leans on): it is keyboard-first (global shortcuts and plain-English commands), offline, and stores plain files. Those facts are now the visible structure, instead of decoration.

**Changes (core shell only, `core/src/App.svelte`; modules untouched):**
- **Home page** replaces the blank welcome: the date, one line on what the app is, the Quick Search shortcut with real keycaps and two commands to try (`t 10`, `r 3pm call Ahmad`), then a card for each tool with a one-line purpose and its own global shortcut ("Anywhere: Ctrl Alt N"). The data folder is shown at the bottom, so "plain files" is something you can see. Screenshots: `docs/screenshots/home-light.png`, `home-dark.png`.
- **Sidebar grouped by task, not alphabet:** Capture (Notes, To-do, Reminders), Look up (Templates, Contacts), Files (Images, PDF). A tool not in the list falls into "More tools", so new modules still show up.
- **Logo mark** (three blades on a handle, a multi-tool) that is also the "go Home" button; keycap-style key labels used everywhere shortcuts appear.
- Headline type, small-caps group labels and a left accent bar on the search tip give it a consistent voice. Colours stay the same, so modules and the shell still match.

**Verified:** the app's own UI script: 65/65 pass, 0 failed (includes opening Settings through the new sidebar). `svelte-check` 0 errors.

**Not done, and my suggestion:** the accent is still the common default blue. A single distinctive accent (for example a warm signal orange against the deep navy sidebar) would be the next step. It touches every module's tokens, so I left it for you to decide.

---

## Status of each issue

| # | Issue | Status |
|---|---|---|
| 1 | Nothing was ever looked at | **Done for the 7 module pages, Settings and the sidebar** (light and dark, empty and with data). **Not done:** the alert window, the pop-ups (Quick Search, quick-add) and Images/PDF with real files loaded. Their checks pass by script, but I haven't seen them. |
| 2 | Keyboard and screen-reader gaps | **Partly fixed.** Organise now has "Move earlier / later" buttons. Icon buttons have names. Quick Search is now a labelled combobox/listbox. Reduced-motion is honoured. **Still open:** the alert window can't be operated by keyboard (it never takes focus, by design); that needs a core change. |
| 3 | Text size and contrast | **Fixed.** Dark primary button 3.58 to 5.1:1; grey text 4.44 to 5.2:1 on panels; success green 4.39 to 6.1:1; 11/12px text raised to 12/13px; icon buttons 32px minimum. |
| 4 | Emoji and glyph icons | **Fixed** in every module (one shared `Icon.svelte`: 16 line icons). |
| 5 | No way to find saved files | **Corrected.** The result card already names the file(s) and the folder, and Images lists each saved name. Not a real gap; no change. Only "Open folder" is missing, which a module cannot do today. |
| 6 | Four different "saved" patterns | **Open.** Needs a shared helper in the SDK; larger change, so not done here. |
| 7 | Empty states and errors unchecked | **Empty states checked by eye** for all 7 modules (one was broken, see A below). Error and loading states are still unchecked. |
| 8 | Alert tests failing | **Resolved.** On a clean rebuild of the current code: `everyday` 36/36 pass (including all 8 alert checks), `nosy` 72 pass, 0 fail. Phase 4's failures don't reproduce, so they were most likely a stale or locked test build. |
| 9 | Memory per open module | **Open** (a decision, not a bug). |

## New problems found by running the app (all fixed)

- **A. Notes "No notes yet" was broken.** The message sat inside the list and was laid out as a row, so the heading and text were squashed into side-by-side columns with a horizontal scrollbar. Fixed in `ok.css` (`.list > .empty`). Before/after: `notes-empty-BEFORE.png`, `notes-empty-after.png`.
- **B. The `N` key hint inside blue buttons was a blank white box** (New note, New template, New contact). Fixed (`button.primary kbd`).
- **C. The icon on the selected sidebar item was invisible** (blue on blue) for every module. Fixed: the icon is drawn white on the selected row.
- **D. The green dot beside every sidebar item meant nothing** (it only said "loaded", and every module was always green), and it had no name for screen readers. Removed; a red dot with "Not responding" shows only when a module is stuck.
- **E. Notes list text repeated the title and showed Markdown symbols** ("Today 21:04, # Ideas ## Quarterly review..."). Now "Today 21:04 · Quarterly review Draft agenda...".
- **F. Templates: the "Shortcut keyword (optional)" label wrapped to two lines and pushed its input out of line** with Title and Category. Shortened to "Keyword (optional)".

## What I changed

- `core/src-tauri/sdk/ok.css`, `core/src/app.css`, `core/src/App.svelte`, `Alert.svelte`, `Settings.svelte`, `Popup.svelte` (contrast, sizes, reduced motion, sidebar, combobox roles).
- `modules-src/_shared/Icon.svelte` (new) used in Notes, To-do, Reminders, Images, PDF.
- `modules-src/pdf/src/Organise.svelte` (move buttons, names), `notes/src/Notes.svelte` (list text, icons), `templates/src/Main.svelte` (label).
- Modules rebuilt (`okpack check` passes); core rebuilt (release exe 4.65 MB).
- **Checks:** Vitest notes 32, todo 63, reminders 64, images 53, pdf 64, all pass; `svelte-check` clean for notes, images, pdf and the core. To-do and Reminders report 3 errors each in `_shared/img/imageWorker.ts` (libheif types), which I didn't touch.
- Nothing is committed.

## Still to do (in order)

1. Look at the alert window, the three pop-ups and Images/PDF with files loaded (needs a way to put them on screen: the alert is on a 4-second timer in the test script).
2. A keyboard route for alerts (for example one global key for "Done" on the top alert), which needs a small core change.
3. One shared "saved / copied / done" message helper (issue 6).
4. Error and loading states.

---

# Original audit (from code and docs)

**Scope:** `OfficeKit-all-docs.md` (concept and behaviour), then the shared styles `core/src-tauri/sdk/ok.css`, the shell (`core/src/App.svelte`, `Alert.svelte`, `Popup.svelte`, `Settings.svelte`) and the module pages in `OfficeKit2/modules-src/`.
**Method:** code and docs read only. Nothing was rendered, because there are no screenshots of the app (see issue 1). Every item below points to something in the files, and I marked anything I inferred and couldn't confirm.
**Verdict:** the product is not generic "AI slop". It has a clear concept, plain-English copy and a consistent token system. The weaknesses are about what was never looked at, plus accessibility gaps. The skill's audit playbook asks for at most three findings, so issues 1 to 3 are the material ones. Issues 4 to 9 are smaller and ranked by user impact.

---

## Material issues

### 1. No screen of the app has ever been looked at
**Evidence:**
- Phase 3 results: "I did not look at the alert with my eyes: no screenshot".
- Phase 4 results: "Not looked at by eye at all (no screenshots): layout of both modules in light/dark", and "Someone should open Organise by eye".
- Phase 2 notes that screenshots caught other windows, so they were dropped. The 65-check UI script covers behaviour only.

**Impact:** 8 modules and 3 window types (main, pop-up, alert) have unverified layout, clipping, overflow and dark-mode appearance. The brief's own "straightforward, calm, modern" goal can't be claimed.
**Smallest fix:** take one light and one dark screenshot of each module page, each pop-up and the alert, using the app's own window capture rather than the desktop. Open Organise with a real multi-page PDF. Fix whatever clips.

### 2. Keyboard and screen-reader gaps on the core interactions
**Evidence:**
- `Popup.svelte:94` — the result rows are `<li onclick … onkeydown={() => {}} role="option">`. The empty key handler silences the warning but does nothing.
- `Notes.svelte:282` — `<li class="note" onclick=…>`.
- `todo/Main.svelte:239` — edit by double-click only (`ondblclick`, `role="presentation"`). The README says `Enter` edits, so check that the keyboard path really exists for every row.
- `pdf/Organise.svelte:57` — page reorder is pointer-drag (`use:sortable`). Todo has `Alt+↑/↓` but I found no keyboard equivalent here (inferred from the search; I didn't trace every handler). The "Reorder" step is therefore mouse-only.
- `Alert.svelte` — the alert window never takes focus (by design, documented). Its Done and Snooze buttons can't be reached by keyboard at all, and screen readers get only `aria-label="Alert"`.
- Only about 140 `aria-`, `role`, `<label` or `title=` hits across all 5,300 lines of Svelte, and `ok.css` has no `prefers-reduced-motion` rule.

**Impact:** a keyboard-first app (the brief says "one click or one keystroke") fails the people who rely on the keyboard, and the time-critical alert is mouse-only.
**Smallest fix:**
- Give rows real buttons or `tabindex=0` plus `Enter` and `Space`.
- Add `Alt+↑/↓` or "Move left/right" buttons to Organise pages.
- Add a global shortcut (for example `Ctrl+Alt+Enter` = Done, `Ctrl+Alt+S` = Snooze) that acts on the top alert without taking focus.
- Add a `prefers-reduced-motion` block next to the `transition` and `transform: scale` rules.

### 3. Text and controls fall below the brief's own size and contrast rules
**Evidence (contrast computed from `ok.css` values):**
- The brief says "readable font size (≥14px)". Yet `App.svelte`, `Alert.svelte`, `Settings.svelte` and `Popup.svelte` set text at **11px and 12px** (App lines 292, 303, 331, 346, 371, 419; Alert 117, 177; Settings 256, 362; Popup 144). `.badge` is 11px and `.small` is 12px. That includes the sidebar labels and the alert's time and module name.
- Dark theme primary button: white text on `#4b83f5` = **3.58:1**, below the 4.5:1 needed for normal text. The light theme is fine (5.17).
- `--ok-dim` (`#667085`) on `--ok-panel-2` (`#f0f2f6`) = **4.44:1**, just under 4.5, and it is used for secondary text, hints and badges. The success badge colour on white is 4.39:1.
- Icon buttons use `padding: 6px` (about 28px square), and the Organise buttons use text glyphs.

**Impact:** the smallest text is also the most time-critical (alerts, badges, hints). On a bright office screen it will be hard to read.
**Smallest fix:**
- Raise the 11 and 12px text to at least 13 to 14px, or limit it to purely decorative labels.
- Darken the dark-theme primary to about `#3b6fe0`, or switch its button text to a dark colour.
- Use a darker `--ok-dim` on `--ok-panel-2`.
- Set icon buttons to a 32px minimum.

---

## Smaller issues

### 4. Icons are emoji and Unicode glyphs in some places, and drawn icons in others
`pdf/Organise.svelte:63–65` uses `⟲ ⟳ ↩ 🗑` as button labels (the only accessible name is `title`). The shell uses real icons (`ModIcon`, `lucide-svelte` in the brief). Emoji render in Segoe UI Emoji with a different weight and colour from the rest of the UI, and they look inconsistent between light and dark. **Fix:** use the same icon set and add an `aria-label` to each icon-only button.

### 5. Batch tools save only after an extra "choose a folder" step, with no way to see the result
Phase 4 removed "Open" and "Show in folder" (a module can't see real paths), and "next to the original" no longer exists. After a batch finishes there is nothing to click to find the files. **Fix:** after a save, show the saved file name(s) and the folder name in the result card, and offer a "Copy path" button, or a core command that reveals a path the module itself saved.

### 6. Success feedback is uneven between modules
`ok.ui.toast` is used by Notes and Reminders. To-do builds its own in-page message with an undo timer (`todo/Main.svelte:16–38`). The Images and PDF modules use their own result cards. Four different patterns mean four different positions and timings for the same message type ("saved", "copied", "done"). **Fix:** one `say()` helper in the SDK with an optional undo, and use it in every module.

### 7. Empty states and errors aren't audited
The brief asks for clear empty states ("No contacts yet — press N…"), and `ok.css` has an `.empty` style. But nothing in the results shows each module's empty, loading and error state. Most of those states are in the code only. **Fix:** include them in the screenshot pass in issue 1, with one screen per state.

### 8. Test results mix real failures with "not our change"
Phase 4: "Alert-window checks fail in this environment… `nosy` (1 check) and `everyday` (8 checks) fail identically on a clean Phase 3 build… I did not find the cause." The alert is the product's most time-sensitive UI, and its checks were passing in Phase 3. Either the test environment changed or the alert broke, so this needs a decision before anything ships. **Fix:** find out which, before Phase 5.

### 9. Memory cost of an open module is high for what it shows
Each open module is its own renderer: about 21 to 25 MB for a small page, and 54 MB with 5,000 contacts. That is a performance issue the user can see when several tools are open. The docs record it as a "Note". **Fix:** decide a budget (for example, close idle module windows after N minutes) and add it to the test list.

---

## What looks right (keep)

- One token set (`--ok-*`) for colour, spacing and radius, with a dark theme and a system fallback. Components don't invent their own colours.
- Plain, specific copy: "Friday 28 Nov, 10:00 AM" previews, "Save 3 pages as a new PDF", "You missed 4 reminders".
- Destructive actions are undoable or confirmed (To-do undo window, notes trash).
- The brief's "one accent colour" rule is followed. There are no gradients, glass cards or stock illustrations.

## Suggested order

1 → 3 → 2 → 8, then the rest. Issues 1 and 8 should be finished before any new module work, because the other items depend on the screenshots from issue 1.
