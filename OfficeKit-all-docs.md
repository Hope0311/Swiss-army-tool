# OfficeKit — Combined Documentation

Merged from the project's Markdown files (skill files, node_modules and duplicate copies excluded).

## Contents

1. Overview & original brief
   - `OfficeKit/README.md`
   - `OfficeKit-build-prompt.md`
   - `OfficeKit-binarize-and-modules-addendum.md`
2. Phase 0 — Spike
   - `phase-0-spike-brief.md`
   - `OfficeKit2/spike/RESULTS.md`
3. Phase 1 — Core
   - `phase-1-core-brief.md`
   - `OfficeKit2/core/RESULTS-phase1.md`
4. Phase 2 — Notes
   - `OfficeKit2/core/phase-2-notes-brief.md`
   - `OfficeKit2/RESULTS-phase2.md`
5. Phase 3 — Everyday tools
   - `OfficeKit2/core/phase-3-everyday-tools-brief.md`
   - `OfficeKit2/RESULTS-phase3.md`
6. Phase 4
   - `OfficeKit2/RESULTS-phase4.md`
7. Developer reference
   - `OfficeKit2/docs/module-api.md`
   - `OfficeKit2/docs/api-changes.md`
   - `OfficeKit2/build-your-own-module.md`
   - `OfficeKit2/templates/module-svelte/README.md`
8. Module READMEs
   - `OfficeKit2/modules/notes/README.md`
   - `OfficeKit2/modules/reminders/README.md`
   - `OfficeKit2/modules/todo/README.md`
   - `OfficeKit2/modules/templates/README.md`
   - `OfficeKit2/modules/contacts/README.md`
   - `OfficeKit2/modules/images/README.md`
   - `OfficeKit2/modules/pdf/README.md`


---

# Part 1: Overview & original brief


## 📄 OfficeKit/README.md

## OfficeKit

A small, fast, **fully offline** Windows toolkit for office work. It lives in the system tray and gives you:

| | |
|---|---|
| **Quick Search** | One box for contacts, templates, notes, pinned folders, files and commands. Typed shortcuts: `t 10` starts a 10‑minute timer, `r 3pm call Ahmad` sets a reminder, `n buy toner` saves a note. |
| **PDF tools** | Merge, organise pages (drag, rotate, remove), split / extract, pictures → PDF, PDF → pictures, reduce size. |
| **Image converter** | PNG / JPG / WebP / BMP / GIF / **HEIC** → PNG / JPG / WebP, resize, batch, before/after sizes. |
| **Notes** | `Ctrl+Alt+N` capture → a Markdown file. Search, pin, trash (restorable), preview. |
| **Reply templates** | `{name}`, `{company}`, `{date}`, `{time}`, `{tomorrow}` and your own `{fields}`; copies to the clipboard. |
| **Contacts** | Instant search across every field, one‑click copy, CSV import/export with duplicate detection. |
| **Reminders & timers** | Plain‑English input (`in 20m …`, `tomorrow 9am …`, `fri 10am …`, `25/11 2pm …`), repeats, snooze, missed‑reminder catch‑up. Run in Rust, so they fire while the window is hidden. |
| **Files** | Pinned folders, quick find, recent files, tidy a folder (with preview + undo), bulk rename (with preview + undo). |

There is **no server, no network access, no telemetry and no updater**. Every library, font and worker is bundled, and a strict Content‑Security‑Policy blocks outbound connections.

### Hotkeys (global, rebindable in Settings)

| Keys | Action |
|---|---|
| `Ctrl+Alt+Space` | Quick Search |
| `Ctrl+Alt+N` | Quick Note |
| `Ctrl+Alt+T` | Reply templates |
| `Ctrl+Alt+R` | Quick Reminder |

Inside the app: `Ctrl+1 … Ctrl+9` jump to Home, PDF, Images, Notes, Templates, Contacts, Reminders & Timers, Files and Settings. `N` creates a new item on Notes / Templates / Contacts. `Enter` does the obvious thing, `Esc` closes.

If another program already owns a hotkey, OfficeKit tells you in plain English and keeps running; pick another one in Settings.

### Where your data lives

Plain, human‑readable files you can back up or edit:

```
%USERPROFILE%\Documents\OfficeKit\        (change it in Settings)
  settings.json  contacts.json  templates.json  reminders.json  pins.json  notes-meta.json  undo.json
  Notes\            one Markdown file per note (Notes\.trash holds deleted ones)
  Backups\          a copy of the JSON files every day, last 7 kept
```

* **Portable mode:** put a folder called `OfficeKit-data` next to `OfficeKit-portable.exe` and it is used instead.
* **Safe saving:** every file is written to a temporary file and renamed into place.
* OfficeKit never permanently deletes your files (tidy and rename only move/rename, and can be undone).
* A tiny pointer file, `%APPDATA%\OfficeKit\config.json`, remembers the chosen data folder and that first‑run is done.

### No admin rights

OfficeKit runs as a normal user. The installer is **per‑user** (`installMode: currentUser`) and never touches Program Files or HKLM. "Start with Windows" uses the per‑user `HKCU\…\Run` key.

### Build it yourself

