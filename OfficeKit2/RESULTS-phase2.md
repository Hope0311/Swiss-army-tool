# OfficeKit 2.0 – Phase 2 results (module kit + Notes)

Branch `v2-notes` (from `v2-core`). Release build (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2 158, this Windows 11 laptop. Memory = private working set of the app plus every `msedgewebview2.exe` under it. Notes numbers use **1,000 generated notes** (script `core/scripts/measure.ps1 -Mode notes`; they live only inside `core/test-run` and are deleted at the end of the run).

## What was built

**Part A, Phase 1 leftovers**
- Module icons are drawn in the sidebar and in Settings → Modules (neutral box when there is none).
- Settings → General → **Change data folder**: pick a folder, copy the data (never overwriting; backups stay behind) or start empty, OfficeKit restarts on the new folder. The choice is remembered in `%APPDATA%\OfficeKit2\location.json`. Portable mode still wins (the button is disabled and says why).
- Every screen was clicked through by a script (`measure.ps1 -Mode ui`, 29 checks pass): all Settings sections, rebinding and resetting a hotkey, per-module settings, theme switch reaching an open module, the permission prompt (off → on → Allow), the "update asks for new permissions" banner and prompt, "Don't enable", the not-responding dialog with **Wait** (it comes back after 15 s) and **Close it**. After every prompt the module's window is checked to be back exactly in the content area (within 1 px).

**Part B, module kit**
- `/_sdk/ok.css`: tokens, light/dark following the theme setting, buttons, inputs, list, toolbar, search box, empty state, split view, badge, prose. The SDK sets `data-theme` before first paint and fires `theme.changed`.
- `templates/module-svelte/` (Vite + Svelte 5 + TypeScript, `ok.d.ts` generated from `core/sdk/ok.ts`), `templates/module-basic/` kept (now also uses `ok.css`). Real source in `modules-src/<id>/`, built output committed in `modules/<id>/`.
- `tools/okpack`: `check`, `build`, `pack` (`.okmod` zip). `check` runs `officekit2-core.exe --check-module <folder>`, the same Rust validator as the core, plus inline-script, inline-handler and internet-link checks. Note: the exe is still called `officekit2-core.exe` (the crate name), not `officekit2.exe`.
- Dev reload: debug builds only; changed files reload that module's open pages, a changed `module.json` rescans (verified; release builds compile the watcher out).
- `docs/module-api.md` has the new "Build a module with Svelte", `okpack`, `ok.css`, typed commands, broadcast and dev-reload sections.

**Part C, Notes** (`modules-src/notes` → `modules/notes`, permissions `["search"]`, **no Notes-specific Rust**)
Main page (list pinned-first then newest, fuzzy search with highlighting, editor with debounced auto-save flushed on switch and on hide, Markdown preview, pin, trash and restore, never a permanent delete, `N` / `Ctrl+F` / `Esc`), Quick note pop-up (`Ctrl+Alt+N`, `Tab`, `Ctrl+Enter`/`Esc`, save on blur, nothing typed = nothing saved), Quick Search publishing after every change (done from any page, via an index kept in storage), `n buy toner` + Enter as a typed command with no window, and the main page updating from the pop-up. Files are named exactly as in 1.0 (`YYYY-MM-DD_HHMMSS <slug>.md`, ` (2)` on clash, `YYYY-MM-DD daily log.md` with `- HH:MM text` lines), pins are `ok.storage` key `pinned`. README in the module explains copying 1.0 notes across.

**Part D, API additions** (all backward compatible, `api` stays 1): `files.list` returns `modified`; `files.move`; `ok.broadcast`; typed commands (`prefix`, `entry`, headless run, `ok.done`); opening an item when the module or even the main window isn't open. Full reasons in [`docs/api-changes.md`](docs/api-changes.md).

## Measurements (release build, 1,000 notes)

| Measure | Target | Result | |
| --- | --- | --- | --- |
| Notes first open to list drawn | < 500 ms | **529–692 ms** after the webview is created (661–816 ms wall from the click). Mostly starting a new renderer process; reading and drawing 1,000 notes is a fraction of it. | **Miss** |
| Typing, keystroke to screen | < 16 ms | work (handler + Svelte + layout) **0.5 ms median, 1.1 max**; to next frame 1.7 ms median, 7.2 max | Pass |
| Fuzzy search keystroke to list updated | < 50 ms | **4 ms median, 23–25 ms worst** (first keystroke, every note matches) | Pass |
| `Ctrl+Alt+N` to text box ready (after first use) | < 150 ms | **37 ms median, 42 worst** (first creation 85 ms) | Pass |
| `n buy toner` + Enter to file saved | < 500 ms | **cold fresh start 114–119 ms**; first in a session 135–178 ms; warm 142–150 ms | Pass |
| Pop-up save to main page updated | < 200 ms | **22–24 ms** | Pass |
| Extra memory with Notes open | ≈ 20 MB | **+50 MB** with 1,000 notes (+29 MB with 5 notes; `sample` is +16 MB) | **Miss** |
| Idle memory, nothing open | ≈ 75 / 90 MB | **75–76 MB / 90–92 MB** (unchanged) | Pass |
| Starter: copy, build, appears | < 2 min | **12 s** with a warm npm cache (copy, edit id, `npm install`, `npm run build`, checked); it then shows in the module list | Pass |
| Other | | cold start 572–634 ms to shown; exe 4.34 MB; `module_call` p50 0.3 ms, p95 0.5 ms; scan 0.09 ms/module with 25 modules; 20,000-item search 1.3 ms in Rust; watchdog flags a frozen module at 5.2 s with the others still answering | Pass |

The two misses and what I did: **Open time** is a Svelte app in a brand-new renderer; the page itself says "ready" ~530 ms after creation, 1,000 notes read and drawn included. I capped the drawn rows at 150 ("Show more" adds 300) which fixed search (it was 134 ms worst) and trimmed memory, but did not get under the targets. **Memory**: a Svelte page with data costs about 30 MB per renderer on top of the shared processes; with 1,000 notes roughly 20 MB more (strings, V8 heap, list). Dropping a cached lower-case copy of each note changed nothing. Realistic target for a module like this is 30–50 MB; I'd rather keep the 20 MB goal for light modules and make Notes a "normal" one. Options if it matters: load note text lazily (title/preview from an index in storage, content only when opened) which would help both numbers at the cost of searching over saved previews only.

## `nosy`

**33 / 33 PASS** plus 5 host-side checks (22 before). New checks: `files.move` out of the folder with 11 escape paths and in from 8 (drive letters, `..`, `\`, absolute, device names, Sample's real folder), nothing moved or arrived (checked on disk by the core, including a file planted in Sample's folder), control move inside its own folder works, broadcast accepted for own pages, broadcast while claiming to be Sample (the core then confirms Sample heard nothing, with a control that proves Sample's listener works), reserved event names refused, 300 KB message refused, bad name refused, `ok.done()` does nothing in a normal page. Both new core commands (`data_dir_pick`, `data_dir_set`) are in the "call every core command directly" list and are refused.

Other tests: `cargo test` **49 pass** (was 34; new: `--check-module` rules, move escapes incl. a junction, broadcast scoping and names, prefix validation and clashes, typed-command parsing, data-folder copy and pointer, theme injection safety, dev-watch fingerprints); Vitest **32 pass** (slug and naming incl. clashes, daily-log format, markdown, titles, pin order, search items, fuzzy, dates); okpack `node --test` 2 pass; `measure.ps1` modes nosy, ui, datadir (moves the folder, restarts, data follows), notes, notes-typed, idle, cold, auto all run. Mode `hotkey` runs but its outside-window poll still can't see the pop-up (known from Phase 1; app-side timings are in the log).

## Surprising things

- **A bug in 1.0's Markdown preview**: a quote inside a link address broke out of the `title` attribute. Fixed in the port (it couldn't run code under the module CSP, but it was wrong).
- Quick Search on an item silently did nothing once the main window had been closed to the tray (the page was created in a window that didn't exist). Fixed; there is an automated check for it.
- A hidden window is enough to host hidden webviews (typed commands start in ~115 ms cold).
- Windows screenshots of the whole screen did not contain the OfficeKit window (it wasn't on the captured screen), so the UI checks are DOM and window-position checks, not pictures. I deleted those images.
- One thing I could not script: clicking the **Approve** button itself (the script calls the command behind it and the banner's text is checked); please click it once by hand.

## For Phase 3 (Images + PDF)

- File picking works (`files:pick`/`files:save`) but there is no "save into a chosen folder" or "pick a folder"; batch tools will want it.
- Every open module is its own renderer: budget **~30 MB** for a Svelte page before data, more with big libraries or WASM. Keep heavy work in a worker/WASM and release buffers.
- Use `ok.broadcast` + storage for multi-window sync; use typed commands only for tiny, fast jobs (10 s limit).
- Keep module data under `data\<id>\`: it is what the data-folder change copies.
- Rendering thousands of rows needs paging (see Notes).
