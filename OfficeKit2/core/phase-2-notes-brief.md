# OfficeKit 2.0 — Phase 2: module kit + the first real tool (Notes)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

## Goal

1. Make building a module quick and pleasant: a shared look, a starter template, and a pack/check tool.
2. Port **Notes** from 1.0 as the first real module, at feature parity.
3. Fix the gaps in the module API that the port reveals. The first real module always shows what the API got wrong, and that's expected. Every API change is written down with the reason.

## Background

- **OfficeKit 1.0** (`OfficeKit/`, don't modify): Tauri v2 + Svelte 5 + Rust, a fully offline Windows office toolkit with every tool built in.
- **OfficeKit 2.0** = a small core plus drop-in **modules**. Read these first, from branch `v2-core`:
  - `OfficeKit2/core/RESULTS-phase1.md`: what the core does, its security model, measurements and gotchas
  - `OfficeKit2/docs/module-api.md`: the module API (manifest, SDK, permissions)
  - `OfficeKit2/modules/sample/`: a module that uses everything
- **Key facts from Phase 1:**
  - Each open module is its own Tauri child webview (`mod-<id>`), with its own renderer process.
  - Every module page has an opaque origin (CSP `sandbox allow-scripts`), so there's no browser storage, no network and no inline scripts.
  - The only door to the core is the `module_call` command. Rust identifies the caller from the webview label and checks permissions there (declared **and** user-approved).
  - Module files are served from `http://okmod.localhost/<id>/`, and the SDK from `/_sdk/ok.js`.
  - `nosy` (22 attack checks) must stay 100% PASS: `scripts/measure.ps1 -Mode nosy`.
- **Constraints:**
  - Modules will be shared with other people, and open-sourced later. Security can never be loosened for convenience.
  - Fully offline, light and fast. The idle target is about 75 MB without the pop-up and about 90 MB with it; about 20 MB per open module.
- **Branch:** create `v2-notes` from `v2-core`. Keep `api: 1`; every addition must be backward compatible, so the existing `sample` module keeps working unchanged.

## Part A: finish Phase 1 leftovers

1. Draw module icons (the manifest `icon`) in the sidebar and in Settings → Modules, with a neutral fallback icon.
2. **Settings → General → change data folder.** Same behaviour as 1.0's `set_data_dir`: pick a folder, move or keep the data, restart the services. Portable mode still wins.
3. Click through every screen that was only screenshot-tested so far, and fix what's broken: Settings (all sections), the permission prompt, the "Approve new permissions" flow and the not-responding prompt (both Close it and Wait). The prompts hide the module webview while open; check it comes back in the right place afterwards.

## Part B: the module kit

1. **Shared look: `/_sdk/ok.css`**, served by the core like `ok.js`.
   - Design tokens (colours, spacing, radius, font), matching the core's own look.
   - Light and dark themes that follow the core's theme setting. Add an `ok.on("theme.changed")` event, and have the SDK set `data-theme` on `<html>` automatically.
   - Base styles for the things every tool needs: buttons (primary, secondary, danger), text inputs and textareas, a list with selectable rows, a toolbar, a search box, an empty state, a split view (list on the left, editor on the right), and a small badge.
   - Goal: a module using only `ok.css` looks native with no CSS of its own.
2. **Svelte starter: `OfficeKit2/templates/module-svelte/`.**
   - Vite + Svelte 5 + TypeScript, with the source in the template and the build output being a ready module folder (`module.json`, `index.html`, separate `.js` files, assets; no inline scripts).
   - Includes types for the SDK (generate `ok.d.ts` from `core/sdk/ok.ts`).
   - Real module source lives in `OfficeKit2/modules-src/<id>/` and builds into `OfficeKit2/modules/<id>/`. **Commit the built output**, so the `modules` folder always runs without a build step.
   - Keep `templates/module-basic/` for plain-JS modules.
3. **`okpack` tool** in `OfficeKit2/tools/okpack/`, a Node script runnable as `npx okpack <command>` or via npm scripts:
   - `okpack check <folder>`: validates a module folder using **the same Rust validator as the core**. Add a CLI mode to the core exe, `officekit2.exe --check-module <folder>`, that prints plain-English problems and exits non-zero, so the rules can never drift apart. Also flag inline scripts and references to external URLs.
   - `okpack build`: runs the module's Vite build, then check.
   - `okpack pack`: produces `<id>-<version>.okmod`, a zip of the built folder. Installing `.okmod` files and signing are Phase 5; only produce the file now.
4. **Dev reload:** in development builds only, the core watches the modules folders. When a module's files change, it reloads that module's open webviews, and a changed `module.json` triggers a rescan. Release builds never watch.
5. Update `docs/module-api.md` with a "Build a module with Svelte" section and an `okpack` section.

## Part C: port Notes

Source in `OfficeKit2/modules-src/notes/`, built to `OfficeKit2/modules/notes/`. Port from 1.0's:
- `OfficeKit/src/features/Notes.svelte`
- `features/popups/QuickNote.svelte`
- `src/lib/markdown.ts` (+ tests)
- `fuzzy`, `highlight`, `noteTitle` and `fmtWhen` from `src/lib/util.ts`
- `note_write`, `note_set_trashed` and `note_append_today` from `src-tauri/src/storage.rs`. Their logic moves into the module's JS using `ok.files`; the core gets **no** Notes-specific Rust.

**Manifest:** id `notes`, permissions `["search"]` only. Contributions:
- page "Notes"
- commands "New note" and "Open daily log"
- hotkey `Ctrl+Alt+N` → pop-up `quick`
- settings: "Auto-save delay (ms)" (number, 600) and "Quick note saves to" (choice: "New note" / "Today's daily log", default "New note")

**Behaviour, matching 1.0:**
- **Main page:** a list of notes, pinned first and then newest first, with fuzzy search over the content and highlighting. Selecting a note opens it in an editor. Auto-save is debounced (the setting) and flushed when switching notes and when the page is hidden. There's a Markdown preview toggle, pin and unpin, and move to trash. A "Trash" view can restore notes. As in 1.0, notes are never permanently deleted.
- **Keyboard:** `N` creates a new note (when not typing), `Ctrl+F` focuses search, `Esc` leaves preview. A new note gets its file only once it has text.
- **Quick note pop-up** (`Ctrl+Alt+N`): a text box with focus ready.
  - `Tab` toggles between "new note" and "append to today's daily log".
  - `Ctrl+Enter` or `Esc` saves and closes.
  - Losing focus saves.
  - Nothing typed means nothing saved.
- **Quick Search:** `ok.search.publish` every note (title = first non-empty line without `#`; subtitle = date; keywords = the first ~200 characters). Republish after every change. Choosing a result opens Notes on that note.
- **Typed shortcut, as in 1.0:** typing `n buy toner` in Quick Search and pressing Enter saves "buy toner" as a new note without opening the main window. This needs an API addition; see Part D.
- **The main page and the pop-up are separate webviews.** When the pop-up saves, the open main page must update straight away. See Part D.

**Storage: plain files Ivan can copy his 1.0 notes into.**
- Notes are Markdown files in the module's own folder: `data\notes\files\` (`ok.files` paths at the root), with deleted ones in `.trash\`.
- File names match 1.0 exactly:
  - new note: `YYYY-MM-DD_HHMMSS <slug>.md` (slug rules from `slug()` in 1.0's `storage.rs`, with ` (2)` and up on a clash)
  - daily log: `YYYY-MM-DD daily log.md`, starting with `# Daily log YYYY-MM-DD` and adding lines `- HH:MM text`
- Pinned notes are `ok.storage` key `pinned` (a list of file names), like 1.0's `notes-meta.json`.
- Document in the module's README: "To bring your 1.0 notes across, copy the contents of `Documents\OfficeKit\Notes\` (including `.trash`) into `Documents\OfficeKit2\data\notes\files\`."

## Part D: API additions the port needs (all backward compatible, all in `docs/module-api.md`)

Add these, enforce them in Rust where they touch data or permissions, and extend `nosy` where they open new doors:

1. **`ok.files.list`** returns `modified` (ms since epoch) as well. Add **`ok.files.move(from, to)`**, which works inside the module's own folder only, for trash and restore. It's atomic where possible. Apply the same path checks; add `move` escape cases to the Rust tests and to `nosy` (moving into and out of another module's folder, `..`, drive letters).
2. **Sync between a module's own pages:** `ok.broadcast(name, data)` delivers `ok.on(name, ...)` to the module's **other** open webviews (pages and pop-ups), never to other modules. Add a `nosy` check that it can't reach `sample`.
3. **Typed commands in Quick Search:** a manifest command can declare `"prefix": "n"`. Typing `n` then a space then text in Quick Search shows "<command title>: <text>". Enter sends `{commandId, text}` to the module, which may run with no visible page.
   - This needs a **headless run**: the core creates the module's webview hidden, delivers the command, and the module calls `ok.done()` when finished (or a 10-second limit applies).
   - Prefixes must be unique. A clash means the later module's prefix is ignored, with a message in Settings → Modules.
   - Validate prefixes in the manifest: 1-3 lowercase letters.
4. **Open a specific item:** when a Quick Search result is chosen, the module already gets `{itemId}`. Make sure this works when the module was not open yet, including with idle-unloaded modules, and document it.

Write each change, with **what Notes needed and why**, in `OfficeKit2/docs/api-changes.md`. This is the "what we learned by using our own API" record.

## Tests and measurements

- Vitest for the Notes logic: slug and file naming (incl. clashes), daily-log append format, markdown (port 1.0's tests), title extraction, pinned ordering.
- Rust tests for `--check-module`, `files.move` (incl. escapes), broadcast scoping and prefix validation and clashes.
- `nosy` 100% PASS, including the new checks.
- `cargo test` and the existing `measure.ps1` modes all still pass.
- Measure with a release build on this machine, with 1,000 generated notes (a script; remove them afterwards):

| Measure | Target |
| --- | --- |
| Notes first open to list drawn, 1,000 notes | under 500 ms |
| Typing in the editor (keystroke to screen) | no visible lag; under 16 ms per keystroke |
| Fuzzy search keystroke to list updated, 1,000 notes | under 50 ms |
| `Ctrl+Alt+N` to text box ready (after first use) | under 150 ms |
| `n buy toner` + Enter to file saved | under 500 ms (headless, cold) |
| Pop-up save to main page updated | under 200 ms |
| Extra memory with Notes open | about 20 MB or less |
| Idle memory, nothing open | unchanged from Phase 1 (about 75 / 90 MB) |
| Starter template: copy, build, appears in OfficeKit | under 2 minutes, by following the docs only |

## Hand back

1. Commit on branch `v2-notes` (from `v2-core`) and push it.
2. Write `OfficeKit2/RESULTS-phase2.md` with:
   - what was built
   - the measurement table with real numbers
   - `nosy` results
   - the API changes (link to `api-changes.md`)
   - anything surprising
   - what Phase 3 (Images + PDF tools, which need file picking, heavy libraries and WASM) should know
3. Give Ivan a summary of three or four sentences in plain English, including how to copy his 1.0 notes in.

## Out of scope

Other tools (Images, PDF, Templates, Contacts, Reminders, Files), the scheduler and file-index services, installing `.okmod` files, signing, and updates.