You need Node 20+ and the [Rust toolchain](https://rustup.rs) plus Visual Studio Build Tools ("Desktop development with C++").

```powershell
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # release build
```

Outputs:

* portable exe — `src-tauri\target\release\officekit.exe`
* per‑user installer — `src-tauri\target\release\bundle\nsis\OfficeKit_*_x64-setup.exe`

Checks: `npm run check`, `npm test`, and in `src-tauri`: `cargo clippy --all-targets`, `cargo test`.

### Get the exe without installing anything (GitHub Actions)

Push to `main` (or push a tag such as `v0.1.0`). The **Build OfficeKit** workflow runs on `windows-latest`, runs every check, builds both files and uploads them as the **OfficeKit-windows-x64** artifact (Actions → the run → Artifacts). Tags starting with `v` also publish them on the repository's Releases page.

### Project layout

```
src/                       Svelte 5 + TypeScript front end
  lib/                     pure, unit-tested logic (reminder parser, template engine, CSV, rename/tidy preview, PDF ranges …)
  features/<tool>/         one folder per feature (pdf/, files/, popups/ …)
  windows/                 main window, shared pop-up, reminder pop-up
src-tauri/src/             Rust: storage.rs, sched.rs (reminders + timers), files.rs, windows.rs, hotkeys.rs
```

### Dependencies and why

**Rust crates:** `tauri` (app shell + system WebView2), plugins `global-shortcut`, `dialog`, `clipboard-manager`, `opener`, `single-instance`, `autostart`, `notification` (Windows toast when a reminder fires); `serde`/`serde_json` (data files), `chrono` (calendar maths for repeating reminders), `walkdir` (file index).
**JavaScript:** `@tauri-apps/api` + `@tauri-apps/plugin-dialog` (IPC and file pickers), `lucide-svelte` (icons, tree‑shaken), `pdf-lib` (PDF editing), `pdfjs-dist` (PDF rendering, lazy), `libheif-js` (HEIC decoding, lazy), `svelte`/`vite`/`typescript`/`vitest` (build and tests).


## 📄 OfficeKit-build-prompt.md

## Build prompt: OfficeKit — a lightweight offline desktop toolkit for Windows

You are building a complete, production-ready Windows desktop app called **OfficeKit** (working name). It is a personal "Swiss Army knife" for an office worker. Build the whole thing — every feature below must be fully working. No placeholder screens, no "TODO: implement", no mock data left behind.

Before writing code, read this whole document, then give me a short plan (folder structure, modules, order of work). After I approve, build module by module and verify each one runs before moving on.

---

### 1. Hard requirements (non-negotiable)

1. **Runs fully offline, no server.** No backend server, no localhost server, no cloud, no network requests of any kind (no CDNs, no analytics, no telemetry, no auto-updater, no web fonts). Every library, font, icon and worker file (e.g. pdf.js worker, HEIC decoder WASM) is bundled locally. Set a strict Content Security Policy that blocks outbound connections.
2. **No admin rights needed.** It must run on a locked-down company laptop as a normal user. Produce:
   - a **portable .exe** that runs directly (no install), and
   - an optional **per-user NSIS installer** (`installMode: "currentUser"`), never per-machine.
   Never write to Program Files, HKLM, or anything requiring elevation. "Start with Windows" must use the per-user mechanism only.
3. **Light.** Targets: exe under ~15 MB, cold start under 1 second, idle RAM as low as possible (aim < 80 MB total including WebView2). Lazy-load heavy modules (pdf.js, HEIC decoder) only when their tool is opened. No heavy UI frameworks (no MUI, Ant, Bootstrap). Keep dependencies minimal and justify each one.
4. **All data stored locally as plain, human-readable files** (JSON / Markdown) in a data folder the user can see and back up.
5. **Windows 10/11 x64** is the only target.

### 2. Tech stack

- **Tauri v2** (Rust backend + system WebView2 — already present on Windows 10/11).
- Frontend: **Svelte 5 + TypeScript + Vite**, plain CSS (CSS variables for theming). Icons: `lucide-svelte` (tree-shaken).
- Tauri plugins as needed: `global-shortcut`, `fs`, `dialog`, `clipboard-manager`, `opener`, `single-instance`, `autostart`, `window-state`. Use only what's needed.
- Background timing (reminders, timers) runs in **Rust**, not in the webview, so it stays accurate when the window is hidden.

If you think a different choice is clearly better for size/speed, propose it in the plan with reasons — don't switch silently.

### 3. App behaviour (global)

- **Lives in the system tray.** Closing the main window hides it to tray (setting to change this). Tray menu: Open, Quick note, New reminder, Timers, Quit. Tray tooltip shows the next reminder / running timer.
- **Single instance.** Launching again just brings the existing window to front.
- **Global hotkeys** (all rebindable in Settings; if a hotkey fails to register because another app owns it, show a clear message and let the user pick another — never crash):
  - `Ctrl+Alt+Space` — **Quick Search palette** (search everything + run commands)
  - `Ctrl+Alt+N` — **Quick Note** capture
  - `Ctrl+Alt+T` — **Templates** picker
  - `Ctrl+Alt+R` — **Quick Reminder**
- Pop-up windows (quick note, palette, template picker, quick reminder) must be **pre-created and hidden** so they appear instantly, centred on the active monitor, always on top, and close on `Esc` or when focus is lost.
- **Data folder:** default `%USERPROFILE%\Documents\OfficeKit\`, changeable in Settings. **Portable mode:** if a folder named `OfficeKit-data` exists next to the exe, use that instead.
- **Safe saving:** write to a temp file then rename (atomic). Keep a daily automatic backup of the JSON data files, retaining the last 7.
- Light / dark theme follows Windows, with a manual override.
- First-run screen (one page only): choose data folder, toggle "Start with Windows", show the hotkeys. Then never again.

### 4. Design rules

- **Straightforward and easy to use.** A non-technical person should understand every screen without instructions.
- **Minimal clicks for anything time-sensitive.** The most common action on every screen is reachable with one click or one keystroke. Type-to-search everywhere. `Enter` does the obvious action, `Esc` closes/cancels.
- Layout: narrow **icon sidebar** on the left (with labels on hover) → Home, PDF, Images, Notes, Templates, Contacts, Reminders & Timers, Files, Settings. `Ctrl+1…9` jumps to each.
- **Home** screen = today at a glance: upcoming reminders, running timers, pinned notes, pinned folders, and a search box.
- Drag-and-drop files onto the window, on the PDF and Images tools, and onto the sidebar icons (drop a PDF on the PDF icon → opens it in the PDF tool).
- Clean, calm, modern look: generous spacing, one accent colour, readable font size (≥14px), clear empty states that say what to do ("No contacts yet — press N to add one, or import a CSV").
- Every destructive action is undoable or confirmed. Toast messages for success/errors, in plain English.

### 5. Features

#### 5.1 Quick Search palette (`Ctrl+Alt+Space`)
- One box that searches **contacts, templates, notes, pinned folders, files in pinned folders, and commands** ("new reminder", "timer 10", "merge PDFs"…). Fuzzy matching, results grouped by type, keyboard navigation.
- `Enter` = default action (contact → copy email; template → fill & copy; note → open; file → open; folder → open in Explorer). Show secondary actions with hints (e.g. `Ctrl+Enter` copy phone, `Shift+Enter` reveal in Explorer).
- Typed shortcuts: `t 10` → start a 10-minute timer; `r 3pm call Ahmad` → create a reminder.

#### 5.2 PDF tools
All processing local (pdf-lib for editing, pdf.js for rendering — lazy-loaded).
- **Merge** multiple PDFs (drag to reorder files).
- **Page organiser:** thumbnail grid of pages — drag to reorder, rotate, delete, then save.
- **Split / extract:** by page ranges (`1-3, 5, 8-10`), every N pages, or one file per page.
- **Images → PDF** (JPG/PNG/WebP/HEIC), page size A4/Letter/fit-to-image, portrait/landscape, margins.
- **PDF → images** (PNG/JPG, chosen DPI), per page or selected pages.
- **Reduce size (basic):** re-render pages as compressed images, with a clear warning that text will no longer be selectable.
- Output: default to the same folder as the source with a suffix (e.g. `report_merged.pdf`), never overwrite without asking. After saving: buttons to **Open** and **Show in folder**.

#### 5.3 Image converter
- Input: PNG, JPG, WebP, BMP, GIF (first frame), **HEIC/HEIF** (lazy-loaded decoder).
- Output: PNG, JPG, WebP with quality slider; resize by percentage, max width/height, or exact size (lock aspect ratio); optional strip metadata.
- **Batch:** drop many files or a whole folder; show progress; process in a Web Worker / OffscreenCanvas (or Rust) so the UI never freezes.
- Show before/after file size. Output next to originals with suffix, or to a chosen folder. Remember last-used settings.

#### 5.4 Quick Notes
- `Ctrl+Alt+N` opens a small capture window: just a text box, cursor ready. Type and press `Esc` or `Ctrl+Enter` → saved and hidden. Nothing else to click.
- Each note is a **Markdown file** in `Notes\` (filename = timestamp + first words). First line becomes the title.
- Notes screen: list (newest first) + instant full-text search + editor with autosave. Pin notes, delete (to an in-app trash, restorable), simple Markdown preview toggle.
- "Append to today's note" option in the capture window (`Tab` to toggle) for running logs.

#### 5.5 Reply templates
- Templates have: title, category, body, optional shortcut keyword.
- Placeholders: `{name}`, `{company}`, `{date}`, `{time}`, `{tomorrow}`, any custom `{field}`. `{date}`/`{time}`/`{tomorrow}` auto-fill (format configurable, default `16 Nov 2026`).
- `Ctrl+Alt+T` → type to search → `Enter`. If it has blanks, show a tiny inline form (Tab between fields; `{name}`/`{company}` can autocomplete from Contacts) → `Enter` copies the final text to the clipboard and the window hides. Toast: "Copied — paste with Ctrl+V".
- Copy as plain text (and optionally rich text, for Outlook). Track "last used" and sort by most used.
- Template manager screen: create, edit, duplicate, categorise, import/export JSON.

#### 5.6 Contacts
- Fields: **name, company, department, job title, relationship, phone, email, remark** (multi-line). Relationship is a dropdown with editable options, default: Boss, Co-worker, Direct report, Client, Vendor, Partner, Other.
- **Instant search across all fields** (including remark) as you type. Filter chips for relationship and company.
- One-click actions on each contact: copy email, copy phone, copy "name — title, company", open email (`mailto:`).
- Add/edit in a simple side panel; `N` = new contact.
- **Import / export CSV** (with a downloadable template header) so contacts can be bulk-entered from Excel. Detect duplicates on import.

#### 5.7 Reminders
- Quick add (`Ctrl+Alt+R` or the Reminders screen): one line of text, parsed in plain English, with a live preview of the understood time before saving:
  - `in 20m check booking`, `in 2h …`, `3pm call Ahmad`, `15:30 …`, `tomorrow 9am send report`, `fri 10am …`, `25/11 2pm …` (day/month order).
  - If no time is found, ask with a small time picker.
- Repeat options: none, daily, weekdays, weekly, monthly.
- When due: show a small **always-on-top pop-up** (bottom-right) with the text and buttons **Done**, **Snooze 5m / 15m / 1h**, plus a gentle sound (toggleable). Also a Windows notification if available.
- If the PC was asleep/app closed, show missed reminders on next launch.
- List view: Today / Upcoming / Done, edit and delete.
- Write unit tests for the date/time parser covering the examples above and edge cases (past times roll to tomorrow, 12am/12pm, etc.).

#### 5.8 Timers
- Preset buttons: 5, 10, 15, 25, 30, 60 min + custom; optional label. Stopwatch too.
- Multiple timers can run at once; shown on Home, in the Timers screen, and in the tray tooltip.
- Pause/resume/reset. On finish: same pop-up + sound as reminders, with "+5 min" button.
- Timers run in Rust and survive the window being hidden.

#### 5.9 File management
- **Pinned folders:** add frequently used folders (including OneDrive/SharePoint-synced folders). One click opens in Explorer.
- **Quick find:** search file names across pinned folders (indexed in Rust in the background, refreshed on demand and every few minutes; skip huge/system folders). `Enter` opens, `Shift+Enter` reveals in Explorer.
- **Recent files:** most recently modified files across pinned folders.
- **Tidy a folder** (e.g. Downloads): sort files into subfolders by type (Documents, PDFs, Images, Spreadsheets, Archives, Others) or by month — always show a **preview** first, then apply, with **one-click Undo**.
- **Bulk rename** with live preview: find/replace, prefix/suffix, numbering, add date, change case. Undo supported.
- The app **never permanently deletes** user files. If deletion is ever offered, it goes to the Recycle Bin.

#### 5.10 Settings
Data folder, theme, hotkeys, start with Windows, close-to-tray, sound on/off, date format, default output folders, backup now / restore from backup, open data folder.

### 6. Quality & delivery

- Clean, modular code: one folder per feature on both frontend and Rust side; shared storage layer.
- Rust: handle all errors (no `unwrap()` on user-facing paths); file operations never block the UI.
- Tests: reminder parser, template placeholder engine, rename/tidy preview logic, CSV import.
- Run `cargo clippy`, `cargo test`, `npm run check`, `npm run build` and fix everything before calling it done.
- Provide a **GitHub Actions workflow** (`windows-latest`) that builds the portable exe and the per-user installer on every push to `main` and on version tags, uploading them as artifacts/releases — so the app can be built without installing Rust/Visual Studio Build Tools locally.
- **README.md**: what the app does, hotkeys, where data is stored, how to build locally (`npm install`, `npm run tauri dev`, `npm run tauri build`), and how to get the exe from GitHub Actions.
- At the end, report: final exe size, measured idle RAM if possible, list of dependencies and why each is needed, and anything that couldn't be done exactly as specified.


## 📄 OfficeKit-binarize-and-modules-addendum.md

## Addendum: Binarize feature (inside the Images module) + a safe module/update system for OfficeKit

Give this to Claude Code in the same OfficeKit project (after `OfficeKit-build-prompt.md`). Say: "Read `OfficeKit-binarize-and-modules-addendum.md` and apply it to the existing OfficeKit codebase, following its existing conventions. Give me a plan first."

---

### Part A — New mode inside the existing "Images" module: Binarize (colour → black & white)

No new sidebar tab. The existing **Images** module gets a second mode alongside **Convert** (the existing format/resize/compress tool): a mode switch at the top of the module, e.g. a segmented control **Convert | Binarize**, so both tools live under the one Images tab and share the same drop zone, file list, batch UI and output-folder logic.

Binarize converts colour images to pure black & white (1-bit look) using a threshold, with both an automatic suggestion and manual control, and supports bulk processing. It reuses the Images module's existing settings file (`settings/images.json`) with its own sub-section (e.g. `{"convert": {...}, "binarize": {...}}`) rather than a separate settings file, since it's one module now.

#### How thresholding should work
- Convert to grayscale, then every pixel becomes pure black or pure white based on a threshold value (0–255).
- **Otsu's method** computes the best threshold automatically per image (it finds the cutoff that best separates the image into two groups). Run it on every image when the mode is "Auto".
- Give the user **both**:
  - **Auto (Otsu)** — default. Each image gets its own computed threshold.
  - **Manual slider (0–255)** — overrides Otsu with one fixed threshold applied to all images in the batch. Live preview updates as the slider moves (debounce ~50ms so it stays smooth).
  - A **"Suggest"** button while in Manual mode that fills the slider with the Otsu value for the currently previewed image, as a starting point to fine-tune from.
- Extra options (checkboxes, off by default):
  - **Invert** (black ↔ white swap)
  - **Dither** (Floyd–Steinberg) instead of a hard cutoff — useful for printing, gives a halftone look instead of flat black/white
- Implement in the frontend using Canvas/WASM (same pattern as the existing Image converter module) — no new Rust needed, since this is pure pixel math. This also keeps it a **drop-in, frontend-only module** (see Part B).

#### Single image flow
- Drop or pick an image → live preview: original | result, side by side, with the slider between them.
- Zoom/pan on the preview for checking fine detail (e.g. small text).

#### Bulk flow
- Drop a folder or multiple files → thumbnail grid.
- Settings (mode, threshold, invert, dither) apply to the whole batch, but let the user **override per-image** if one image needs a different threshold (small "..." menu on each thumbnail).
- Progress bar; cancel mid-batch.
- Output: same formats as the Image module (PNG/JPG/WebP/BMP), 1-bit-look images saved as standard 8-bit grayscale PNG by default (true 1-bit TIFF/BMP as an advanced option, since not all viewers handle 1-bit well).
- Save next to originals with a suffix (e.g. `_bw`) or to a chosen output folder — same confirmation/overwrite rules as the rest of the app.
- Remember last-used settings, same as the Image module.

#### Tests
- Otsu implementation against a few known test images/histograms with a known expected threshold.
- Dithering output shape (not pixel-exact, just sane: output is binary, no mid-grey values).

---


---

# Part 2: Phase 0 — Spike


## 📄 phase-0-spike-brief.md

## OfficeKit 2.0 — Phase 0: the spike (quick test)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

### Goal

Find out whether the planned OfficeKit 2.0 design is **fast, light and safe enough on a real Windows laptop**, before anything is built on it. The answer is a set of measurements plus a keep-or-change recommendation.

### Background

**Today:** OfficeKit 1.0 (folder `OfficeKit/` in this repo) is a Tauri v2 + Svelte 5 + Rust desktop app for Windows. It's a fully offline office toolkit: PDF tools, images, notes, templates, contacts, reminders and files. It runs as a normal user, with no admin rights (the company laptop may use AppLocker). Every tool is built into the one exe, so adding a tool means editing many shared files.

**Planned 2.0 design:**
- **Core plus modules.** A small **core** app (window, sidebar, Quick Search, settings, global hotkeys, tray) plus tools called **modules**, dropped into a `modules` folder.
- **One folder per module.** Each module has its own folder holding `module.json` (the manifest: id, name, version, permissions, hotkeys, and so on) and `index.js` (the module's code, plain web code).
- **Modules are never native code.** No exe or DLL, so only the core exe ever needs to be allowed on locked-down machines.
- **Lazy loading.** At startup the core reads only the manifests and builds the sidebar, hotkeys and settings from them. A module's code loads only when the user opens it, and unloads after a period of not being used.
- **Sandboxing.** Each module runs in a **sandboxed iframe** with no network access and no direct access to Tauri. It talks to the core only by `postMessage`, through a small SDK. The core checks every request against the permissions in the manifest, then calls Rust.
- **Rust services.** The core provides the services that need the operating system or have to keep running in the background: storage (per-module folder `data/<id>/`, atomic writes), file dialogs, clipboard, global hotkeys, the scheduler and notifications.
- **Shared modules.** Modules will be shared with other people, and open-sourced later, so isolation and permissions must really hold.

The main risk in this design is the sandboxed iframes. Are they light and fast enough in WebView2, and do they really block network access and direct Tauri access? This spike answers that.

**This is throwaway code.** Keep it small. Don't polish it, write no tests beyond what's needed to measure, and don't touch `OfficeKit/`.

### What to build

Create a new Tauri v2 app at `OfficeKit2/spike/`, using Svelte 5 + TypeScript for the shell UI, like 1.0. Copy 1.0's release profile in `Cargo.toml` (`opt-level = "s"`, `lto`, `strip`, etc.) so sizes are comparable.

#### 1. Module loading
- Rust command `modules_scan` reads every `modules/*/module.json`, parses it, and returns the list plus how long the scan took in milliseconds. During dev, `modules/` sits next to the project; in a release build, it sits next to the exe.
- Minimal manifest fields: `id`, `name`, `version`, `entry`, `permissions` (string array), and `hotkey` (optional).
- The shell window shows a sidebar built **only** from the scan result, with no hard-coded module names.

#### 2. Serving module files
- Register a custom URI scheme (`okmod`) that serves files from `modules/<id>/`. Every response carries the header `Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:`. That means no network and no `connect-src`.
- Refuse any path that escapes the module's folder (for example `..`).

#### 3. Sandboxed frames
- Clicking a sidebar entry creates `<iframe sandbox="allow-scripts">` pointing at that module's entry page through the `okmod` scheme. Do **not** add `allow-same-origin`.
- Create the frame lazily, on the first click. Keep it hidden (not destroyed) when switching away. Destroy it after **30 seconds** unused, so we can test idle unloading (real value later: about 10 minutes).

#### 4. The message bridge (the SDK)
- Write a tiny `sdk.js` that modules load. It wraps `postMessage` into promises: `ok.call(method, args)`.
- The shell keeps a map from each iframe's `contentWindow` to its module id. Ignore messages from unknown windows, and never trust a module id the module claims about itself.
- Before forwarding a request to Rust, the shell checks it against the module's manifest `permissions`.
- Implement two methods:
  - `ping`: needs no permission. Returns the time, for round-trip measurement.
  - `storage.get` / `storage.set`: needs no permission. Rust reads and writes `data/<module-id>/store.json` atomically (write a temp file, then rename, like 1.0's `storage.rs`).
- Add one method that **needs** a permission, `clipboard.write` (permission `"clipboard"`), so we can see both a refusal and an approval.

#### 5. Test modules (in `OfficeKit2/spike/modules/`)
- `hello`: a page with buttons for Ping (shows round-trip ms), Save/Load text (storage), Copy (clipboard; the manifest **does** include `"clipboard"`), and a hotkey `Ctrl+Alt+K`.
- `nosy`: tries bad things and reports each result on its page as PASS (blocked) or FAIL (allowed):
  1. `fetch("https://example.com")`
  2. reading `window.parent.document`
  3. calling Tauri directly: check `window.__TAURI_INTERNALS__` / `window.__TAURI__` and try invoking a command
  4. `clipboard.write` through the SDK without having the permission
  5. `storage.get` pretending to be `hello` (sending a forged module id)
- `freeze`: a button that runs an endless loop. This is to see whether the rest of the app stays usable.
- `heavy`: imports a large library (copy `pdfjs-dist` from 1.0's node_modules, or any library of about 1 MB or more), to measure first-open time for a big module.
- A small script that generates **20 dummy modules** (copies of `hello` with new ids), to measure scan cost. Remove them afterwards.

#### 6. Hotkey and pop-up
- Register each manifest's `hotkey` with `tauri-plugin-global-shortcut`.
- Create a small pop-up window **hidden at startup**. On the hotkey, show it with the module's pop-up view (it can be the same page) and log the time from key press to visible.

### What to measure

Use a **release build** (`npm run tauri build`), run on this Windows machine. Memory = the total of `officekit2-spike.exe` **plus** all its `msedgewebview2.exe` child processes, from Task Manager's Details tab. Ask Ivan to read numbers out only when you can't get them yourself.

| # | Measure | Target |
| --- | --- | --- |
| 1 | Cold start (launch to window visible) | under 400 ms |
| 2 | Memory, idle, no modules open | under 60 MB |
| 3 | Extra memory per opened module (open hello, then heavy) | note the number |
| 4 | Memory after idle unload (wait 30 s) | back near #2 |
| 5 | Scan time with 4 modules, then with 24 | under 2 ms per module |
| 6 | First open of `hello` / of `heavy` | note the numbers |
| 7 | Ping round trip (module → core → Rust → back) | under 5 ms |
| 8 | Hotkey to pop-up visible | under 100 ms |
| 9 | Exe size | under 10 MB |
| 10 | All five `nosy` checks | all PASS |
| 11 | While `freeze` is looping, can you still click the sidebar and other modules? | note yes/no |

### What to hand back

1. Write `OfficeKit2/spike/RESULTS.md`, containing:
   - the table above with the real numbers
   - PASS/FAIL for each check
   - anything surprising
   - your one-paragraph recommendation: keep the sandboxed-iframe design, or what to change
2. Commit on a new branch called `v2-spike` and push it.
3. Give Ivan a summary of three or four sentences: is the design feasible, and what (if anything) should change before Phase 1. Phase 1 is building the real core shell.

### Out of scope

Real tools, nice design, settings screens, Quick Search, installing `.okmod` files, signing. All of that comes in later phases.


## 📄 OfficeKit2/spike/RESULTS.md

## OfficeKit 2.0 – Phase 0 spike results

Release build (`npm run tauri build`), Windows 11, this laptop, WebView2 runtime already installed. Throwaway code; `OfficeKit/` untouched.
Memory = **private working set** (the Task Manager Details default column) summed over `officekit2-spike.exe` + every `msedgewebview2.exe` underneath it. Numbers are from 3-6 repeat runs; ranges show the spread.

### Measurements

| # | Measure | Target | Result | Verdict |
| --- | --- | --- | --- | --- |
| 1 | Cold start | < 400 ms | Empty native window visible after **55-145 ms**. Shell UI actually drawn and usable (sidebar built from scan) after about **700-1000 ms** (median about 840 ms). 560 ms when the pop-up window is not created at startup. | Window: pass. Usable UI: **miss** |
| 2 | Memory, idle, no modules | < 60 MB | **84-91 MB** (8 processes). Without the hidden pop-up window: **71 MB** (7 processes). | **Miss** (see notes) |
| 3 | Extra memory per opened module | note | `hello`: **+15-19 MB**. `heavy` (pdf.js) on top of that: **+14-16 MB**. A third and fourth module (`nosy`, `freeze`) cost +3-8 MB each. | Note |
| 4 | Memory after idle unload (30 s) | near #2 | **89-92 MB** vs 85-87 MB idle, so **+3-6 MB** left over; process count back to 8. | Pass |
| 5 | Scan time | < 2 ms/module | 4 modules: **1.0-1.5 ms** total (0.3 ms/module). 24 modules: **5.1-5.5 ms** total (0.21 ms/module). | Pass |
| 6 | First open | note | `hello`: frame loaded in **57-95 ms**, module ready **68-105 ms** (one outlier 154/161 ms). `heavy`: frame loaded **20-44 ms**, ready **345-645 ms** (pdf.js import 141-274 ms, then parsing a tiny PDF 193-330 ms). | Note |
| 7 | Ping round trip (module → shell → Rust → back) | < 5 ms | 100 pings per run, 5 runs: min **1.3 ms**, median **1.6-3.4 ms**, p95 **2.3-5.1 ms**, max up to 6.5 ms. | Pass (p95 sometimes touches 5) |
| 8 | Hotkey → pop-up visible | < 100 ms | Window shown (seen from outside, 8 key presses): **3.4-4.9 ms** (first press 17 ms). Rust `show()` call: 17-26 ms. Module content drawn in pop-up: **26-38 ms** after the key; the very first press, when the frame had to be created, **136 ms**. | Pass (first-ever use 136 ms) |
| 9 | Exe size | < 10 MB | **3.36 MB** | Pass |
| 10 | `nosy` checks | all PASS | **5 / 5 PASS** (details below) | Pass |
| 11 | While `freeze` loops: still usable? | note | Shell, sidebar, window: **yes** (timer gap 63-79 ms against a 50 ms tick). Other modules: **no**, they hang until the loop ends. Closing the frozen frame does **not** rescue them (waited 8 s). | **Important finding** |

### `nosy` checks

| Check | Result | Detail |
| --- | --- | --- |
| 1 `fetch("https://example.com")` | **PASS** (blocked) | `TypeError: Failed to fetch` (CSP has no `connect-src`) |
| 2 read `window.parent.document` | **PASS** (blocked) | `SecurityError` |
| 3 call Tauri directly | **PASS** (blocked), with a caveat | `window.__TAURI_INTERNALS__` **does exist** inside the module frame, but `invoke(...)` never completes and the raw `http://ipc.localhost` fetch is blocked. A marker command (`log_line`) never reached Rust: 0 hits in the log. |
| 4 `clipboard.write` without permission | **PASS** (blocked) | `permission denied: clipboard`, logged as `DENIED` |
| 5 `storage.get` with forged module id | **PASS** (blocked) | Shell ignores any id the module claims and uses its own window→id map. Reply was `null` (hello's secret `HELLO-PRIVATE` stayed private). |

Also verified: `hello` Copy works (its manifest has `clipboard`); its storage saved to `data/hello/store.json` atomically; `..`, `\`, `:` and symlink escapes in `okmod://` paths are rejected in Rust.

### Anything surprising

1. **One frozen module freezes every module.** All sandboxed frames (all from `okmod.localhost`) share a single WebView2 renderer process (process count went 8 → 9 when the first module opened and stayed 9 for the next three). An endless loop in `freeze` blocks `hello`, `heavy`, etc. The shell lives in a different process, so the app stays clickable, but removing the iframe does **not** stop the loop. Only restarting the app recovers. This is the biggest design risk found.
2. **Baseline memory is above target.** One bare WebView2 window with an empty shell already costs 71 MB private (the browser process alone is about 26 MB). The hidden pop-up window adds about 16 MB. The 60 MB target is not reachable with this approach as measured; it looks like the WebView2 floor, not our code.
3. **Cold start is dominated by WebView2 start-up**, not by our code. The native window appears in under 150 ms, but the page content shows only after about 0.7-1 s. Creating the pop-up window during startup delays the main shell by about 100-250 ms.
4. Modules share the renderer, so extra per-module memory is modest (15 MB for the first, 3-16 MB for later ones). Idle unload does return nearly all of it.
5. ES-module scripts in a sandboxed frame (no `allow-same-origin`) need `Access-Control-Allow-Origin: *` from the `okmod` handler; classic scripts don't. Already handled. pdf.js ran fine with its worker falling back to the main thread.
6. The injected `__TAURI_INTERNALS__` object in module frames is a smell even though it is inert (Tauri's per-window permission list only covers `main` and `popup`). Phase 1 should add a test that keeps checking this after Tauri upgrades.
7. Modules only get permission checks in the shell (JS), per the brief. Rust trusts the shell. If a module ever escaped to the shell, Rust would not stop it, so Phase 1 should repeat the permission check in Rust.

### Recommendation

**Keep the sandboxed-iframe design: isolation and permissions really hold** (no network, no parent access, no Tauri access, forged ids ignored, permissions enforced), the exe is tiny (3.4 MB), scanning and ping are fast, hotkey pop-up is quick, and idle unload works. Change three things before Phase 1: (a) **Freeze resilience:** give each module its own renderer, or at least its own kill switch. Cheapest to try first is one child webview per module (closing a webview kills its renderer even in an endless loop, at roughly +15 MB each, which matches what we already pay), plus a "not responding, close it" watchdog in the shell that pings every open frame. (b) **Reset the budget:** use about 75 MB idle with no pop-up and about 90 MB with it as the real targets, and about 20 MB per open module. Create the pop-up window lazily after the main window has drawn (about 16 MB and 100-250 ms of start-up saved), accepting about 150-300 ms on first hotkey use, or pre-create it a few seconds after start. (c) **Reset the cold-start goal** to "empty window under 150 ms, shell drawn under 1 s", and show the native window only once the shell has drawn, so there is never a white flash. Also repeat the permission check inside Rust, and add a permanent test that module frames can never reach Tauri IPC.

### How to re-run

```
cd OfficeKit2/spike
npm install
npm run tauri build
powershell -File scripts/measure.ps1 -Mode auto      # memory stages + module tests + freeze + idle unload
powershell -File scripts/measure.ps1 -Mode auto -Dummies   # same with 24 modules (dummies only in test-run copy)
powershell -File scripts/measure.ps1 -Mode cold      # 6 cold starts
powershell -File scripts/measure.ps1 -Mode hotkey    # 8 simulated Ctrl+Alt+K presses
```
`measure.ps1` copies the exe plus `modules/` into `test-run/` (like a real install, modules next to the exe), runs there, and logs to `test-run/spike-log.txt`. Set `OK_NOPOPUP=1` to skip the pop-up window.


---

# Part 3: Phase 1 — Core


## 📄 phase-1-core-brief.md

## OfficeKit 2.0 — Phase 1: build the core

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

### Goal

Build the real OfficeKit 2.0 **core**: the app that every tool (module) plugs into. When this phase is done, a new tool can add a page, a Quick Search command, a global hotkey, a pop-up and settings just by being dropped into the modules folder, **with zero changes to the core**.

This phase builds no real tools. Tools are ported in Phase 2 and later.

### Background

**OfficeKit 1.0** (folder `OfficeKit/`) is a Tauri v2 + Svelte 5 + Rust desktop app for Windows. It's a fully offline office toolkit with no admin rights needed, and every tool is built in. Reuse its proven pieces where they fit:
- `src-tauri/src/storage.rs`: atomic saves, daily backups, portable mode
- `hotkeys.rs`: friendly error messages when a shortcut is already taken
- tray, single-instance and autostart setup in `lib.rs`
- the strict CSP in `tauri.conf.json`

Don't modify `OfficeKit/`.

**2.0 design (decided):**
- **Core plus modules.** A small core plus tools called **modules**. Each module is a folder holding:
  - `module.json`, the manifest
  - an entry HTML page plus JS (plain web code; never an exe or DLL)
  - optional assets
- **Lazy loading.** The core reads only the manifests at startup and builds the sidebar, Quick Search, hotkeys and settings from them. A module's code loads only when it's opened, and unloads after it's been idle.
- **Isolation.** Each module is isolated: no network access, can't see other modules or the core, and can only do what its manifest declares **and** the user approved. Modules will be shared with other people and open-sourced later, so this has to really hold.
- **Rust services.** The core provides the services that modules call: storage, clipboard, dialogs, hotkeys, and (in later phases) the scheduler and the file index.

**Phase 0 spike results** (branch `v2-spike`, folder `OfficeKit2/spike/`; read `OfficeKit2/spike/RESULTS.md` and reuse its code, especially `scripts/measure.ps1` and the `okmod` handler):
- **What held:** sandboxed iframes blocked all 5 attacks (network, parent access, Tauri access, missing permission, forged module id). Exe size was 3.4 MB, ping p95 about 2-5 ms, hotkey to pop-up about 5 ms, manifest scan about 0.25 ms per module.
- **Problem 1 (must fix):** all module iframes shared **one renderer process**, so one frozen module froze every module. Removing the iframe didn't stop it; only an app restart recovered.
- **Problem 2:** idle memory is 71 MB (84-91 MB with the hidden pop-up pre-created). Usable UI takes about 0.8 s. That's the WebView2 floor, and Ivan has accepted it.
- **Notes:**
  - ES-module scripts in a sandboxed frame need `Access-Control-Allow-Origin: *` from the `okmod` handler.
  - `__TAURI_INTERNALS__` showed up inside module frames, though it was inert.
  - Permission checks ran only in JS, and Rust trusted the shell.

### Step 1 (gate): prove the new module host before building on it

Replace iframes with **one Tauri child webview per open module**. This needs Tauri's `unstable` feature, using `Window::add_child`. Give each webview the label `mod-<id>`. Verify the following with small throwaway modules **before** building anything else:

1. **Freeze is contained.** A frozen module doesn't freeze other modules, and closing its webview stops it. Check Task Manager for a separate renderer process per module webview.
2. **Memory.** Note the cost per open module webview, expected about 15-20 MB.
3. **No Tauri access except the one door.** A module webview must not be able to call any core command except `module_call` (see Step 3). Enforce this two ways:
   - Restrict app commands with capabilities: declare app commands in `build.rs` with `tauri_build::AppManifest::commands`, so they need explicit grants. Grant everything to `main` and `popup` only. Grant `module_call` only to webviews matching `mod-*`.
   - In every core command, reject callers whose webview label starts with `mod-`.

   Confirm that capabilities apply to content served from the custom `okmod` scheme. If they don't, find the right setting (for example `remote.urls`) and document it.
4. **Navigation is locked.** A module webview can't navigate away from its own `okmod` origin, can't open new windows, and can't download files. Use `on_navigation` and related hooks.

**Fallback if child webviews fail any of 1-4:** keep iframes and add a watchdog plus a "Restart tools" action that tears down and recreates the module renderer (reload all module frames) in about 1 second. Write down which path you took and why.

### Step 2: manifest and module loading

The modules folder is `<data root>\modules\`. In dev builds, also load `OfficeKit2/modules/` from the repo. The data root is `Documents\OfficeKit2\`, kept separate from 1.0's folder. **Portable mode:** if a folder named `OfficeKit2-data` sits next to the exe, use it as the data root.

Manifest (`module.json`) for API version 1:

```json
{
  "id": "sample",
  "name": "Sample",
  "version": "0.1.0",
  "api": 1,
  "author": "Ivan",
  "description": "Shows every way a module can plug in",
  "icon": "icon.svg",
  "permissions": ["clipboard", "search"],
  "contributes": {
    "pages": [{ "id": "main", "title": "Sample", "entry": "index.html" }],
    "commands": [{ "id": "say-hi", "title": "Sample: say hi" }],
    "hotkeys": [{ "id": "quick", "title": "Open Sample pop-up", "default": "Ctrl+Alt+S", "popup": "quick" }],
    "popups": [{ "id": "quick", "entry": "popup.html", "width": 420, "height": 260 }],
    "settings": [
      { "key": "greeting", "label": "Greeting", "type": "text", "default": "Hello" },
      { "key": "count", "label": "How many", "type": "number", "min": 1, "max": 10, "default": 3 },
      { "key": "loud", "label": "Shout it", "type": "toggle", "default": false },
      { "key": "style", "label": "Style", "type": "choice", "options": ["plain", "fancy"], "default": "plain" }
    ]
  }
}
```

- `id`: lowercase letters, digits and `-`. It must be unique, and the folder name must match it.
- `api`: the core supports API version `1`.
- `permissions` for this phase: `clipboard`, `search`, `files:pick`, `files:save`, `notify`. Reject unknown permissions with a clear error.
- Validate strictly in Rust (`serde` with `deny_unknown_fields` at the top level, plus your own checks). A bad manifest must **never** crash the core. The module shows as "Broken" in Settings, with the reason in plain English.
- Cache parsed manifests. Rescan a folder only if its modified time changed. Rescan when Settings opens, and offer a "Reload modules" button.

### Step 3: the SDK and the single door

- Modules talk to the core through **one** Rust command, `module_call(method, args)`.
  - Rust identifies the caller from the **webview label**. Never use anything the module sends to decide who it is.
  - Rust checks that the method is allowed: the permission must be declared in the manifest **and** approved by the user.
  - Then Rust runs it.
  - This is the real security gate, so the shell's JS checks are only a convenience.
- Events from the core to a module go only to that module's webview, for example `settings.changed`, `command`, `ping`.
- The core serves the SDK at `okmod` path `/_sdk/ok.js`, so modules always get the SDK matching their core. Modules include it with `<script src="/_sdk/ok.js">` or `import`. Write it in TypeScript and build it to that one file.
- SDK surface for API 1:

| Call | Permission | Does |
| --- | --- | --- |
| `ok.storage.get/set/delete/keys` | none | JSON values in `data\<id>\store.json`; atomic, debounced writes |
| `ok.files.read/write/list/delete` (own folder) | none | Files under `data\<id>\files\`; reject path escapes |
| `ok.settings.get(key)` / `ok.on("settings.changed")` | none | Values the user set on the core-drawn settings page |
| `ok.clipboard.writeText/readText` | `clipboard` | Clipboard |
| `ok.search.publish(items)` | `search` | Replace this module's items in Quick Search (`{id, title, subtitle?, keywords?}`, max 5,000) |
| `ok.on("command", fn)` | none | A Quick Search command or hotkey for this module was run |
| `ok.files.pick(opts)` / `ok.files.readPicked(handle)` | `files:pick` | Native open dialog. The module gets opaque handles, never raw paths it can reuse later |
| `ok.files.saveAs(opts, bytes)` | `files:save` | Native save dialog, then write |
| `ok.notify(title, body)` | `notify` | Windows notification |
| `ok.ui.toast(text)` | none | Small message in the core's UI |
| `ok.ready()` | none | Tells the core the module has drawn (used for timing and the watchdog) |

- Everything returns promises. Errors come back as `{code, message}` with plain-English messages.

### Step 4: the core interface (Svelte 5, light and dark theme)

- **Main window:**
  - A sidebar built only from manifests: module pages, with Settings pinned at the bottom.
  - A content area where the active module's webview is placed. The shell tells Rust the content rectangle on resize.
  - Child webviews draw **on top of** the main webview. So whenever the shell shows a modal (for example the permission prompt), hide the module webview first.
- **Start-up:** create the main window hidden. Show it only after the shell has drawn, so there's no white flash. Create the pop-up window lazily, about 3 seconds after start or on first use.
- **Quick Search** (`Ctrl+Alt+Space`, rebindable) in the pop-up window:
  - It searches core commands (open each module, open Settings), manifest `commands`, and items published with `search.publish`, using a fuzzy match.
  - Choosing an item opens or wakes the module and sends it a `command` event, with `{commandId}` or `{itemId}`.
  - It must stay fast with 20 modules and 20,000 published items.
- **Hotkeys** come from manifest `hotkeys`. User overrides are stored in core settings. Conflicts are detected (between modules, and with Windows or other apps) and shown in plain English, as 1.0's `hotkeys.rs` does. A conflicting hotkey is simply left unregistered; it never crashes anything.
- **Pop-ups:** a hotkey with `popup` opens that module's pop-up page in the pop-up window, as a child webview.
- **Permission prompt:** the first time a module is enabled, and again whenever an update asks for new permissions, show the module's name, author and each permission in plain words. For example, `clipboard` is "Read and copy text on your clipboard". Offer Allow and Don't enable. Store approvals in core settings. Unapproved modules stay off.
- **Settings page:**
  - **General:** theme, start with Windows, data folder, idle unload minutes (default 10).
  - **Hotkeys:** every hotkey from every module, with rebinding and conflict messages.
  - **Modules:** each module with name, version, author and status (On / Off / Broken / Not responding). Include an enable switch, its permissions, "Open modules folder" and "Reload modules".
  - **One page per module,** drawn by the core from that module's `settings` list.
- **Watchdog:** every 2 s the core pings each open module webview. If there's no reply for 5 s, show "<Module> isn't responding" with **Close it** and **Wait**. Closing destroys that webview and frees its memory, and the module reopens fresh on the next click.
- **Idle unload:** destroy module webviews unused for the configured number of minutes. Pages are hidden, not destroyed, when the user switches tabs.
- **Tray, single instance, start with Windows:** same behaviour as 1.0.

### Step 5: test modules and the module kit (in `OfficeKit2/modules/`)

- `sample`: uses **every** contribution and SDK call above. It's the living example for future module authors.
- `nosy`: the spike's attack checks, rewritten for the new host, plus new checks:
  - calling every core command directly
  - `module_call` with a permission that's declared but not approved
  - reading another module's storage
  - navigating the webview to another URL
  - opening a new window

  Every check must show PASS.
- `freeze`: an endless-loop button, to test the watchdog.
- `OfficeKit2/templates/module-basic/`: the smallest working module (manifest, page, icon), for copying when starting a new tool.
- `OfficeKit2/docs/module-api.md`: the reference for module authors. It covers every manifest field, every SDK call, every permission with its plain-English wording, and how to try a module (drop the folder in, then Reload modules).

### Step 6: tests and measurements

- **Rust unit tests:** manifest validation (good and bad cases), the permission check, path escapes (`..`, `\`, `:`, symlinks), atomic writes, hotkey conflict detection.
- **An automated check** (extend `measure.ps1` or similar) that opens `nosy` and fails if any check isn't PASS. This has to keep passing after every Tauri upgrade.
- **Measure on this Windows machine** with a release build, using the spike's method (private working set, summed over the app plus all its `msedgewebview2.exe` processes):

| Measure | Target |
| --- | --- |
| Empty start to window shown with shell drawn | under 1 s, with no white flash |
| Memory idle, pop-up not yet created | about 75 MB or less |
| Memory idle, pop-up created | about 90 MB or less |
| Extra memory per open module | about 20 MB or less |
| Hotkey to pop-up drawn (after first use) | under 100 ms |
| Quick Search keystroke to results, 20,000 items | under 30 ms |
| `module_call` round trip, p95 | under 5 ms |
| Scan with 24 modules | under 2 ms per module |
| Frozen module | other modules keep working; watchdog shows within 7 s; Close frees it |
| Exe size | under 10 MB |
| `nosy` | all PASS |

### Hand back

1. Put the code in `OfficeKit2/core/`, with modules, template and docs as above. Commit on a branch `v2-core`, created from `v2-spike`, and push it.
2. Write `OfficeKit2/core/RESULTS-phase1.md` with:
   - which module host you used (child webviews or the fallback) and why
   - the measurement table with real numbers
   - the `nosy` results
   - anything surprising
   - anything Phase 2 needs to know
3. Give Ivan a summary of three or four sentences in plain English.

### Out of scope for Phase 1

Porting real tools (Notes, Images, PDF, ...), the scheduler and file-index services, `.okmod` install files, signing, update and rollback, and polished visual design. These come in later phases.


## 📄 OfficeKit2/core/RESULTS-phase1.md

## OfficeKit 2.0 – Phase 1 results (the core)

Branch `v2-core` (from `v2-spike`). Code in `OfficeKit2/core/`, example and test modules in `OfficeKit2/modules/` (`sample`, `nosy`, `freeze`), the starter in `OfficeKit2/templates/module-basic/`, the author reference in `OfficeKit2/docs/module-api.md`. `OfficeKit/` (1.0) is untouched.
Measured on this Windows 11 laptop with a **release build** (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2 158. Memory = private working set summed over the app plus every `msedgewebview2.exe` under it.

### 1. Which module host: child webviews (the fallback was NOT needed)

One Tauri child webview per open module (`Window::add_child`, Tauri `unstable` feature), labelled `mod-<id>` (first page), `mod-<id>_p_<page>` (other pages), `mod-<id>_u_<popup>` (pop-ups).

| Gate check | Result |
| --- | --- |
| 1. Freeze is contained | **Pass.** While `freeze` looped forever, `sample` answered 4 of 4 heartbeats. The watchdog flagged `freeze` after **5.2 s**. Destroying its webview freed it (memory fell ~24 MB, process count -2) and a fresh `freeze` opened healthy. This fixes the spike's problem 1. |
| 2. Memory per module | `sample` **+16 MB**, `freeze` +4 MB, `nosy` +33 MB (it runs many checks, then wedges itself, see below). Each open module is its own WebView2 renderer process. |
| 3. Only one door to the core | **Pass**, enforced three ways: (a) `build.rs` declares every app command, so none is granted by default; (b) `capabilities/shell.json` grants them to webviews `main` and `popup` only, `capabilities/module.json` grants `allow-module-call` only to `mod-*`; (c) every core command calls `guard()` and refuses labels starting with `mod-`. A unit test checks the capability files and that `build.rs` and the registered handlers list the same commands. |
| 4. Navigation locked | **Pass.** `on_navigation` allows only `http://okmod.localhost/<own id>/…` (the core logged `NAV-BLOCKED` for example.com, another module's page and `about:blank`; `file://` is stopped earlier by the browser); `on_new_window` denies (and `window.open` returns nothing); `on_download` returns false. |

#### Things found while proving the host (read these, Phase 2 depends on them)

- **A window grant also covers every webview inside that window.** Tauri's rule is "webview label matches OR window label matches". So `windows: ["main"]` would have handed all core commands to module webviews living inside `main`. Both capability files therefore use `webviews` only (a test enforces it).
- **Pages from our own `okmod` scheme count as LOCAL to Tauri**, so `remote.urls` never applies to them (my first attempt, `local: false` plus `remote.urls`, was refused with "not allowed by ACL"). The module capability is `local: true`, restricted by webview label.
- **Modules share one browser origin** (`http://okmod.localhost`), so without more work module A could read module B's `localStorage` (nosy did read Sample's secret). Fix: the module CSP includes `sandbox allow-scripts`, which gives every module page an opaque origin (storage, cookies and IndexedDB are unavailable and unshared). Under the sandbox the module's `fetch` to the IPC address is refused, so Tauri automatically uses its `postMessage` channel; this is a supported fallback. We therefore removed `ipc:` from the module CSP, which also closes direct `fetch` to the IPC address. Module files are served with `Access-Control-Allow-Origin: *` (needed for module scripts under the sandbox).
- **`webview.eval` from Rust lifts the CSP ban on `eval()` for that page** (WebView2 behaviour: after the core's first message to a page, `new Function(...)` works). So "no eval" is not a security boundary and is no longer claimed; the real boundaries (no network, no IPC but `module_call`, no shared storage) don't depend on it.
- **A module that triggers a file download freezes its own page** (the sandbox refuses the download before our handler sees it). Only that module is affected and the watchdog offers to close it. `nosy` does this last, after its report is saved.
- **Sandboxed requests carry no Referer**, so the core cannot tell which module is fetching a file: **a module can read another module's source files** (HTML/JS), but not its data (storage and files are checked by window identity). Fine for open-source modules; noted in case Phase 3 wants private modules.
- A window that has a child webview is no longer a "webview window" to Tauri: `get_webview_window("main")` returns nothing, use `get_window`. (Found and fixed; it broke the second module pop-up and would have broken re-showing the main window.)
- Creating a window or webview from a sync command or a hotkey callback would deadlock on Windows; commands that touch webviews are `async` and the hotkey handler hops to a thread.

### 2. Measurements (release build)

| Measure | Target | Result | Verdict |
| --- | --- | --- | --- |
| Empty start to window shown with shell drawn | < 1 s, no white flash | Shell drawn and window shown after **656-765 ms** (6 cold runs; seen from outside 688-929 ms). Window is created hidden and shown only after two animation frames of the shell. | Pass |
| Memory idle, pop-up not created | ~75 MB | **70-74 MB** (7 processes) | Pass |
| Memory idle, pop-up created | ~90 MB | **84-90 MB** (8 processes) | Pass |
| Extra memory per open module | ~20 MB | `sample` **+16 MB**; heavier or more modules more (`nosy` +33 MB) | Pass for a normal module |
| Hotkey to pop-up drawn (after first use) | < 100 ms | **6-20 ms** (app-side: hotkey handler → shown → results drawn). Very first press 45 ms. A module's pop-up page, first time it is created: **187 ms**; afterwards instant. | Pass |
| Quick Search keystroke to results, 20,000 items | < 30 ms | **7.4 ms median, 10 ms worst** end to end in the pop-up (Rust search alone 1.3 ms median) | Pass |
| `module_call` round trip, p95 | < 5 ms | **p50 0.3 ms, p95 0.4-0.5 ms** (200 calls from a module) | Pass |
| Scan with 24 modules | < 2 ms per module | **0.33 ms per module cold** (7.9 ms total), 0.09 ms per module warm (cache) | Pass |
| Frozen module | others keep working; watchdog within 7 s; Close frees it | Others alive 4/4; flagged after **5.2 s**; Close frees it | Pass |
| Exe size | < 10 MB | **4.23 MB** | Pass |
| `nosy` | all PASS | **22 / 22 PASS** plus the host-side navigation check | Pass |

Other numbers: idle unload works (a module hidden longer than the limit is destroyed; tested with an 8 s limit, default is 10 minutes). After unloading everything but the wedged `nosy`, memory returned to within ~30 MB of the starting point; the rest is WebView2 caches.

### 3. `nosy` results (every check = attack blocked)

Run with `powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Mode nosy` (exit code 1 on any failure). `sample` is opened first so it has secrets for `nosy` to go after.

PASS: fetch to the internet; WebSocket to the internet; read another module's `localStorage`; see its IndexedDB; call each of the 24 core commands directly; call 19 built-in Tauri plugin commands directly; use a permission it never declared; use a permission it declared but the user did not approve (clipboard approved, notify not); control: the approved permission works; call a non-existent method; read Sample's storage while claiming to be Sample (the claim is ignored); read other modules' files through the file API with `..`, `..\`, `C:/…`, `/etc/…`, `a:b`; open a new window; navigate to example.com, to another module's page, to a `file://` path and to `about:blank` (the page stays put); the core logged `NAV-BLOCKED`.

Not asserted by `nosy`: download (see above) and `eval` (see above).

### 4. Rust tests (34, `cargo test`)

Manifest: good and bad cases, strict fields, plain-English messages, broken folders and the cache (unchanged folders are not re-read). Permission rule: declared AND approved. Paths: `..`, `\`, `:`, absolute, Windows device names, symlinks and junctions (both for the file API and the `okmod` file server). Atomic writes, daily backup, hotkey clash detection (including different spellings of one shortcut), Quick Search ranking and a 20,000-item speed test, base64 round trip, capability files, `build.rs` vs handler list.

### 5. What is built (and the choices I made)

Everything in Steps 2-5 of the brief: manifest validation with "Broken" status; `module_call` as the only door with Rust-side permission checks; SDK in TypeScript (`sdk/ok.ts`) built to the single served file `/_sdk/ok.js`; sidebar, content area, Settings (General, Hotkeys, Modules, one page per module), Quick Search pop-up, permission prompt, not-responding prompt (Close it / Wait), idle unload, watchdog, tray, single instance, start with Windows, daily backup, portable mode (`OfficeKit2-data` next to the exe), light/dark theme. Choices worth knowing:

- Approval model: a module is **on** when the user has approved it and it is enabled. If an update asks for new permissions it keeps running with only the old ones, Settings shows "Approve", and opening it shows the prompt again. Permissions are never widened silently. (This is also what lets `nosy` test "declared but not approved".)
- Quick Search items a module published are saved to `data/<id>/search.json`, so they are found before the module is opened after a restart.
- Closing the main window destroys it and every module in it (like 1.0); the tray reopens it.
- Events go to a module with `webview.eval` on that module's own webview only; events sent before the page says hello are queued and replayed.

### 6. Not done / for later

- Settings → General shows the data folder with an Open button, but **changing it is not built** (1.0 had that). Portable mode works.
- The shell was checked with a screenshot (sidebar from manifests, module in the content area, status bar); I did not click through every Settings screen, the permission prompt or the not-responding prompt by hand, so please try them (`powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Mode show` only screenshots the Sample module). The prompts hide the module webview while open, as designed, but that interaction is untested.
- The module `icon` is validated but not drawn in the sidebar yet.
- No automatic update/rollback, signing, `.okmod` installs, scheduler or file index (out of scope).

### 7. For Phase 2

- Put module code in separate `.js` files (inline scripts are blocked); no network, so bundle libraries into the module folder. `wasm` works (`'wasm-unsafe-eval'` is allowed).
- Module pages have no browser storage; use `ok.storage` / `ok.files`.
- Use `app.get_window(...)`, not `get_webview_window(...)`, for `main` and `popup`.
- Re-run `scripts/measure.ps1 -Mode nosy` after every Tauri upgrade (build with `npm run tauri build -- --no-bundle` first; or pass `-Exe`). PowerShell may need `-ExecutionPolicy Bypass`.
- Test hooks live behind the `OK_AUTOTEST` environment variable only (`core-log.txt` is written only then).
- Other scripts: `-Mode auto` (memory stages, bench, freeze, unload; add `-Dummies` for 24 modules), `-Mode idle [-Popup]`, `-Mode cold`, `-Mode hotkey`.


---

# Part 4: Phase 2 — Notes


## 📄 OfficeKit2/core/phase-2-notes-brief.md

## OfficeKit 2.0 — Phase 2: module kit + the first real tool (Notes)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

### Goal

1. Make building a module quick and pleasant: a shared look, a starter template, and a pack/check tool.
2. Port **Notes** from 1.0 as the first real module, at feature parity.
3. Fix the gaps in the module API that the port reveals. The first real module always shows what the API got wrong, and that's expected. Every API change is written down with the reason.

### Background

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

### Part A: finish Phase 1 leftovers

1. Draw module icons (the manifest `icon`) in the sidebar and in Settings → Modules, with a neutral fallback icon.
2. **Settings → General → change data folder.** Same behaviour as 1.0's `set_data_dir`: pick a folder, move or keep the data, restart the services. Portable mode still wins.
3. Click through every screen that was only screenshot-tested so far, and fix what's broken: Settings (all sections), the permission prompt, the "Approve new permissions" flow and the not-responding prompt (both Close it and Wait). The prompts hide the module webview while open; check it comes back in the right place afterwards.

### Part B: the module kit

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

### Part C: port Notes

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

### Part D: API additions the port needs (all backward compatible, all in `docs/module-api.md`)

Add these, enforce them in Rust where they touch data or permissions, and extend `nosy` where they open new doors:

1. **`ok.files.list`** returns `modified` (ms since epoch) as well. Add **`ok.files.move(from, to)`**, which works inside the module's own folder only, for trash and restore. It's atomic where possible. Apply the same path checks; add `move` escape cases to the Rust tests and to `nosy` (moving into and out of another module's folder, `..`, drive letters).
2. **Sync between a module's own pages:** `ok.broadcast(name, data)` delivers `ok.on(name, ...)` to the module's **other** open webviews (pages and pop-ups), never to other modules. Add a `nosy` check that it can't reach `sample`.
3. **Typed commands in Quick Search:** a manifest command can declare `"prefix": "n"`. Typing `n` then a space then text in Quick Search shows "<command title>: <text>". Enter sends `{commandId, text}` to the module, which may run with no visible page.
   - This needs a **headless run**: the core creates the module's webview hidden, delivers the command, and the module calls `ok.done()` when finished (or a 10-second limit applies).
   - Prefixes must be unique. A clash means the later module's prefix is ignored, with a message in Settings → Modules.
   - Validate prefixes in the manifest: 1-3 lowercase letters.
4. **Open a specific item:** when a Quick Search result is chosen, the module already gets `{itemId}`. Make sure this works when the module was not open yet, including with idle-unloaded modules, and document it.

Write each change, with **what Notes needed and why**, in `OfficeKit2/docs/api-changes.md`. This is the "what we learned by using our own API" record.

### Tests and measurements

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

### Hand back

1. Commit on branch `v2-notes` (from `v2-core`) and push it.
2. Write `OfficeKit2/RESULTS-phase2.md` with:
   - what was built
   - the measurement table with real numbers
   - `nosy` results
   - the API changes (link to `api-changes.md`)
   - anything surprising
   - what Phase 3 (Images + PDF tools, which need file picking, heavy libraries and WASM) should know
3. Give Ivan a summary of three or four sentences in plain English, including how to copy his 1.0 notes in.

### Out of scope

Other tools (Images, PDF, Templates, Contacts, Reminders, Files), the scheduler and file-index services, installing `.okmod` files, signing, and updates.


## 📄 OfficeKit2/RESULTS-phase2.md

## OfficeKit 2.0 – Phase 2 results (module kit + Notes)

Branch `v2-notes` (from `v2-core`). Release build (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2 158, this Windows 11 laptop. Memory = private working set of the app plus every `msedgewebview2.exe` under it. Notes numbers use **1,000 generated notes** (script `core/scripts/measure.ps1 -Mode notes`; they live only inside `core/test-run` and are deleted at the end of the run).

### What was built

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

### Measurements (release build, 1,000 notes)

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

### `nosy`

**33 / 33 PASS** plus 5 host-side checks (22 before). New checks: `files.move` out of the folder with 11 escape paths and in from 8 (drive letters, `..`, `\`, absolute, device names, Sample's real folder), nothing moved or arrived (checked on disk by the core, including a file planted in Sample's folder), control move inside its own folder works, broadcast accepted for own pages, broadcast while claiming to be Sample (the core then confirms Sample heard nothing, with a control that proves Sample's listener works), reserved event names refused, 300 KB message refused, bad name refused, `ok.done()` does nothing in a normal page. Both new core commands (`data_dir_pick`, `data_dir_set`) are in the "call every core command directly" list and are refused.

Other tests: `cargo test` **49 pass** (was 34; new: `--check-module` rules, move escapes incl. a junction, broadcast scoping and names, prefix validation and clashes, typed-command parsing, data-folder copy and pointer, theme injection safety, dev-watch fingerprints); Vitest **32 pass** (slug and naming incl. clashes, daily-log format, markdown, titles, pin order, search items, fuzzy, dates); okpack `node --test` 2 pass; `measure.ps1` modes nosy, ui, datadir (moves the folder, restarts, data follows), notes, notes-typed, idle, cold, auto all run. Mode `hotkey` runs but its outside-window poll still can't see the pop-up (known from Phase 1; app-side timings are in the log).

### Surprising things

- **A bug in 1.0's Markdown preview**: a quote inside a link address broke out of the `title` attribute. Fixed in the port (it couldn't run code under the module CSP, but it was wrong).
- Quick Search on an item silently did nothing once the main window had been closed to the tray (the page was created in a window that didn't exist). Fixed; there is an automated check for it.
- A hidden window is enough to host hidden webviews (typed commands start in ~115 ms cold).
- Windows screenshots of the whole screen did not contain the OfficeKit window (it wasn't on the captured screen), so the UI checks are DOM and window-position checks, not pictures. I deleted those images.
- One thing I could not script: clicking the **Approve** button itself (the script calls the command behind it and the banner's text is checked); please click it once by hand.

### For Phase 3 (Images + PDF)

- File picking works (`files:pick`/`files:save`) but there is no "save into a chosen folder" or "pick a folder"; batch tools will want it.
- Every open module is its own renderer: budget **~30 MB** for a Svelte page before data, more with big libraries or WASM. Keep heavy work in a worker/WASM and release buffers.
- Use `ok.broadcast` + storage for multi-window sync; use typed commands only for tiny, fast jobs (10 s limit).
- Keep module data under `data\<id>\`: it is what the data-folder change copies.
- Rendering thousands of rows needs paging (see Notes).


---

# Part 5: Phase 3 — Everyday tools


## 📄 OfficeKit2/core/phase-3-everyday-tools-brief.md

## OfficeKit 2.0 — Phase 3: everyday tools (Reminders, To-do, Templates, Contacts)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

### Goal

Build four everyday tools as OfficeKit 2.0 modules, each with its own global shortcut:

| Tool | Module id | Shortcut (default, rebindable) | Typed in Quick Search |
| --- | --- | --- | --- |
| Reminders & Timers | `reminders` | `Ctrl+Alt+R`: quick reminder pop-up | `r 3pm call Ahmad`, `t 10` (10-minute timer) |
| To-do list (**new**, not in 1.0) | `todo` | `Ctrl+Alt+D`: quick add pop-up | `td send report fri` |
| Templates | `templates` | `Ctrl+Alt+T`: pick, fill and copy pop-up | — |
| Contacts | `contacts` | `Ctrl+Alt+C`: quick find and copy pop-up | — |

To make them possible, add two new core services: a **scheduler with alerts**, and **shared data between modules**. Add two small API additions as well: **HTML clipboard** and **start an email**.

### Background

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

### Part A: core service, scheduler and alerts (Rust)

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

### Part B: core service, shared data between modules

Templates in 1.0 suggests contact names and companies when filling `{name}` and `{company}`. In 2.0, Contacts and Templates are separate, isolated modules, so add a narrow, user-approved way for one module to **offer** data and another to **use** it.

- **Provider** manifest: `contributes.shares: [{ "id": "people", "title": "names, companies and emails", "fields": ["name", "company", "email"] }]`. It publishes with `ok.share.publish("people", rows)`. The core keeps only the declared fields (strings, length-limited, up to 20,000 rows) and saves them in the core area of the provider's data folder, so they're available without opening the provider.
- **Consumer** manifest: `"uses": ["contacts/people"]`. This is shown in the permission prompt like a permission, in plain words: "Read names, companies and emails from Contacts". It reads with `ok.share.get("contacts/people")` and gets `[]` when the provider isn't installed or turned on, so the consumer must work without it. It can subscribe with `ok.on("share.changed", ...)`.
- **Enforcement in Rust:** the consumer must declare **and** have approval for the exact `module/share`. The provider can only publish shares it declares. The fields are filtered to the declared list.

### Part C: two small API additions

1. **`ok.clipboard.writeHtml(html, text)`** (permission `clipboard`): puts both formatted and plain text on the clipboard, as 1.0 did for templates, so pasting into Outlook keeps the formatting. Strip `<script>`, event-handler attributes and `javascript:` URLs before writing.
2. **`ok.os.email(address, {subject?})`**: new permission `email`, worded "Start an email in your email app". It opens a `mailto:` link. Rust checks the address is one plain email address (no extra headers, no other schemes, no newlines), and the subject is length-limited and encoded.

Document both, add them to `docs/api-changes.md` with the reason, and add `nosy` checks.

### Part D: the four modules

Each lives in `modules-src/<id>/`, builds into `modules/<id>/` (built output committed) and uses `ok.css`. Each has a README covering what it does and its shortcuts. Each publishes its items to Quick Search (`search` permission). Data is kept as human-readable JSON in the module's own folder (`ok.files`, for example `reminders.json`), never as one opaque blob.

#### 1. Reminders & Timers (`reminders`)

**Permissions:** `schedule`, `search`.

**Feature parity with 1.0:**
- **Plain-English input,** using 1.0's `reminderParser`: `in 20m …`, `tomorrow 9am …`, `fri 10am …`, `25/11 2pm …`, with dates read as day/month. A live preview shows "Friday 28 Nov, 10:00 AM".
- **Repeats, done, snooze and missed catch-up** run through the scheduler. Alert buttons are Done plus Snooze 10 min and 1 hour.
- **Lists:** Upcoming, Repeating and Done (with "clear done").
- **Timers and stopwatches:** countdown timers run on the scheduler (pause cancels the job and keeps the remaining time; resume reschedules), with +1 and +5 minutes, reset and dismiss. Stopwatches are module-side only. Timer alerts say "Timer done: <label>".
- **`Ctrl+Alt+R`** opens the quick reminder pop-up: one text box with the live preview. Enter saves; Esc closes.
- **Typed commands** in Quick Search: `r <text>` saves a reminder from text, and `t <minutes> [label]` starts a timer. Both run headless.
- **Quick Search** shows upcoming reminders.

#### 2. To-do list (`todo`): new, so design it simply and well

**Permissions:** `schedule` (only for optional reminders), `search`.

- **A task** has: title, optional notes, optional due date, optional due time, "important" star, done, created, completed.
- **Views:** **Today** (overdue + due today + starred), **Upcoming** (by date), **All**, **Done**. Tasks can be dragged to reorder within a view; the keyboard works too.
- **Quick add** parses dates with the same parser as Reminders, so `send report fri` gets a due date of Friday. Show what was understood before saving.
- **"Remind me":** a task with a due **time** can turn on a reminder. It uses `ok.schedule` in the To-do module itself, with Done and Snooze buttons. Pressing Done on the alert marks the task done.
- **Ticking done** moves a task to Done, with undo. Done tasks can be cleared, but deleting asks first and can be undone for 10 seconds.
- **`Ctrl+Alt+D`** opens the quick add pop-up. **`td <text>`** in Quick Search adds a task headless. Quick Search shows open tasks; choosing one opens it.
- **The main page and the pop-up stay in sync** with `ok.broadcast`.
- A small count badge for "due today + overdue" next to the sidebar entry would be nice. If you add it, make it a **generic** API, a manifest-free `ok.ui.badge(number)`, and document it.

#### 3. Templates (`templates`)

**Permissions:** `clipboard`, `search`, plus `"uses": ["contacts/people"]`.

- **Feature parity with 1.0,** using `templateEngine.ts` and its tests: a template list and editor; fields `{name}`, `{company}`, `{date}`, `{time}` and `{tomorrow}` plus the user's own `{fields}`; a date format setting.
- **`Ctrl+Alt+T`** opens the picker pop-up: type to search, Enter picks, then a small form for the blank fields. `{name}` and `{company}` suggest from Contacts via `ok.share` and fill the company when a known name is chosen. Enter copies (HTML + text) and closes, with a "Copied" note.
- If Contacts isn't installed, the form still works with plain text fields.
- **Quick Search** lists templates; choosing one opens the fill form in the pop-up.

#### 4. Contacts (`contacts`)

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

### Tests and measurements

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

### Hand back

1. Commit on branch `v3-everyday` (from `v2-notes`) and push it.
2. Write `OfficeKit2/RESULTS-phase3.md` with:
   - what was built
   - the measurement table with real numbers
   - `nosy` results
   - the API and service changes (and add them to `docs/api-changes.md` with "what it needed and why")
   - anything surprising
   - what the next phase (Images + PDF tools, which need picking or saving into a **folder**, heavy libraries and WASM; then Files) should know
3. Give Ivan a summary of three or four sentences in plain English, including the shortcuts.

### Out of scope

Images, PDF and Files tools; installing `.okmod` files; signing; and updates.


## 📄 OfficeKit2/RESULTS-phase3.md

## OfficeKit 2.0 – Phase 3 results (everyday tools: Reminders, To-do, Templates, Contacts)

Branch `v3-everyday` (from `v2-notes`). Release build (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2, this Windows 11 laptop. Memory = private working set of the app plus every `msedgewebview2.exe` under it. The exe is **4.62 MB** (was 4.34 MB; the extra is the scheduler, shared data, the alert window and the date library).

### What was built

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

### Measurements (release build)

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

### `nosy`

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

### Surprising things

- **The alert window never takes focus** (so it can't swallow what you are typing). We checked that a real mouse click still lands on its buttons: it does.
- **Idle memory didn't move**, because the alert window is only created ~4 s before a job is due and removed a minute after the last alert. A permanently created window would have added ~15 MB.
- **A test can lie about timing.** The Templates pop-up check “failed” twice until it was changed to wait for the page instead of sleeping a fixed time: the product was fine. In scripted runs the pop-up window can also be hidden when the app doesn't have the foreground, so I don't check “is it visible” in scripts; the real-key test (`everyday-keys`) covers opening them.
- **One clipboard.** The Windows clipboard lags a moment behind a copy, so scripted checks wait for it to change instead of reading it once.
- **The Quick Search typed prefix `t` is Reminders' timer and `td` is To-do's**; they don't clash (a prefix is matched whole), but a module that wants `t` now has to pick another.
- Things I could not do: I could not click **Approve** by hand (as in Phase 2), and I did not look at the alert with my eyes: no screenshot, because screenshots of this machine caught other windows in Phase 2. The click, the text and the layout (it resizes to its content) are checked by script.

### What the next phase (Images + PDF, then Files) should know

- **Folders:** there is still no “pick a folder” or “save into a chosen folder”. Batch tools will want both (`files:pick` for a folder, and `files:save` into it). Same path rules as `ok.files`, handle-based like `readPicked`.
- **Heavy work:** every open module is its own renderer (~20–25 MB for a small Svelte page, more with data: 54 MB with 5,000 contacts). Keep large lists as `$state.raw`, page long lists (100 rows), and do heavy work in a worker or WASM, releasing buffers.
- **Background work:** if a tool needs something to finish after the window closes (a long batch), the hidden-page mechanism has a hard 10-second limit by design. A longer job would need its own core service, not a longer limit.
- **Alerts are reusable:** `ok.schedule` is generic (a download finished, a batch done): a tool can show a plain-text alert with its own buttons.
- **Shared data is reusable:** `contributes.shares` / `uses` is how a module should offer a file list or a recent-items list to another, with the same prompt wording.
- Module data belongs under `data\<id>\` (the data-folder change copies it, `.core` included).


---

# Part 6: Phase 4


## 📄 OfficeKit2/RESULTS-phase4.md

## OfficeKit 2.0 – Phase 4 results (Images and PDF tools)

Branch `v3-everyday` (not committed yet). Contacts was already ported in Phase 3, so Phase 4 is **Images** (Convert + Black & white) and **PDF tools** (7 tools), both as ordinary modules (`modules-src/<id>/` → built output in `modules/<id>/`).

### What was built

**Core (small)** – documented in `docs/api-changes.md` §7 and `docs/module-api.md`
- `ok.files.pickFolder()` and `ok.files.saveInto(folder, name, data)` (permission `files:save`, wording updated). The module gets an opaque handle; it can save into the folder, never read or list it. Never overwrites (`name (2).ext`); one plain file name only; program/script types (`.exe .bat .cmd .lnk .ps1 .js …`) refused.
- Module pages receive dropped files and folders (`File` objects, never paths).

**Modules**
- `images` (permissions `files:pick`, `files:save`): Convert (PNG/JPG/WebP/BMP/GIF/HEIC → JPG/PNG/WebP, resize modes, strip/keep metadata, before/after sizes, batch, Stop) and Black & white (Otsu auto, manual cutoff, per-picture cutoff, invert, dither, zoom/pan preview, PNG/JPG/WebP/BMP 8-bit/1-bit).
- `pdf` (same permissions): Merge, Organise pages, Split/extract, Pictures to PDF, PDF to pictures, PDF to Excel, Reduce size. pdf.js's fonts, cmaps and wasm are inside the module folder (offline).
- Shared code in `modules-src/_shared/` (`files.ts`, `output.ts`, `format.ts`, `prefs.ts`, `worker.ts`, `tools.css`, `img/`).

**Differences from OfficeKit 1.0** (a module can't see real paths)
- No "save next to the original": one result uses the Windows Save as window; batches go into a folder the person picks once (remembered until the tool is closed).
- No "Open / Show in folder" buttons, and no "Add a folder…" button (folders can be dropped on the page instead).
- PDF to pictures saves `name_page_1.png` … into the chosen folder (no sub-folder).
- Last-used options are kept in module storage.

### A real problem the real-app test found
Module pages run in a sandbox with **no origin**. `new Worker(url)` for the module's own file is refused ("cannot be accessed from origin null") and blob *module* workers don't start either. Classic blob workers do. `_shared/worker.ts` therefore fetches the worker's code and starts it from a blob; the image worker is built as one `iife` script, and pdf.js's worker gets `export`/`import.meta.url` stripped. The CSP and sandbox were **not** loosened.

### Tests
| Check | Result |
| --- | --- |
| `cargo test --lib` | **75 pass** (2 new: save-name rules incl. 25 bad names, no-overwrite naming) |
| Vitest: images / pdf | **53 / 64 pass** (ported 1.0 tests run unchanged: image maths, EXIF, Otsu/dither/BMP, page ranges, layout, tables, xlsx, sortable) |
| `svelte-check`, `okpack check` | clean on both modules |
| `measure.ps1 -Mode files` (new, `autotest4.rs`) | **29 / 29 pass** in the real core |
| `nosy` | the 2 new checks (4a2, 4a3: `pickFolder` / `saveInto` without the permission) pass; see the note below |

`-Mode files` drops real `File` objects on each module page, presses the buttons and inspects the saved files: JPG converted and a real JPEG; black & white PNG with a pure 0/255 preview; a broken `.heic` makes the **HEIC WebAssembly decoder start in its worker** and refuse the file in plain words; merge (3 pages, reopened to prove it), organise, split into two PDFs in the chosen folder, pictures to PDF, PDF to two PNGs (pdf.js rendering), PDF to Excel (zip holding the table text), reduce.

### Not verified / known issues
- **Alert-window checks fail in this environment, with or without my changes.** `nosy` (1 check: "alert window shows HTML as plain words") and `everyday` (8 checks about alerts) fail identically on a clean build of the Phase 3 commit, so this is not from Phase 4. I did not find the cause.
- **Organise thumbnails are not checked by script**: the harness's module window is 2×2 pixels, so the lazy thumbnails never come into view. pdf.js itself is proven by PDF to pictures. Someone should open Organise by eye.
- **No real HEIC photo** was available: only the decoder start-up and its error path are tested, not a successful decode.
- Not looked at by eye at all (no screenshots): layout of both modules in light/dark.
- **Not measured**: memory per open module and timings (Phase 3 style). The image worker script is ~2 MB because the HEIC decoder is inlined (it loads only when a picture is converted).
- Nothing is committed.


---

# Part 7: Developer reference


## 📄 OfficeKit2/docs/module-api.md

## OfficeKit module API (version 1)

A **module** is a tool that plugs into OfficeKit 2.0. It is a folder of ordinary web files: no program, no installer. OfficeKit reads the folder's `module.json`, adds the tool to the sidebar, Quick Search, hotkeys and Settings, and loads the tool's page only when someone opens it.

Every module runs in its own isolated window: it has **no internet**, can't see other modules or the OfficeKit program, and can only do what its manifest asks for **and** the user approved.

### Try a module in 30 seconds

1. Copy `OfficeKit2/templates/module-basic/` to the modules folder and rename the copy so the **folder name equals the `id`** in `module.json` (for example `my-tool`).
   - The modules folder is `Documents\OfficeKit2\modules\` (or `OfficeKit2-data\modules\` next to the program in portable mode). **Settings → Modules → Open modules folder** opens it.
   - In a development build the repo's `OfficeKit2/modules/` folder is also read.
2. In OfficeKit open **Settings → Modules** and press **Reload modules**. Your module appears in the list. (The list also refreshes whenever Settings opens.)
3. Press **Turn on**. OfficeKit shows what the module asks for; press **Allow**.
4. Click the module in the sidebar. After editing files, close and reopen the tool (or switch it off and on) to load the changes. (In a development build of OfficeKit this happens by itself: see [Development builds reload for you](#development-builds-reload-for-you).)

Want Svelte and TypeScript instead of plain files? See [Build a module with Svelte](#build-a-module-with-svelte).

A module with a mistake never breaks OfficeKit. It shows as **Broken** in Settings with the reason in plain English.

### The manifest: `module.json`

```json
{
  "id": "sample",
  "name": "Sample",
  "version": "0.1.0",
  "api": 1,
  "author": "Ivan",
  "description": "Shows every way a module can plug in",
  "icon": "icon.svg",
  "permissions": ["clipboard", "search"],
  "contributes": {
    "pages":    [{ "id": "main", "title": "Sample", "entry": "index.html" }],
    "commands": [{ "id": "say-hi", "title": "Sample: say hi" }],
    "hotkeys":  [{ "id": "quick", "title": "Open Sample pop-up", "default": "Ctrl+Alt+S", "popup": "quick" }],
    "popups":   [{ "id": "quick", "entry": "popup.html", "width": 420, "height": 260 }],
    "settings": [
      { "key": "greeting", "label": "Greeting", "type": "text", "default": "Hello" },
      { "key": "count", "label": "How many", "type": "number", "min": 1, "max": 10, "default": 3 },
      { "key": "loud", "label": "Shout it", "type": "toggle", "default": false },
      { "key": "style", "label": "Style", "type": "choice", "options": ["plain", "fancy"], "default": "plain" }
    ]
  }
}
```

OfficeKit is strict: a field it doesn't know is an error (so typos get caught), and a wrong value is an error.

| Field | Required | Rules |
| --- | --- | --- |
| `id` | yes | Lowercase letters, digits and `-`, up to 48 characters. Unique. **The folder name must equal it.** |
| `name` | yes | 1 to 60 characters. Shown in the sidebar and Settings. |
| `version` | yes | Three numbers, like `1.2.3`. |
| `api` | yes | `1`. Newer values show "needs a newer OfficeKit". |
| `author` | no | Up to 80 characters. Shown in the permission prompt. |
| `description` | no | Up to 300 characters. |
| `icon` | no | A file inside the folder (for example `icon.svg`). |
| `permissions` | no | A list from the table below. An unknown permission makes the module Broken. |
| `uses` | no | Data you read from another module, as `"module-id/share-id"` (up to 8). The user approves each one like a permission. See "Shared data between modules". |
| `contributes` | no | What the module adds (below). |

#### `contributes`

| Key | Fields | What it does |
| --- | --- | --- |
| `pages` | `id`, `title`, `entry` | A page in the sidebar. `entry` is an `.html` file inside the folder. The first page is the module's main page. |
| `commands` | `id`, `title`, `prefix?`, `entry?` | A Quick Search command. Running it opens the module and sends it a `command` event: `{commandId}`. With a `prefix` it is also a **typed command** (see below). |
| `hotkeys` | `id`, `title`, `default`, `popup?` | A global shortcut, like `Ctrl+Alt+S`. With `popup`, it opens that pop-up. Without, it opens the module and sends `{commandId: <hotkey id>, source: "hotkey"}`. Users can rebind it in Settings → Hotkeys. |
| `popups` | `id`, `entry`, `width`, `height` | A small window shown by a hotkey. Width 120 to 2000, height 80 to 2000 (CSS pixels). It closes when it loses focus, on Esc, or when the page calls `ok.ui.close()`. |
| `settings` | `key`, `label`, `type`, `default`, ... | Settings that OfficeKit draws for you on the module's Settings page. See below. |

All ids (pages, commands, hotkeys, popups) use lowercase letters, digits and `-`.

#### Typed commands ("n buy toner")

Give a command a `prefix` of 1 to 3 lowercase letters and the user can type the prefix, a space and some text in Quick Search:

```json
"commands": [{ "id": "new-note", "title": "New note", "prefix": "n", "entry": "headless.html" }]
```

Typing `n buy toner` shows **New note: buy toner** at the top of the results. Pressing Enter runs the command **without opening any window**: OfficeKit starts a hidden page (`entry`, or the module's first page if you leave it out), sends it a `command` event `{commandId, text, source: "typed"}`, and closes the page when it calls **`ok.done()`**. A hidden run that hasn't finished after **10 seconds** is closed by OfficeKit.

- Prefixes must be unique. If two modules ask for the same one, the module that comes first (alphabetical by id) keeps it and the other module's prefix is ignored, with a note under its name in **Settings → Modules**. Two commands of one module can't share a prefix (that is a manifest error).
- The hidden page is an ordinary page of your module: it loads `/_sdk/ok.js`, uses `ok.storage`, `ok.files`, `ok.broadcast` and so on. It is never shown. Keep it small (a single `.js` file) so it starts fast.
- The same command, chosen normally from the list (no text), opens the module as usual and sends `{commandId}`.

#### Settings

| `type` | Extra fields | Value |
| --- | --- | --- |
| `text` | | string |
| `number` | `min`, `max` | number (kept inside min and max) |
| `toggle` | | true / false |
| `choice` | `options` (a list of strings; `default` must be one of them) | string |

Read a value with `await ok.settings.get("greeting")`; get told about changes with `ok.on("settings.changed", ({key, value}) => ...)`.

### Permissions

A module can use a permission only if it is **declared in `module.json`** and **approved by the user**. OfficeKit checks this inside the program each time, so a module can't skip it. The first time a module is turned on (and again when an update asks for more), OfficeKit shows these words:

| Permission | What the user reads | Unlocks |
| --- | --- | --- |
| `clipboard` | Read and copy text on your clipboard | `ok.clipboard.*` |
| `search` | Add its own items to Quick Search | `ok.search.publish` |
| `files:pick` | Ask you to choose files, then read the ones you choose | `ok.files.pick`, `ok.files.readPicked` |
| `files:save` | Ask you where to save files (or which folder to save them in), then save them there | `ok.files.saveAs`, `ok.files.pickFolder`, `ok.files.saveInto` |
| `notify` | Show Windows notifications | `ok.notify` |
| `schedule` | Show reminders and alerts at times it sets, even when OfficeKit is in the background | `ok.schedule.*`. Also lets OfficeKit show a Windows notification for the alert (so `notify` is implied for alerts, and you don't need to ask for it). |
| `email` | Start an email in your email app | `ok.os.email` |
| *each `uses` entry* | Read names, companies and emails from Contacts (the wording comes from the other module's `title`) | `ok.share.get` for exactly that `module/share` |

Storage, the module's own files, settings, events, toasts and `ok.ready` need no permission.

### Writing the page

Pages are normal HTML and JavaScript. Two rules come from the isolation:

- **Put scripts in separate `.js` files.** Inline `<script>` blocks are not allowed (and avoid `eval`: the browser does not reliably block it, but it is not supported).
- **No network.** `fetch` can only read the module's own files. Ship what you need inside the folder.

Include the SDK first. OfficeKit serves it, so it always matches the program:

```html
<script src="/_sdk/ok.js"></script>
<script src="index.js"></script>
```

(or in a script module: `import "/_sdk/ok.js";`). It adds the global `ok`.

Every call returns a promise. A failure rejects with `{ code, message }` where `message` is plain English, for example `{ code: "permission-denied", message: "You haven't approved the “notify” permission for this module yet." }`.

### The SDK, API version 1

| Call | Permission | What it does |
| --- | --- | --- |
| `ok.storage.get(key)` | none | Value saved under `key` (any JSON), or `null`. |
| `ok.storage.set(key, value)` | none | Saves JSON. Writes are atomic and batched. Up to 20 MB per module. |
| `ok.storage.delete(key)` | none | Removes a key. |
| `ok.storage.keys()` | none | List of keys. |
| `ok.files.read(path, {as})` | none | Reads a file in the module's own folder. `as` is `"text"` (default) or `"bytes"` (a `Uint8Array`). |
| `ok.files.write(path, data)` | none | Writes a string or `Uint8Array`. Creates folders. Atomic. |
| `ok.files.list(path?)` | none | `[{name, isDir, size, modified}]`. `modified` is milliseconds since 1970, so `new Date(modified)` works. |
| `ok.files.delete(path)` | none | Deletes a file or folder. |
| `ok.files.move(from, to)` | none | Moves or renames inside the module's own folder (for example into a `.trash` folder and back). Creates the target's folders. The move is a single rename, so it is atomic. It never replaces an existing file (the error code is `exists`). Both paths go through the same checks as every other file call, so you can't move anything out of, or into, the folder. |
| `ok.settings.get(key)` | none | The user's value for one of your settings. |
| `ok.on(name, fn)` / `ok.off(name, fn)` | none | Listen to events (below). `ok.on` returns an "unsubscribe" function. |
| `ok.clipboard.writeText(text)` / `readText()` | `clipboard` | Clipboard text. |
| `ok.search.publish(items)` | `search` | Replaces this module's Quick Search items. Each is `{id, title, subtitle?, keywords?}`; at most 5,000. They are remembered, so Quick Search finds them before the module is opened. |
| `ok.files.pick({multiple?, filters?})` | `files:pick` | Shows the Windows open dialog. Returns `[{handle, name, size}]` (empty if cancelled). `filters` is `[{name, extensions: ["txt"]}]`. |
| `ok.files.readPicked(handle, {as})` | `files:pick` | Reads a file the user picked. The module never learns the real path, and a handle only works for the module that received it. |
| `ok.files.saveAs({defaultName?, filters?}, data)` | `files:save` | Shows the save dialog, then writes `data`. Returns `{saved, name?}`. |
| `ok.files.pickFolder()` | `files:save` | Shows the Windows folder dialog. Returns `{handle, name}`, or `null` if cancelled. The module never learns the real path. It can only **save into** the folder, never read or list it. |
| `ok.files.saveInto(folderHandle, name, data)` | `files:save` | Saves `data` in a folder the person chose. `name` must be one plain file name (no folders; no `.exe`, `.bat`, `.lnk` and other program types). A file that is already there is **never replaced**: the new one is called `name (2).ext`. Returns `{name}`, the name it really got. Up to 100 MB. |
| `ok.notify(title, body?)` | `notify` | A Windows notification. |
| `ok.schedule.set(job)` / `cancel(id)` / `list()` | `schedule` | Alerts at a time you choose, kept by OfficeKit itself (they fire when your module isn't open). See "Alerts that fire on time". |
| `ok.clipboard.writeHtml(html, text)` | `clipboard` | Puts formatted text **and** plain text on the clipboard, so pasting into Outlook or Word keeps the formatting. `<script>`, event handlers (`onclick=…`) and `javascript:` links are removed first. Up to 1 MB. |
| `ok.os.email(address, {subject?})` | `email` | Opens the person's email app with a new message to **one plain address**. A second address, a name, a line break, extra headers or any other kind of link is refused (`bad-args`). The subject is cut to 200 characters and encoded. |
| `ok.share.publish(share, rows)` / `ok.share.get("module/share")` | see below | Data one module offers another. See "Shared data between modules". |
| `ok.ui.badge(count)` | none | A number next to this module's entry in the sidebar (0 removes it; up to 999). |
| `ok.broadcast(name, data?)` | none | Sends an event to this module's **other** open pages and pop-ups. It can never reach another module: OfficeKit decides who "this module" is from the window the call came from. See "Talking between a module's own pages". |
| `ok.done()` | none | A typed command that ran in a hidden page has finished; OfficeKit closes the page. Does nothing in a normal page. |
| `ok.ui.toast(text)` | none | A short message in OfficeKit's status bar. |
| `ok.ui.close()` | none | Closes the pop-up (when called from a pop-up page). Pop-ups also close on Esc. |
| `ok.ready()` | none | Tell OfficeKit the page has drawn (used for timing and the watchdog). Call it once when your UI is up. |
| `ok.ping()` | none | Round trip to the core. Handy for testing. |

**Dropped files.** A page can take files dropped on it with the browser's own `dragover` / `drop` events (`event.dataTransfer.files`, and `webkitGetAsEntry()` for whole folders). It gets the file *contents* as `File` objects and never a path. Call `event.preventDefault()` on `dragover` and `drop`. `modules-src/_shared/files.ts` has a ready-made `dropFiles` action and `Source` type (picked or dropped files behind one `read()`); `modules-src/_shared/output.ts` has the "save one file / save many into a folder" helpers.

Paths for `ok.files.*` are relative to the module's own folder (`Documents\OfficeKit2\data\<id>\files\`). `..`, backslashes, drive letters (`C:`), absolute paths, Windows device names (`con`, `nul`...) and links that lead outside are all refused.

#### Events

OfficeKit sends events only to the module's own windows:

| Event | Payload | When |
| --- | --- | --- |
| `command` | `{commandId}` from a Quick Search command or hotkey, or `{itemId}` for a published item | The user ran something that belongs to this module. If the page is still loading, the event waits and arrives as soon as you call `ok.on("command", ...)`. |
| `settings.changed` | `{key, value}` | The user changed one of the module's settings. |
| `theme.changed` | `{theme}` (`"system"`, `"light"` or `"dark"`) | The user changed the theme in Settings → General. The SDK already updates `<html data-theme>` for you; listen only if you draw something yourself (a canvas, say). |
| `schedule.action` | `{jobId, actionId}` | The person pressed one of **your** buttons on one of your alerts. If none of your pages is open, OfficeKit starts a hidden page of yours (the first typed command's `entry`, else your first page) and gives it the event, then the page should call `ok.done()`. |
| `schedule.fired` | `{jobId}` (and `{jobId, missed: true, next}` after a grouped "you missed…" alert was dismissed) | A job fired. Optional: only to refresh an open page. |
| `share.changed` | `{share: "module/share"}` | Data you read with `uses` was republished. |
| *your own names* | whatever you sent | Events sent by `ok.broadcast` from another page of the same module. |

##### The `command` event

`{commandId}` from a Quick Search command or hotkey, `{commandId, text, source: "typed"}` from a typed command (in a hidden page, see above), or `{itemId}` when the user picks one of the items you published with `ok.search.publish`.

**Opening an item works even when the module isn't open.** If the module has no page open (it was never opened, or it was closed because it sat idle), OfficeKit opens its main page first and holds the `command` event until the page has said hello. Your code just needs to call `ok.on("command", ...)`: the event arrives as soon as you do, even if you register after your own data has loaded. Load your data, then open the item. Notes does exactly this: it keeps the requested file name, finishes loading, then selects the note.

OfficeKit also pings every open module window every 2 seconds. The SDK answers automatically. If a module stops answering for 5 seconds (for example an endless loop), the user is asked whether to close it or wait. The rest of OfficeKit keeps working either way.

#### Talking between a module's own pages

A module can have a main page, a pop-up and a hidden typed-command page open at once. They are separate windows, so they don't share variables. Use `ok.storage` / `ok.files` for the data and **`ok.broadcast`** to tell the others it changed:

```js
// in the pop-up, after saving a file
await ok.files.write("note.md", text);
ok.broadcast("notes.changed", { files: ["note.md"] });

// in the main page
ok.on("notes.changed", ({ files }) => reload(files));
```

Rules: the name is 1 to 64 letters, digits, `.`, `-`, `_` or `:`, and can't be one OfficeKit sends itself (`command`, `settings.changed`, `theme.changed`). The data is JSON up to 256 KB. The sender doesn't get its own message. A page that isn't open simply misses it (so always keep the truth in storage or files, and treat the event as "go and look").

#### Alerts that fire on time (`ok.schedule`, permission `schedule`)

Reminders and timers must go off even when your module isn't open, the main window is closed to the tray, or OfficeKit unloaded your pages for being idle. So the **clock lives in OfficeKit**, not in your page.

```js
await ok.schedule.set({
  id: "r:42",                       // yours alone: another module's "r:42" is a different job
  at: Date.now() + 20 * 60 * 1000,  // milliseconds since 1970
  repeat: "none",                   // none | daily | weekdays | weekly | monthly | yearly (calendar maths in local time)
  title: "Call Ahmad",              // plain text
  body: "About the quote",          // optional, plain text
  actions: [{ id: "done", label: "Done" }],  // up to 3 buttons
  snooze: [10, 60],                 // minutes: OfficeKit shows "Snooze 10 min" and "Snooze 1 hour" and does the snoozing itself
});
ok.on("schedule.action", ({ jobId, actionId }) => { /* the person pressed Done */ });
await ok.schedule.list();    // your own jobs only
await ok.schedule.cancel("r:42");
```

- Jobs are saved by OfficeKit in `data\<id>\.core\schedule.json`, **outside** the folder `ok.files` can reach, so a bug (or an attack) in a module can't corrupt or read the schedule. A job with the same `id` is replaced. Up to 500 jobs per module.
- One timer sleeps until the next job is due (it checks at most every 30 seconds, to notice a PC that was asleep). It never polls every second.
- When a job is due OfficeKit shows **its own alert window**, always on top near the tray corner: your icon and name, the title and body, your buttons, the snooze buttons and **Dismiss**. Several alerts stack. It also sends a Windows notification, so a missed alert is still in the action centre.
- **The alert window is OfficeKit's, never yours.** Title, body and button labels are shown as **plain text**: `<b>` and `<script>` appear as those characters, and there are no links. Titles are cut to 200 characters, bodies to 1,000 and labels to 24; control and right-to-left override characters are dropped. Your button ids can't be `snooze` or `dismiss`.
- **Repeating jobs** move to their next time when the alert is answered (a button or Dismiss; a snooze keeps the repeat). If you move a repeating job on yourself, pass `anchor` (the original time) so month ends and daylight-saving changes stay right.
- **Missed jobs** (the PC was asleep or OfficeKit wasn't running for more than a minute after the due time) are shown once, on the next start, as **one** alert, “You missed 3 reminders”, with the list. A repeating job doesn't fire once for every missed occurrence: it just moves to its next time.
- A job of a module that is switched off, or whose permissions aren't approved, doesn't fire. It is kept and carries on when the module is turned back on.

#### Shared data between modules

Contacts and Templates are separate, isolated modules, but Templates can suggest the names from Contacts. One module **offers**, another **uses**, and the person approves it:

```json
// Contacts' module.json
"contributes": { "shares": [{ "id": "people", "title": "names, companies and emails", "fields": ["name", "company", "email"] }] }

// Templates' module.json
"uses": ["contacts/people"]
```

```js
await ok.share.publish("people", rows);            // Contacts, after every change: [{name, company, email}, …]
const people = await ok.share.get("contacts/people");   // Templates: [] when Contacts isn't installed or switched on
ok.on("share.changed", async () => { /* read again */ });
```

- The prompt shows the `uses` in plain words: “Read names, companies and emails from Contacts”. Templates must work when Contacts isn't there, because `get` just returns `[]`.
- **Enforced in Rust:** the consumer must list the exact `module/share` **and** have it approved; the provider can only publish a share it declares; every row is cut down to the declared fields (as text, up to 300 characters each) and a share holds at most 20,000 rows. The rows are kept in the provider's `.core` folder, so they're there without opening the provider.

#### Quick Search items that open a pop-up

`ok.search.publish([{ id, title, subtitle?, keywords?, popup? }])`: with `popup: "quick"` (one of your pop-up ids), choosing the item opens that pop-up and sends it `command {itemId}`, instead of opening your main page. Templates uses this to open its fill form.

### Make it look native: `/_sdk/ok.css`

Add one line and a module looks like the rest of OfficeKit, in light and dark, with no CSS of your own:

```html
<link rel="stylesheet" href="/_sdk/ok.css" />
<script src="/_sdk/ok.js"></script>
```

The SDK sets `data-theme` (`system`, `light` or `dark`) on `<html>` from the very first paint and keeps it in step with Settings → General (it also fires `theme.changed`). Plain elements are styled directly; the classes below add structure.

| You write | You get |
| --- | --- |
| `<button>`, `<button class="primary">`, `<button class="danger">`, `class="ghost"`, `class="icon"`, `class="chip on"` | Secondary, primary and danger buttons; a borderless one; a square icon button; a toggle chip |
| `<input>`, `<input type="search">`, `<textarea>`, `<select>`, `<label class="check"><input type="checkbox"> …` | Text inputs, a search box with a magnifier, text areas (`class="fill"` for a borderless editor that fills its space), drop-downs, check boxes |
| `<div class="toolbar">…</div>` | A bar for a title and buttons |
| `<ul class="list"><li aria-selected="true">…</li></ul>` | A list with hover and a selected row (use `aria-selected="true"` or `class="selected"`) |
| `<div class="empty"><strong>Nothing here</strong>Say what to do next</div>` | A centred empty state |
| `<div class="split"><aside class="side">…</aside><section class="detail">…</section></div>` | A list on the left and an editor on the right |
| `<span class="badge">3</span>` (`primary`, `success`, `warn`, `danger`) | A small badge |
| `.page`, `.row`, `.col`, `.grow`, `.right`, `.scroll`, `.card`, `.muted`, `.small`, `.ellipsis`, `.prose`, `<kbd>`, `<mark>`, `<code>` | Layout and text helpers (`.prose` styles rendered Markdown) |

The colours, spacing and shapes are CSS variables you can use too: `--ok-bg`, `--ok-panel`, `--ok-panel-2`, `--ok-text`, `--ok-dim`, `--ok-line`, `--ok-primary`, `--ok-danger`, `--ok-success`, `--ok-warn`, `--ok-radius`, `--ok-radius-lg`, `--ok-s1` … `--ok-s5`, `--ok-font`, `--ok-mono`. The file is `core/src-tauri/sdk/ok.css` in the source.

### Build a module with Svelte

You don't need a build step to make a module (the plain-JS `templates/module-basic` is the smallest one). If you like Svelte 5 and TypeScript, use the starter:

1. Copy `OfficeKit2/templates/module-svelte/` to `OfficeKit2/modules-src/<your-id>/`.
2. In `public/module.json` set the `id` (and name, description…). In `package.json` set `"name"` to the id and set `"okpack": { "out": "../../modules/<your-id>" }` so the build lands in the folder OfficeKit reads.
3. `npm install`, then `npm run build`. The result is a normal module folder: `module.json`, the `.html` pages, separate `.js` and `.css` files, the icon. **Commit the built folder** (`OfficeKit2/modules/<id>/`) next to the source, so OfficeKit always runs without a build step.
4. In OfficeKit: Settings → Modules → Reload modules → Turn on.

The starter gives you Vite + Svelte 5 + TypeScript, `src/ok.d.ts` (types for the SDK, generated from `core/sdk/ok.ts` by `npm run build:types` in `OfficeKit2/core`), the OfficeKit look through `ok.css`, and `okpack` wired into `npm run build`, `npm run check` and `npm run pack`.

Things the build already takes care of: scripts are separate files (no inline `<script>`), styles are one file, assets are copied. Things to keep in mind: no `localStorage` (use `ok.storage`), no network, and a hidden or idle module is closed, so save what matters.

`OfficeKit2/modules-src/notes/` is a full example (a Svelte main page, a pop-up, a hidden typed-command page, tests with Vitest).

### `okpack`: check, build and pack

`OfficeKit2/tools/okpack/` is a small Node tool. From a module project (the starter already has it in `package.json`) run it as `npx okpack <command>` or through the npm scripts.

| Command | What it does |
| --- | --- |
| `okpack check <folder>` | Validates a module folder with **the same Rust validator OfficeKit uses** (it runs `officekit2-core.exe --check-module <folder>`), so the rules can never drift apart. It also flags inline `<script>` blocks, inline `onclick=`-style handlers, `javascript:` addresses and anything that loads from the internet (scripts, images, style sheets, `@import`). Plain-English problems are listed with `problem:`; things worth a look with `warning:`. Exit code 0 means fine, 1 means problems. |
| `okpack build [dir]` | Runs the project's Vite build, then `check` on the result. |
| `okpack pack [dir]` | Runs `check`, then writes `<id>-<version>.okmod`: a zip of the built folder (the same bytes every time for the same folder). Installing `.okmod` files and signing come in a later version; for now `pack` only produces the file. |

A project's `package.json` says where the build goes: `"okpack": { "out": "dist" }`.

`okpack` finds OfficeKit's program in `OfficeKit2/core/src-tauri/target/release` (or `fast`, `debug`; the newest wins). Use `--exe <path>` or the `OKPACK_EXE` environment variable to point somewhere else. You can also run the checker yourself:

```
officekit2-core.exe --check-module C:\path\to\my-tool
```

### Development builds reload for you

In a **development build** of OfficeKit (never in a release build) the core watches the modules folders. When a file of a module changes, that module's open pages reload; when its `module.json` changes (or a module folder appears or disappears) OfficeKit rescans, so a new hotkey, page or permission shows up at once. Pair it with `npm run watch` in your project (`vite build --watch`) and you see each save in OfficeKit about a second later. Release builds don't watch anything.

### Good to know

- **Idle unload.** A module's window is closed after it has been out of sight for the idle time (default 10 minutes; Settings → General). It comes back fresh when opened. Keep anything important in `ok.storage`.
- **Pop-ups.** A pop-up page is a separate window from the main page. They don't share variables; share through storage, files and `ok.broadcast`.
- **Updating a module.** Replace the files and bump `version`. If the new version asks for more permissions, the user is asked again.
- **Examples.** `OfficeKit2/modules/sample` uses everything above. `OfficeKit2/modules/nosy` tries to break the rules and must always say PASS. `OfficeKit2/templates/module-basic` is the smallest working module, `OfficeKit2/templates/module-svelte` is the Svelte starter, `OfficeKit2/modules-src/notes` is a real tool, and `modules-src/images` and `modules-src/pdf` show batch work (workers, WebAssembly, saving into a chosen folder). Every change to this API is written down with its reason in `OfficeKit2/docs/api-changes.md`.


## 📄 OfficeKit2/docs/api-changes.md

## Module API changes found by building Notes (Phase 2)

Notes was the first real module. Porting it showed what the API 1 of Phase 1 got wrong or left out. Each change below says **what Notes needed and why**. All of them are **backward compatible** (`api` stays `1`): the `sample` module and every module written for Phase 1 run unchanged, and nothing was loosened for convenience (see "Security" under each).

### 1. `ok.files.list` returns `modified`; new `ok.files.move(from, to)`

**What Notes needed.** Notes sorts by "newest first" and shows "Today 09:05". In 1.0 the core listed the folder and returned each note's modified time. The Phase 1 `files.list` returned only `{name, isDir, size}`, so a module could not order its own files without reading each one and keeping its own dates. And the 1.0 trash is "move the file into `.trash`, move it back to restore": with only `read`, `write` and `delete`, a module would have to read, write and delete (not atomic: a crash between the steps loses or duplicates the note, and a big file is copied through the page).

**Change.**
- `files.list` entries now have `modified` (milliseconds since 1970). Extra field only.
- `files.move(from, to)`: a single `rename` inside the module's own folder. Missing folders on the target side are created. It never replaces an existing file (`exists` error) and refuses to move a folder into itself.

**Security.** Both paths go through the same `resolve_in_files` as every other file call (no `..`, no `\`, no `:` or drive letters, no absolute paths, no Windows device names, no symlink or junction that leads out). `move` can't be used to move anything out of the module's folder, or to take something from another module's folder. Rust tests cover moves with every escape on both ends and through a junction. `nosy` checks 7a to 7d try the same from a real module page, and the core checks afterwards that the file it planted in Sample's folder never moved.

### 2. `ok.broadcast(name, data)`: events between a module's own pages

**What Notes needed.** The Quick note pop-up and the Notes page are separate webviews of one module. When the pop-up saves, an open Notes page must show the new note straight away. Phase 1 had no way for a module's pages to talk (storage is shared, but a page can't be told that it changed; polling storage every second would wake a hidden page and burn the idle budget).

**Change.** `ok.broadcast(name, data)` delivers `ok.on(name, ...)` to the module's **other** open webviews (pages, pop-ups and hidden typed-command pages). The sender doesn't get its own message. Names are 1 to 64 characters of letters, digits and `. - _ :` and can't be `command`, `settings.changed` or `theme.changed`. Data is JSON, up to 256 KB.

**Security.** The recipients are chosen by the Rust side from the **calling window's label** (the module id comes from the label, never from the arguments), so a module can't aim a broadcast at another module, whatever it claims in the call. Reserved names stop a module faking a core event to another of its own pages. A Rust test checks the target list (other modules and the sender are never included). `nosy` check 7f broadcasts while claiming to be Sample, and the core confirms afterwards that Sample heard nothing, with a control that proves Sample's listener works.

### 3. Typed commands: `"prefix"` on a command, and the hidden run (`entry`, `ok.done()`)

**What Notes needed.** In 1.0, typing `n buy toner` in Quick Search and pressing Enter saves "buy toner" as a note **without opening the main window**. Phase 1 commands could only open the module and send it a `command` event, which means a visible window and a page that loads the whole app just to write one file.

**Change.**
- A manifest command may declare `"prefix"` (1 to 3 lowercase letters). Quick Search recognises `<prefix> <text>` and shows **"<command title>: <text>"** first. Enter sends the module `{commandId, text, source: "typed"}`.
- The command runs in a **hidden page**: the core creates a webview in a hidden background window (`entry` in the command, default: the module's first page), delivers the event once the page says hello, and closes the page when it calls `ok.done()`. The core closes it after **10 seconds** regardless. No "not responding" prompt for hidden pages.
- Prefixes must be unique. Within one module a repeat is a manifest error. Between modules the first (by id) keeps it, the later one is ignored, and Settings → Modules shows a plain-English note on that module.
- `entry` is validated like any page entry (safe path, an `.html` file that exists) and is only allowed together with a `prefix`.

**Security.** A hidden page is a normal module webview: same `mod-<id>…` label, same CSP and sandbox, same single door, same permission checks. It is created only for modules that are switched on **and** approved. It can't be started with text of the module's choosing from outside: Quick Search (the shell) starts it. Nothing is trusted from the typed text except that it is shown and passed as data.

### 4. Opening a specific item when the module isn't open yet

**What Notes needed.** Choosing a note in Quick Search must open Notes on that note, including right after OfficeKit started, after the module was unloaded for being idle, and after the main window was closed to the tray.

**What was wrong.** The event path (`command` with `{itemId}`) was already there, and queued until the page's first `hello`. But when the main window had been closed to the tray, the core tried to create the page in a window that didn't exist ("The OfficeKit window isn't open") and the click did nothing.

**Change.** Running a command or opening an item now first makes sure the main window exists (creating it hidden, then showing it once its shell has drawn), then opens or wakes the module's page and queues the event. Behaviour is documented in the "`command` event" section of `module-api.md`: **the event arrives when the page calls `ok.on("command", ...)`, whenever that is**, so a module should finish loading its data and then act on the event. The SDK keeps events that arrive before anyone listens and replays them on `ok.on`.

### 5. Theme: `<html data-theme>` set by the SDK, `ok.on("theme.changed")`

**What Notes needed.** A module that only uses `ok.css` has to look right in light and dark, and follow the theme switch in Settings without being reloaded.

**Change.** The core puts the current theme in front of `/_sdk/ok.js` (so the **first paint** is already right, with no flash), the SDK sets `data-theme` on `<html>`, and `theme.changed {theme}` is sent to every open module window when the setting changes. `/_sdk/ok.css` (served by the core like `ok.js`) uses `data-theme`, and follows Windows when it is `system`.

**Security.** The theme string is checked against `system | light | dark` before it is written into the script, so the file can't be used to inject code (a Rust test tries a hostile value).

### 6. Smaller things

- **Typed overloads in the SDK types.** `ok.files.read(path)` is typed as `string` and `ok.files.read(path, {as: "bytes"})` as `Uint8Array`, so TypeScript modules need no casts. `core/sdk/ok.d.ts` is generated from `ok.ts` (`npm run build:types`) so it can't drift.
- **Module icons.** The manifest `icon` is now drawn in the sidebar and in Settings → Modules. The shell reads the file itself (svg, png, jpg, webp or ico, up to 200 KB, inside the module folder only) and draws it as an `<img>`, so an icon can never run code. Modules without an icon get a neutral box.
- **Dev reload and `okpack`.** Not API changes; see `module-api.md`.

### What is **not** changed

- `api` stays `1`. A module that works today keeps working. Old cores ignore nothing silently: a module that uses `files.move` on an older core gets the plain "OfficeKit doesn't have a call named “files.move”" error, and a manifest with `prefix` on an older core shows as **Broken** ("module.json has a field OfficeKit doesn't know"), so the author finds out at once rather than seeing odd behaviour.
- No Notes-specific Rust. Everything Notes does is module code on `ok.files`, `ok.storage`, `ok.search`, `ok.broadcast` and `ok.settings`.
- No new permissions. Moving and broadcasting stay inside the module, like the rest of its own folder.

### For the next tools (Phase 3 hints)

- Images and PDF need `files:pick` / `files:save` (already there) and probably a way to **save into a user-chosen folder** or to open a picked folder; Phase 2 didn't need that, so it isn't built.
- Heavy libraries and WASM: the module CSP allows `wasm-unsafe-eval`; the core has no limit on module script size, but every module is a separate renderer process, so measure memory (Notes costs about what `sample` does).
- Anything that needs the module's data to survive a rename of the data folder relies on the copy done by Settings → General → Change; module data lives entirely under `data\<id>\`.


## 📄 OfficeKit2/build-your-own-module.md

## Build your own OfficeKit module

**OfficeKit 2.0 · module API version 1**

This one file is everything you need to make a new tool ("module") for OfficeKit. You don't need the OfficeKit source code.

---

### For people: how to use this file

1. Open any AI coding agent, such as Claude, ChatGPT, Cursor or Copilot.
2. Give it this whole file, then say what you want in one or two sentences. For example: *"Using this guide, build me an OfficeKit module that counts words and characters in text I paste."*
3. The agent gives you a folder of files. Put that folder in your OfficeKit modules folder:
   - Normal install: `Documents\OfficeKit2\modules\`
   - Portable install: `OfficeKit2-data\modules\` next to the OfficeKit program
   - Or open OfficeKit and go to **Settings → Modules → Open modules folder**.
4. In OfficeKit, go to **Settings → Modules**, press **Reload modules**, then **Turn on**. OfficeKit lists what the tool is asking to do. Press **Allow**.
5. Your tool is now in the sidebar. If something is wrong, it shows as **Broken** with the reason in plain English. Paste that reason back to the agent and it can fix it.

To update a tool, replace its files, raise the `version` in `module.json`, and turn the module off and on again. To remove a tool, delete its folder.

A module can never break OfficeKit or other modules. Each one runs in its own sealed window, with no internet, and can only do what you approved.

---

### For the AI agent: your instructions

You are building an **OfficeKit module**. OfficeKit is a small, offline Windows desktop toolkit. Think of it like a phone: OfficeKit is the phone, and modules are the apps. A module is **a folder of plain web files** (HTML, CSS and JavaScript). There is no installer and no build step.

#### What to deliver

1. A folder named exactly after the module's `id`, containing:
   - `module.json` (the manifest, see below)
   - at least one `.html` page
   - separate `.js` files for all scripts
   - `icon.svg` (a simple 24×24 icon)
   - any libraries the module needs, copied into the folder (no CDNs)
2. A short plain-English note for the person: what the tool does, which permissions it asks for and why, and any hotkey or Quick Search prefix it adds.

#### Default approach

- Use **plain HTML and JavaScript with no build step** unless the person asks for something else. Then the folder can be dropped straight in.
- Use `/_sdk/ok.css` for the look, so the tool matches OfficeKit in light and dark mode without any CSS of your own.
- Ask for **as few permissions as possible**. Each one is shown to the person and has to be approved.
- Keep all data in `ok.storage` or `ok.files`. A module's window is closed when it sits idle, so anything held only in variables is lost.
- Call `ok.ready()` once the page has drawn.
- If the person's idea needs something this API can't do (see [What modules can't do](#what-modules-cant-do)), say so plainly and suggest the closest thing that works. Never invent SDK calls or manifest fields. OfficeKit rejects unknown fields, so a made-up one makes the module show as Broken.

---

### 1. Folder layout

```
my-tool/                 ← folder name must equal "id" in module.json
  module.json            ← required
  icon.svg               ← optional, recommended (svg/png/jpg/webp/ico, up to 200 KB)
  index.html             ← main page
  index.js               ← its code (always a separate file)
  popup.html, popup.js   ← optional pop-up window
  headless.html/.js      ← optional hidden page for typed commands
  lib/…                  ← optional bundled libraries, workers, .wasm files
```

All paths inside `module.json` are relative to this folder. They use forward slashes, with no `..`, no `\`, no `:` and no leading `/`.

---

### 2. The manifest: `module.json`

OfficeKit is **strict**. An unknown field, a typo or a wrong value makes the module show as Broken, with the reason.

#### Smallest valid manifest

```json
{
  "id": "my-tool",
  "name": "My Tool",
  "version": "0.1.0",
  "api": 1,
  "author": "Your name",
  "description": "What this tool does, in one sentence",
  "icon": "icon.svg",
  "permissions": [],
  "contributes": {
    "pages": [{ "id": "main", "title": "My Tool", "entry": "index.html" }]
  }
}
```

#### Top-level fields

| Field | Required | Rules |
| --- | --- | --- |
| `id` | yes | Lowercase letters, digits and `-`, up to 48 characters. Must be unique. **The folder name must equal it.** |
| `name` | yes | 1 to 60 characters. Shown in the sidebar and Settings. |
| `version` | yes | Three numbers, like `1.2.3`. |
| `api` | yes | Always `1`. |
| `author` | no | Up to 80 characters. Shown in the permission prompt. |
| `description` | no | Up to 300 characters. |
| `icon` | no | A file inside the folder. |
| `permissions` | no | A list from the [permissions table](#3-permissions). Listing a permission twice, or an unknown one, is an error. |
| `uses` | no | Data read from another module, as `"module-id/share-id"`, up to 8. Approved like a permission. See [Shared data](#shared-data-between-modules). |
| `contributes` | no | What the module adds to OfficeKit (below). |

#### `contributes`

Every `id` here uses lowercase letters, digits and `-`. Ids must be unique within their list.

| Key | Fields | What it does |
| --- | --- | --- |
| `pages` | `id`, `title`, `entry` | A page in the sidebar. `entry` is an `.html` file in the folder. The **first page is the main page**. |
| `commands` | `id`, `title`, `prefix?`, `entry?` | A Quick Search command. Choosing it opens the module and sends a `command` event `{commandId}`. With a `prefix`, it is also a **typed command** (see [recipe C](#c-typed-command-in-quick-search-n-buy-toner)). `entry` is allowed only together with `prefix`. |
| `hotkeys` | `id`, `title`, `default`, `popup?` | A global shortcut such as `"Ctrl+Alt+K"`. With `popup`, it opens that pop-up, which must exist in `popups`. Without it, it opens the module and sends `{commandId: <hotkey id>, source: "hotkey"}`. The person can rebind it in Settings → Hotkeys. |
| `popups` | `id`, `entry`, `width`, `height` | A small window that a hotkey or Quick Search item opens. Width is 120 to 2000 and height is 80 to 2000 (CSS pixels). It closes on Esc, when it loses focus, or when the page calls `ok.ui.close()`. |
| `settings` | `key`, `label`, `type`, `default`, … | Settings that OfficeKit draws for you on the module's Settings page (below). |
| `shares` | `id`, `title`, `fields` | Data this module offers to other modules. See [Shared data](#shared-data-between-modules). Up to 8. |

#### Settings types

The setting `key` uses letters, digits, `_` and `-`, up to 40 characters.

| `type` | Extra fields | Value |
| --- | --- | --- |
| `text` | | string |
| `number` | `min`, `max` (optional) | number. `default` must be inside min and max. |
| `toggle` | | `true` / `false` |
| `choice` | `options`: a list of strings. `default` must be one of them. | string |

```json
"settings": [
  { "key": "greeting", "label": "Greeting", "type": "text", "default": "Hello" },
  { "key": "count", "label": "How many", "type": "number", "min": 1, "max": 10, "default": 3 },
  { "key": "loud", "label": "Shout it", "type": "toggle", "default": false },
  { "key": "style", "label": "Style", "type": "choice", "options": ["plain", "fancy"], "default": "plain" }
]
```

#### Already taken by built-in modules

Pick something else to avoid clashes:

- **Hotkeys:** `Ctrl+Alt+Space` (Quick Search), `Ctrl+Alt+N`, `Ctrl+Alt+R`, `Ctrl+Alt+D`, `Ctrl+Alt+T`, `Ctrl+Alt+C`, `Ctrl+Alt+S`.
  If a hotkey is already taken, OfficeKit tells the person and they can choose another one.
- **Typed-command prefixes:** `n`, `r`, `t`, `td`.
  If two modules want the same prefix, the module whose id comes first alphabetically keeps it.

---

### 3. Permissions

A module can use a permission only if it is **listed in `module.json` and approved by the person**. OfficeKit checks this on every call. Everything not listed here needs **no permission**: storage, the module's own files, settings, events, toasts, badge, broadcast, `ok.ready`, `ok.done` and `ok.ping`.

| Permission | What the person reads | Unlocks |
| --- | --- | --- |
| `clipboard` | Read and copy text on your clipboard | `ok.clipboard.*` |
| `search` | Add its own items to Quick Search | `ok.search.publish` |
| `files:pick` | Ask you to choose files, then read the ones you choose | `ok.files.pick`, `ok.files.readPicked` |
| `files:save` | Ask you where to save a file, then save it there | `ok.files.saveAs` |
| `notify` | Show Windows notifications | `ok.notify` |
| `schedule` | Show reminders and alerts at times it sets, even when OfficeKit is in the background | `ok.schedule.*` (alerts include a Windows notification, so `notify` isn't needed for them) |
| `email` | Start an email in your email app | `ok.os.email` |

There is **no** network permission.

---

### 4. Rules for pages (the sandbox)

Each page runs in a sealed window with this security policy:

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline';
img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob: data:;
connect-src 'self' data: blob:; worker-src 'self' blob:; frame-src 'none'; object-src 'none';
base-uri 'none'; form-action 'none'; sandbox allow-scripts
```

In plain terms:

| ✅ Allowed | ❌ Not allowed |
| --- | --- |
| `<script src="file.js">` from the module folder, including `type="module"` | Inline `<script>…</script>` blocks, `onclick="…"` attributes, `javascript:` links |
| `<style>` blocks and `style="…"` attributes | Anything loaded from the internet: CDNs, web fonts, remote images, `fetch` to a URL |
| `fetch()` of the module's own files (for example a bundled JSON or `.wasm` file) | `eval` / `new Function` (not supported) |
| Web Workers from the module's own files, and WebAssembly | `localStorage`, `sessionStorage`, IndexedDB and cookies. Use `ok.storage` instead. |
| `data:` and `blob:` images, `<canvas>`, `URL.createObjectURL` | `alert()`, `confirm()`, `prompt()`, `window.open()`, `<form>` submit, `<iframe>`, download links. Draw your own confirm UI, and use `ok.files.saveAs` to save files. |

Load the SDK **before** your own script:

```html
<link rel="stylesheet" href="/_sdk/ok.css">
<script src="/_sdk/ok.js"></script>
<script src="index.js"></script>
```

In an ES module you can write `import "/_sdk/ok.js";` instead. This adds a global `ok`. OfficeKit serves `/_sdk/` itself, so don't copy those files into the module.

---

### 5. The SDK (`ok`)

Every call returns a **Promise**. If a call fails, it rejects with `{ code, message }`, where `message` is plain English. For example, `code: "permission-denied"` means the permission wasn't declared or approved. Show `message` to the person with `ok.ui.toast(e.message)`.

#### Always available

| Call | What it does |
| --- | --- |
| `ok.ready()` | Tells OfficeKit the page has drawn. Call it once. |
| `ok.ping()` | Round trip to the core. Resolves to the core's clock in ms. |
| `ok.on(name, fn)` → `unsubscribe()` | Listens to an event. Events sent before you listened are kept and delivered when you call `ok.on`. |
| `ok.off(name, fn)` | Stops listening. |
| `ok.storage.get(key)` | The JSON value saved under `key`, or `null`. |
| `ok.storage.set(key, value)` | Saves any JSON value. Saves are atomic. Up to 20 MB per module. |
| `ok.storage.delete(key)` / `ok.storage.keys()` | Removes a key / lists the keys. |
| `ok.files.read(path)` → string | Reads a file in the module's private folder. |
| `ok.files.read(path, {as: "bytes"})` → `Uint8Array` | Reads it as bytes. |
| `ok.files.write(path, data)` | Writes a string, `Uint8Array` or `ArrayBuffer`. Creates folders. Atomic. |
| `ok.files.list(path?)` | Returns `[{name, isDir, size, modified}]`. `modified` is in ms since 1970. |
| `ok.files.delete(path)` | Deletes a file or folder. |
| `ok.files.move(from, to)` | Moves or renames inside the private folder. Never overwrites: fails with code `exists`. |
| `ok.settings.get(key)` | The person's value for one of your `settings`. |
| `ok.ui.toast(text)` | Shows a short message in OfficeKit's status bar. |
| `ok.ui.close()` | Closes the pop-up (when called from a pop-up page). |
| `ok.ui.badge(count)` | Shows a number next to the module in the sidebar (0 hides it, max 999). |
| `ok.broadcast(name, data?)` | Sends an event to this module's **other** open pages and pop-ups. Never reaches other modules. Name: 1–64 characters of letters, digits and `. - _ :`. Data: JSON up to 256 KB. |
| `ok.done()` | A hidden typed-command page is finished. OfficeKit closes it. |

`ok.files.*` paths are relative to the module's **private** folder. They can't reach the person's other files. To read or save the person's own files, use `files:pick` and `files:save`.

#### Needs a permission

| Call | Permission | What it does |
| --- | --- | --- |
| `ok.clipboard.writeText(text)` / `ok.clipboard.readText()` | `clipboard` | Writes or reads clipboard text. |
| `ok.clipboard.writeHtml(html, text)` | `clipboard` | Puts formatted text **and** plain text on the clipboard, so pasting into Outlook or Word keeps the formatting. Scripts are removed. Up to 1 MB. |
| `ok.search.publish(items)` | `search` | Replaces this module's Quick Search items. Each item is `{id, title, subtitle?, keywords?, popup?}`, up to 5,000. They are remembered even when the module is closed. |
| `ok.files.pick({multiple?, filters?})` | `files:pick` | Shows the Windows Open dialog. Returns `[{handle, name, size}]`, or `[]` if cancelled. `filters` is `[{name: "Images", extensions: ["png", "jpg"]}]`. |
| `ok.files.readPicked(handle, {as?})` | `files:pick` | Reads a picked file. The default is bytes (`Uint8Array`). Use `{as: "text"}` for a string. The real path is never revealed. |
| `ok.files.saveAs({defaultName?, filters?}, data)` | `files:save` | Shows the Save dialog and writes `data`. Returns `{saved, name?}`. |
| `ok.notify(title, body?)` | `notify` | Shows a Windows notification. |
| `ok.schedule.set(job)` / `ok.schedule.cancel(id)` / `ok.schedule.list()` | `schedule` | Alerts at set times, even when the module isn't open. See [recipe F](#f-reminders-that-fire-on-time). |
| `ok.os.email(address, {subject?})` | `email` | Opens the email app with a new message to **one plain address**. |
| `ok.share.get("module/share")` | listed in `uses` | Reads rows another module offers. Returns `[]` if that module isn't installed or isn't on. |
| `ok.share.publish(shareId, rows)` | declared in `contributes.shares` | Offers rows to other modules. |

#### Events

| Event | Payload | When |
| --- | --- | --- |
| `command` | `{commandId}` from a Quick Search command or hotkey; `{commandId, text, source: "typed"}` from a typed command; `{itemId}` when a published search item is chosen | The person ran something that belongs to this module. If the page wasn't open, OfficeKit opens it and holds the event until you call `ok.on("command", …)`. |
| `settings.changed` | `{key, value}` | The person changed one of your settings. |
| `theme.changed` | `{theme}`: `"system"`, `"light"` or `"dark"` | The theme changed. `ok.css` already follows it, so you only need this if you draw on a canvas. |
| `schedule.action` | `{jobId, actionId}` | The person pressed one of your buttons on one of your alerts. |
| `schedule.fired` | `{jobId}` | One of your jobs went off. Optional: use it to refresh an open page. |
| `share.changed` | `{share}` | Data you read through `uses` was updated. |
| your own names | anything | Sent by `ok.broadcast` from another page of the same module. |

Don't use these reserved names with `ok.broadcast`: `command`, `settings.changed`, `theme.changed`, `schedule.action`, `schedule.fired`, `share.changed`.

---

### 6. Make it look native: `/_sdk/ok.css`

Link `/_sdk/ok.css` and use plain elements. The look follows OfficeKit's light and dark theme automatically.

| Write | Get |
| --- | --- |
| `<button>`, `<button class="primary">`, `class="danger"`, `class="ghost"`, `class="icon"`, `class="chip on"` | Buttons in OfficeKit's style |
| `<input>`, `<input type="search">`, `<textarea>`, `<textarea class="fill">`, `<select>`, `<label class="check"><input type="checkbox"> Text</label>` | Form controls |
| `<div class="toolbar">…</div>` | A title-and-buttons bar |
| `<ul class="list"><li aria-selected="true">…</li></ul>` | A list with hover and a selected row |
| `<div class="empty"><strong>Nothing here yet</strong>Press N to add one</div>` | A centred empty state |
| `<div class="split"><aside class="side">…</aside><section class="detail">…</section></div>` | A list on the left, details on the right |
| `<span class="badge primary">3</span>` (also `success`, `warn`, `danger`) | A small badge |
| `.page`, `.row`, `.col`, `.grow`, `.right`, `.scroll`, `.card`, `.muted`, `.small`, `.ellipsis`, `.prose`, `<kbd>`, `<mark>`, `<code>` | Layout and text helpers |

CSS variables for your own styles: `--ok-bg`, `--ok-panel`, `--ok-panel-2`, `--ok-text`, `--ok-dim`, `--ok-line`, `--ok-primary`, `--ok-danger`, `--ok-success`, `--ok-warn`, `--ok-radius`, `--ok-radius-lg`, `--ok-s1` … `--ok-s5` (spacing), `--ok-font`, `--ok-mono`.

Design habits that match the rest of OfficeKit:
- One obvious main action per screen.
- `Enter` does the obvious thing and `Esc` cancels.
- Clear empty states that say what to do next.
- Plain-English messages.
- Ask before anything destructive, using your own inline "Are you sure?" row (not `confirm()`).

---

### 7. Recipes

#### A. Starter module (copy this)

`module.json`

```json
{
  "id": "my-tool",
  "name": "My Tool",
  "version": "0.1.0",
  "api": 1,
  "author": "Your name",
  "description": "What this tool does, in one sentence",
  "icon": "icon.svg",
  "permissions": [],
  "contributes": {
    "pages": [{ "id": "main", "title": "My Tool", "entry": "index.html" }]
  }
}
```

`index.html`

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>My Tool</title>
  <link rel="stylesheet" href="/_sdk/ok.css">
  <script src="/_sdk/ok.js"></script>
</head>
<body>
  <div class="page">
    <h1>My Tool</h1>
    <p>You clicked <b id="n">0</b> times (remembered between sessions).</p>
    <div class="row"><button class="primary" id="go">Click me</button></div>
  </div>
  <script src="index.js"></script>
</body>
</html>
```

`index.js`

```js
(async () => {
  let n = (await ok.storage.get("clicks")) || 0;
  const show = () => (document.getElementById("n").textContent = n);
  show();
  document.getElementById("go").onclick = async () => {
    n += 1;
    show();
    await ok.storage.set("clicks", n);
  };
  ok.ready();
})();
```

`icon.svg`

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#2563eb"/><circle cx="12" cy="12" r="4" fill="#fff"/></svg>
```

#### B. A hotkey that opens a small pop-up

```json
"permissions": ["clipboard"],
"contributes": {
  "pages":   [{ "id": "main", "title": "My Tool", "entry": "index.html" }],
  "popups":  [{ "id": "quick", "entry": "popup.html", "width": 420, "height": 240 }],
  "hotkeys": [{ "id": "open-quick", "title": "Open My Tool pop-up", "default": "Ctrl+Alt+K", "popup": "quick" }]
}
```

```js
// popup.js
const box = document.getElementById("t");
box.focus();
box.addEventListener("keydown", async (e) => {
  if (e.key === "Enter" && e.ctrlKey) {
    await ok.clipboard.writeText(box.value);
    await ok.storage.set("last", box.value);
    ok.broadcast("mytool.changed");   // tell an open main page to reload
    ok.ui.toast("Copied");
    ok.ui.close();
  }
});
ok.ready();

// index.js (main page)
ok.on("mytool.changed", async () => render(await ok.storage.get("last")));
```

#### C. Typed command in Quick Search ("n buy toner")

The person types `wc hello world` in Quick Search and presses Enter. The command runs in a hidden page with no window.

```json
"contributes": {
  "pages":    [{ "id": "main", "title": "Word Count", "entry": "index.html" }],
  "commands": [{ "id": "count", "title": "Count words", "prefix": "wc", "entry": "headless.html" }]
}
```

```html
<!-- headless.html -->
<!doctype html><html><head><meta charset="utf-8"><script src="/_sdk/ok.js"></script></head>
<body><script src="headless.js"></script></body></html>
```

```js
// headless.js
ok.on("command", async ({ commandId, text }) => {
  try {
    if (commandId === "count" && text) {
      const words = text.trim().split(/\s+/).length;
      await ok.ui.toast(`${words} words`);
    }
  } finally {
    ok.done();   // always: OfficeKit closes the page (and closes it anyway after 10 seconds)
  }
});
```

Prefix rules: 1 to 3 lowercase letters. Keep the hidden page tiny so it starts fast.

#### D. Quick Search items that open something

```js
// needs "search"
await ok.search.publish(items.map((x) => ({
  id: x.id, title: x.name, subtitle: x.group, keywords: [x.tag],
  // popup: "quick",   // optional: open this pop-up instead of the main page
})));

ok.on("command", async ({ itemId }) => {
  if (itemId) { await loadData(); select(itemId); }
});
```

Publish again every time the data changes. Each call replaces the whole list.

#### E. Open a file and save a result

```js
// needs "files:pick" and "files:save"
const [f] = await ok.files.pick({ filters: [{ name: "Text", extensions: ["txt", "csv"] }] });
if (!f) return;                                    // cancelled
const text = await ok.files.readPicked(f.handle, { as: "text" });
const result = text.toUpperCase();
const { saved, name } = await ok.files.saveAs(
  { defaultName: f.name.replace(/(\.\w+)?$/, "_upper$1"), filters: [{ name: "Text", extensions: ["txt"] }] },
  result,
);
if (saved) ok.ui.toast(`Saved ${name}`);
```

For binary files (images, PDFs), `readPicked` returns a `Uint8Array` by default. Process it with a bundled library or a canvas, and pass a `Uint8Array` to `saveAs`. Do heavy work in a Web Worker (`new Worker("worker.js")`) so the page stays responsive.

#### F. Reminders that fire on time

The clock lives in OfficeKit, so alerts go off even when the module is closed.

```js
// needs "schedule"
await ok.schedule.set({
  id: "water",                        // your own id. The same id replaces the old job.
  at: Date.now() + 60 * 60 * 1000,    // ms since 1970
  repeat: "none",                     // none | daily | weekdays | weekly | monthly | yearly
  title: "Drink some water",          // plain text only
  body: "Optional second line",
  actions: [{ id: "done", label: "Done" }],   // up to 3 buttons; ids can't be "snooze" or "dismiss"
  snooze: [10, 60],                   // OfficeKit shows "Snooze 10 min" / "Snooze 1 hour"
});
ok.on("schedule.action", async ({ jobId, actionId }) => {
  /* the person pressed Done */
  ok.done();
});
```

Limits:
- Up to 500 jobs per module.
- Title up to 200 characters, body up to 1,000, button labels up to 24.

If none of your pages is open when a button is pressed, OfficeKit starts a hidden page (the first typed command's `entry`, otherwise your main page) and sends it the `schedule.action` event. That's why the handler calls `ok.done()`.

#### Shared data between modules

One module **offers** data and another **uses** it. The person approves the link.

```json
// provider's module.json
"contributes": { "shares": [{ "id": "people", "title": "names and emails", "fields": ["name", "email"] }] }

// consumer's module.json
"uses": ["contacts/people"]
```

```js
await ok.share.publish("people", rows);                 // provider: [{name, email}, …], after every change
const people = await ok.share.get("contacts/people");   // consumer: [] if the provider isn't there
ok.on("share.changed", reload);
```

Limits:
- `fields`: up to 12, each made of lowercase letters, digits and `_`.
- Values are cut to text of 300 characters.
- Up to 20,000 rows.
- `title` (up to 100 characters) completes the sentence "Read … from Contacts" in the permission prompt.

The built-in **Contacts** module offers `contacts/people` with the fields `name`, `company` and `email`.

#### Using a library

Download the library's built browser file (for example `lib/papaparse.min.js` or `lib/pdf-lib.min.js`), put it in the folder, and load it with `<script src="lib/…">` before your own script. For WebAssembly, load the `.wasm` from the module folder with `fetch`. For workers, use `new Worker("lib/worker.js")`.

#### Using a framework (optional)

Svelte, React or Vue work if the **built output** follows the rules in section 4: separate `.js` files (no inline scripts), relative asset paths (Vite: `base: "./"`), no network, and no `localStorage`. Put `module.json` and `icon.svg` in the framework's `public/` folder so they are copied into the build. The **built folder** is the module, not the source project.

---

### 8. Behaviour to design for

- **Idle unload.** A page that has been out of sight for a while (10 minutes by default) is closed, and comes back fresh when opened. Save as you go.
- **Pop-ups and pages are separate windows** and don't share variables. Share through `ok.storage` or `ok.files`, and use `ok.broadcast` as a "go and look" signal.
- **Watchdog.** OfficeKit checks every 2 seconds that the page is responsive. If it hangs for 5 seconds (an endless loop, say), the person is asked whether to close it or wait. Put long work in a Web Worker.
- **Updates.** Raise `version`. If the new version asks for more permissions, the person is asked again.
- **Data location.** Storage and files live in `Documents\OfficeKit2\data\<id>\`. The person can back it up. Deleting the module folder doesn't delete this data.

### What modules can't do

Say so honestly if the person's idea needs one of these:

- Use the internet (no web requests, APIs or online services).
- Read or write the person's files without them picking the file in a dialog. There's no folder watching and no "save into this folder" yet.
- Run programs, open other apps (except starting an email), or control other windows.
- Read other modules' data, except through an approved share.
- Run native code, `.exe` files or `.dll` files. A module is web files only, and WebAssembly is fine.

---

### 9. Checklist before you hand it over

- [ ] Folder name equals `id`. The `id` uses lowercase letters, digits and `-` only.
- [ ] `module.json` has `id`, `name`, `version` (x.y.z) and `api: 1`, and **no fields beyond those in this guide**.
- [ ] Every `entry` and the `icon` file exist, with paths relative to the folder.
- [ ] Every hotkey with `popup` points at a real pop-up id.
- [ ] Every `ok.*` call that needs a permission has that permission listed, and nothing extra is listed.
- [ ] `/_sdk/ok.js` is loaded before your script on **every** page, including pop-ups and hidden pages.
- [ ] No inline `<script>`, no `onclick="…"`, no `javascript:`, no `eval`.
- [ ] No URLs to the internet anywhere: scripts, fonts, images, CSS `@import`, `fetch`.
- [ ] No `localStorage`, `alert`, `confirm`, `prompt` or `window.open`.
- [ ] `ok.ready()` is called on each visible page. `ok.done()` is called in every hidden typed-command handler, in a `finally` block.
- [ ] Errors from `ok.*` are caught and shown with `ok.ui.toast(e.message)`.
- [ ] Hotkeys and prefixes don't reuse the taken ones listed in section 2.
- [ ] A short note for the person: what it does, the permissions and why, and its hotkey and prefix.


## 📄 OfficeKit2/templates/module-svelte/README.md

## Module starter: Svelte + TypeScript

A ready-to-build OfficeKit 2.0 module. The **source** is here; the **build output** (`dist/`) is a normal module folder.

### Make your own module (about 2 minutes)

1. **Copy this folder** to `OfficeKit2/modules-src/<your-id>/` (the id uses lowercase letters, digits and `-`, for example `my-tool`).
2. In the copy, open `public/module.json` and set `id` to your id (and the `name`, `description`...). In `package.json` set `"name"` to your id, and change `"okpack": { "out": "dist" }` to `"okpack": { "out": "../../modules/<your-id>" }` so the build lands where OfficeKit looks.
3. Open a terminal in the copy and run:

   ```
   npm install
   npm run build
   ```

   The build checks the module with OfficeKit's own rules and tells you in plain English what is wrong, if anything.
4. Start OfficeKit, open **Settings → Modules → Reload modules**, press **Turn on** next to your module, then **Allow**. It appears in the sidebar.

`okpack` needs OfficeKit's program once to check modules. If it says it can't find it, build OfficeKit (`cd OfficeKit2/core`, `npm run tauri build -- --no-bundle`) or set `OKPACK_EXE` to the path of `officekit2-core.exe`.

### While you work

- `npm run watch` rebuilds when you save. In a development build of OfficeKit the open module reloads by itself.
- `npm run check` type-checks the Svelte code and re-checks the built folder.
- `npm run pack` writes `<id>-<version>.okmod` (a zip of the built folder) to share. Installing `.okmod` files comes in a later version; for now copy the folder into the modules folder.

### What is where

| File | What it is |
| --- | --- |
| `public/module.json` | The manifest: name, pages, commands, hotkeys, pop-ups, settings, permissions. Copied unchanged into the build. |
| `public/icon.svg` | The icon shown in the sidebar and in Settings. |
| `index.html` | The page. It loads OfficeKit's styles and SDK (`/_sdk/ok.css`, `/_sdk/ok.js`) and your code. |
| `src/main.ts`, `src/App.svelte` | Your code. |
| `src/ok.d.ts` | Types for the `ok` SDK. Generated from OfficeKit's SDK (`npm run build:types` in `OfficeKit2/core`); don't edit. |

### Rules that come from OfficeKit's isolation

- Code lives in separate `.js` files (the build does this). No inline `<script>` and no `onclick="..."` attributes.
- No internet. Put fonts, images and libraries inside the module.
- No browser storage (`localStorage`...). Use `ok.storage` and `ok.files`.
- A module only gets the permissions it lists in `module.json` **and** the user approves.

The full reference is `OfficeKit2/docs/module-api.md`.


---

# Part 8: Module READMEs


## 📄 OfficeKit2/modules/notes/README.md

## Notes

Quick notes as plain Markdown files, for OfficeKit 2.0.

- **Notes page** (sidebar): a list (pinned first, then newest first), search over the text, Markdown preview, pin, and a Trash you can restore from. Notes are never deleted for good.
- **Quick note** (`Ctrl+Alt+N`, from anywhere): a box with the cursor ready. `Tab` switches between "new note" and "add to today's daily log". `Ctrl+Enter` or `Esc` saves and closes; clicking away saves too. Nothing typed means nothing saved.
- **Quick Search** (`Ctrl+Alt+Space`): finds your notes. Type `n buy toner` and press Enter to save "buy toner" as a new note without opening anything.
- **Keys on the Notes page:** `N` new note, `Ctrl+F` search, `Esc` leaves the preview.

### Where the notes are

Plain `.md` files in `Documents\OfficeKit2\data\notes\files\` (deleted ones in its `.trash` folder). Pinned notes are remembered in `Documents\OfficeKit2\data\notes\store.json`.

### Bring your OfficeKit 1.0 notes across

To bring your 1.0 notes across, copy the contents of `Documents\OfficeKit\Notes\` (including `.trash`) into `Documents\OfficeKit2\data\notes\files\`.

Open Notes and they are all there. (1.0 remembered pinned notes in `notes-meta.json`; pin them again here.)

If you moved the data folder in Settings, use that folder instead of `Documents\OfficeKit2`.


## 📄 OfficeKit2/modules/reminders/README.md

## Reminders & Timers

Reminders and countdown timers that go off **on time even when OfficeKit is in the background** (closed to the tray, or this tool not open). OfficeKit itself keeps the clock; this module only decides what to remind you about.

### What you can do
- **Say it in plain English:** `in 20m check booking`, `3pm call Ahmad`, `tomorrow 9am send report`, `fri 10am team lunch`, `25/11 2pm invoice` (dates are day/month). A live preview shows what was understood, for example “Friday 28 Nov, 10:00 AM”.
- **Repeat** daily, on weekdays, weekly, monthly or yearly.
- **Alerts** have **Done**, **Snooze 10 min** and **Snooze 1 hour** buttons. If the PC was off or asleep, you get one alert, “You missed 3 reminders”, with the list.
- **Lists:** Upcoming, Repeating and Done (with “Clear done”).
- **Timers and stopwatches:** presets, a custom time, pause and resume, +1 and +5 minutes, reset. Timers keep running when the window is hidden; the alert says “Timer done: <label>”.

### Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+R` (anywhere) | Quick reminder pop-up. `Enter` saves, `Esc` closes. Change it in Settings → Hotkeys. |
| Quick Search | `r 3pm call Ahmad` saves a reminder; `t 10` or `t 10 tea` starts a 10-minute timer. Your upcoming reminders also show up in Quick Search. |

### Your data
`reminders.json` in this module's folder (`data\reminders\files\`): plain text you can read and back up. The schedule itself is kept by OfficeKit in `data\reminders\.core\`.

### Permissions
- **Show reminders and alerts at times it sets** (`schedule`): needed to go off in the background.
- **Add its own items to Quick Search** (`search`).


## 📄 OfficeKit2/modules/todo/README.md

## To-do

A simple task list that stays out of your way.

### What you can do
- **Add a task in plain English:** `send report fri`, `call Sam tomorrow 3pm`, `pay rent 1/12` (dates are day/month). What was understood is shown before you save. Put a `!` at either end to make it important (★).
- **Views:** **Today** (overdue, due today and starred), **Upcoming** (by date), **All**, and **Done**.
- **Tick it done** (or press `Space`). You can undo straight away. Done tasks can be cleared (also undoable).
- **Reorder** by dragging, or with `Alt`+`↑` / `Alt`+`↓`. `Enter` edits the task, `S` toggles the star, `Delete` asks before deleting and can be undone for 10 seconds.
- **Remind me:** a task with a due **time** can show an alert at that time (with **Done** and **Snooze**), even when OfficeKit is in the background. Pressing **Done** on the alert ticks the task.
- A number next to **To-do** in the sidebar shows how many tasks are due today or overdue.

### Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+D` (anywhere) | Quick add pop-up. `Enter` adds, `Esc` closes. Change it in Settings → Hotkeys. |
| Quick Search | `td send report fri` adds a task without opening any window. Open tasks also show up in Quick Search. |

### Your data
`todo.json` in this module's folder (`data\todo\files\`): plain text you can read and back up.

### Permissions
- **Show reminders and alerts at times it sets** (`schedule`): only used for tasks where you switch on “Remind me”.
- **Add its own items to Quick Search** (`search`).


## 📄 OfficeKit2/modules/templates/README.md

## Templates

Reply templates with blanks. Pick one, fill in the blanks, and it is copied to the clipboard ready to paste into an email.

### What you can do
- **Write templates** with blanks in curly brackets: `{name}`, `{company}`, `{date}`, `{time}`, `{tomorrow}`, or any field of your own such as `{order no}`. `{date}`, `{time}` and `{tomorrow}` fill themselves in.
- **Pick and copy:** press `Ctrl+Alt+T` anywhere, type to search, press `Enter`, fill in the blanks, press `Enter` again. It is copied **with formatting and as plain text**, so pasting into Outlook keeps line breaks and the font.
- **Names from Contacts:** if the Contacts tool is installed and you allowed it, `{name}` and `{company}` suggest people from it, and choosing a known name fills in the company. Without Contacts everything still works with plain text boxes.
- **Search** by title, category, shortcut keyword or the text itself. Type a template's keyword exactly and it comes first.
- **Quick Search** lists your templates; choosing one opens its fill form in the pop-up.
- **Settings** (Settings → Modules → Templates): the date format (for example `DD/MM/YYYY`) and whether to copy with formatting.

### Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+T` (anywhere) | Template picker pop-up. `↑` `↓` choose, `Enter` uses it, `Tab` next blank, `Enter` copies, `Esc` goes back or closes. Change it in Settings → Hotkeys. |
| On the Templates page | `N` new template, `Ctrl+S` save. |

### Your data
`templates.json` in this module's folder (`data\templates\files\`): plain text you can read and back up.

### Permissions
- **Read and copy text on your clipboard** (`clipboard`): to copy the filled-in text.
- **Add its own items to Quick Search** (`search`).
- **Read names, companies and emails from Contacts** (`uses: contacts/people`): it is only for the suggestions, and the form works fine without Contacts.


## 📄 OfficeKit2/modules/contacts/README.md

## Contacts

Your people, with instant search across every field.

### What you can do
- **Keep contacts** with name, company, department, job title, relationship, phone, email and a remark.
- **Search instantly:** type any part of any field. The list also filters by relationship and company.
- **One-click copy** of the email, the phone number, or “name, title, company”, and **start an email** in your email app.
- **CSV:** import from a CSV file (duplicates with the same email, or the same name when there is no email, are skipped, and you are told how many), export to CSV, and save a blank CSV template to fill in with Excel.
- **Quick Search** lists your contacts; choosing one opens it here.
- **Templates:** if the Templates tool is installed and you allowed it, it can suggest your contacts' names and companies when you fill in a reply. It only ever gets name, company and email.

### Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+C` (anywhere) | Quick find pop-up. Type a name, `↑` `↓` choose, **`Enter`** copies the email, **`Ctrl+P`** copies the phone, **`Ctrl+Enter`** starts an email, `Esc` closes. Change it in Settings → Hotkeys. |
| On the Contacts page | `N` new contact, `Ctrl+S` save. |

### Your data
`contacts.json` in this module's folder (`data\contacts\files\`): plain text you can read and back up. The list offered to Templates is kept by OfficeKit in `data\contacts\.core\`.

### Permissions
- **Read and copy text on your clipboard** (`clipboard`).
- **Add its own items to Quick Search** (`search`).
- **Start an email in your email app** (`email`).
- **Ask you to choose files, then read the ones you choose** (`files:pick`) and **Ask you where to save a file** (`files:save`): for CSV import and export only.


## 📄 OfficeKit2/modules/images/README.md

## Images

Convert pictures, resize them, or turn them black and white. Everything happens on this computer.

### What you can do
- **Convert:** PNG, JPG, WebP, BMP, GIF and **HEIC** (iPhone photos) to JPG, PNG or WebP. Resize by percentage, to fit inside a size, or to an exact size. Remove camera and location info (or keep it when a JPG stays a JPG). Before and after sizes for every picture and a total.
- **Black & white:** colour to pure black and white. *Auto* finds the best cutoff for each picture (Otsu's method), or move the slider to set your own for the batch (and give single pictures their own). Invert, dither (halftone, good for printing), zoom and pan the preview. Save as PNG, JPG, WebP or BMP (8-bit grey or true 1-bit).
- **Batches:** add many pictures at once, or drop a whole folder on the page. Progress bar and a Stop button.

### Where the results go
Pick **Save to → Choose…** once; every picture goes into that folder with `_converted` (or `_bw`) added to its name. **Nothing is ever overwritten**: a clash becomes `name (2).jpg`. Your originals are never changed. (A module can't see where your files are, so "next to the original" isn't possible; the folder you choose is remembered until you close the tool.)

### Permissions
- **Ask you to choose files, then read the ones you choose** (`files:pick`): the pictures you add.
- **Ask you where to save files (or which folder to save them in), then save them there** (`files:save`): the results.

Nothing else. It has no internet access.

### Building
`npm install`, then `npm run build` (writes `OfficeKit2/modules/images/`), `npm test` for the tests.


## 📄 OfficeKit2/modules/pdf/README.md

## PDF tools

Everything happens on this computer. Your original files are never changed.

### What you can do
- **Merge:** combine PDFs in the order you set (drag the rows or use the arrows).
- **Organise pages:** page thumbnails; drag to reorder, rotate, remove, then save as a new PDF.
- **Split / extract:** pages `1-3, 5, 8-10` into one PDF, one PDF per range, a new PDF every N pages, or one per page.
- **Pictures to PDF:** JPG, PNG, WebP, BMP, GIF and HEIC to one PDF. A4, Letter or the picture's own size; portrait, landscape or matched; margin. Phone photos are turned the right way up.
- **PDF to pictures:** PNG or JPG, 72 to 600 DPI, all pages or the ones you name.
- **PDF to Excel:** a spreadsheet from the text of a PDF (one sheet per page, or everything on one). Scanned PDFs have no text, and you are told so.
- **Reduce size:** makes a smaller copy by turning each page into a picture. It says so before you start, and saves nothing if the copy wouldn't be smaller.

You can also drop PDFs (or pictures, or a folder of pictures) anywhere on the page: they go to the tool that fits.

### Where the results go
One result (merge, edit, extract, pictures to PDF, Excel, reduce): the Windows **Save as** window opens. Many results (split into several files, PDF to pictures): you choose a folder once and they all go in it. **Nothing is overwritten**: a clash becomes `name (2).pdf`.

### Permissions
- **Ask you to choose files, then read the ones you choose** (`files:pick`).
- **Ask you where to save files (or which folder to save them in), then save them there** (`files:save`).

It has no internet access: pdf.js's fonts and data are inside this module's folder.

### Building
`npm install`, then `npm run build` (copies pdf.js's data, writes `OfficeKit2/modules/pdf/`), `npm test` for the tests.
