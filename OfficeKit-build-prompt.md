
# Build prompt: OfficeKit — a lightweight offline desktop toolkit for Windows

You are building a complete, production-ready Windows desktop app called **OfficeKit** (working name). It is a personal "Swiss Army knife" for an office worker. Build the whole thing — every feature below must be fully working. No placeholder screens, no "TODO: implement", no mock data left behind.

Before writing code, read this whole document, then give me a short plan (folder structure, modules, order of work). After I approve, build module by module and verify each one runs before moving on.

---

## 1. Hard requirements (non-negotiable)

1. **Runs fully offline, no server.** No backend server, no localhost server, no cloud, no network requests of any kind (no CDNs, no analytics, no telemetry, no auto-updater, no web fonts). Every library, font, icon and worker file (e.g. pdf.js worker, HEIC decoder WASM) is bundled locally. Set a strict Content Security Policy that blocks outbound connections.
2. **No admin rights needed.** It must run on a locked-down company laptop as a normal user. Produce:
   - a **portable .exe** that runs directly (no install), and
   - an optional **per-user NSIS installer** (`installMode: "currentUser"`), never per-machine.
   Never write to Program Files, HKLM, or anything requiring elevation. "Start with Windows" must use the per-user mechanism only.
3. **Light.** Targets: exe under ~15 MB, cold start under 1 second, idle RAM as low as possible (aim < 80 MB total including WebView2). Lazy-load heavy modules (pdf.js, HEIC decoder) only when their tool is opened. No heavy UI frameworks (no MUI, Ant, Bootstrap). Keep dependencies minimal and justify each one.
4. **All data stored locally as plain, human-readable files** (JSON / Markdown) in a data folder the user can see and back up.
5. **Windows 10/11 x64** is the only target.

## 2. Tech stack

- **Tauri v2** (Rust backend + system WebView2 — already present on Windows 10/11).
- Frontend: **Svelte 5 + TypeScript + Vite**, plain CSS (CSS variables for theming). Icons: `lucide-svelte` (tree-shaken).
- Tauri plugins as needed: `global-shortcut`, `fs`, `dialog`, `clipboard-manager`, `opener`, `single-instance`, `autostart`, `window-state`. Use only what's needed.
- Background timing (reminders, timers) runs in **Rust**, not in the webview, so it stays accurate when the window is hidden.

If you think a different choice is clearly better for size/speed, propose it in the plan with reasons — don't switch silently.

## 3. App behaviour (global)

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

## 4. Design rules

- **Straightforward and easy to use.** A non-technical person should understand every screen without instructions.
- **Minimal clicks for anything time-sensitive.** The most common action on every screen is reachable with one click or one keystroke. Type-to-search everywhere. `Enter` does the obvious action, `Esc` closes/cancels.
- Layout: narrow **icon sidebar** on the left (with labels on hover) → Home, PDF, Images, Notes, Templates, Contacts, Reminders & Timers, Files, Settings. `Ctrl+1…9` jumps to each.
- **Home** screen = today at a glance: upcoming reminders, running timers, pinned notes, pinned folders, and a search box.
- Drag-and-drop files onto the window, on the PDF and Images tools, and onto the sidebar icons (drop a PDF on the PDF icon → opens it in the PDF tool).
- Clean, calm, modern look: generous spacing, one accent colour, readable font size (≥14px), clear empty states that say what to do ("No contacts yet — press N to add one, or import a CSV").
- Every destructive action is undoable or confirmed. Toast messages for success/errors, in plain English.

## 5. Features

### 5.1 Quick Search palette (`Ctrl+Alt+Space`)
- One box that searches **contacts, templates, notes, pinned folders, files in pinned folders, and commands** ("new reminder", "timer 10", "merge PDFs"…). Fuzzy matching, results grouped by type, keyboard navigation.
- `Enter` = default action (contact → copy email; template → fill & copy; note → open; file → open; folder → open in Explorer). Show secondary actions with hints (e.g. `Ctrl+Enter` copy phone, `Shift+Enter` reveal in Explorer).
- Typed shortcuts: `t 10` → start a 10-minute timer; `r 3pm call Ahmad` → create a reminder.

### 5.2 PDF tools
All processing local (pdf-lib for editing, pdf.js for rendering — lazy-loaded).
- **Merge** multiple PDFs (drag to reorder files).
- **Page organiser:** thumbnail grid of pages — drag to reorder, rotate, delete, then save.
- **Split / extract:** by page ranges (`1-3, 5, 8-10`), every N pages, or one file per page.
- **Images → PDF** (JPG/PNG/WebP/HEIC), page size A4/Letter/fit-to-image, portrait/landscape, margins.
- **PDF → images** (PNG/JPG, chosen DPI), per page or selected pages.
- **Reduce size (basic):** re-render pages as compressed images, with a clear warning that text will no longer be selectable.
- Output: default to the same folder as the source with a suffix (e.g. `report_merged.pdf`), never overwrite without asking. After saving: buttons to **Open** and **Show in folder**.

### 5.3 Image converter
- Input: PNG, JPG, WebP, BMP, GIF (first frame), **HEIC/HEIF** (lazy-loaded decoder).
- Output: PNG, JPG, WebP with quality slider; resize by percentage, max width/height, or exact size (lock aspect ratio); optional strip metadata.
- **Batch:** drop many files or a whole folder; show progress; process in a Web Worker / OffscreenCanvas (or Rust) so the UI never freezes.
- Show before/after file size. Output next to originals with suffix, or to a chosen folder. Remember last-used settings.

### 5.4 Quick Notes
- `Ctrl+Alt+N` opens a small capture window: just a text box, cursor ready. Type and press `Esc` or `Ctrl+Enter` → saved and hidden. Nothing else to click.
- Each note is a **Markdown file** in `Notes\` (filename = timestamp + first words). First line becomes the title.
- Notes screen: list (newest first) + instant full-text search + editor with autosave. Pin notes, delete (to an in-app trash, restorable), simple Markdown preview toggle.
- "Append to today's note" option in the capture window (`Tab` to toggle) for running logs.

### 5.5 Reply templates
- Templates have: title, category, body, optional shortcut keyword.
- Placeholders: `{name}`, `{company}`, `{date}`, `{time}`, `{tomorrow}`, any custom `{field}`. `{date}`/`{time}`/`{tomorrow}` auto-fill (format configurable, default `16 Nov 2026`).
- `Ctrl+Alt+T` → type to search → `Enter`. If it has blanks, show a tiny inline form (Tab between fields; `{name}`/`{company}` can autocomplete from Contacts) → `Enter` copies the final text to the clipboard and the window hides. Toast: "Copied — paste with Ctrl+V".
- Copy as plain text (and optionally rich text, for Outlook). Track "last used" and sort by most used.
- Template manager screen: create, edit, duplicate, categorise, import/export JSON.

### 5.6 Contacts
- Fields: **name, company, department, job title, relationship, phone, email, remark** (multi-line). Relationship is a dropdown with editable options, default: Boss, Co-worker, Direct report, Client, Vendor, Partner, Other.
- **Instant search across all fields** (including remark) as you type. Filter chips for relationship and company.
- One-click actions on each contact: copy email, copy phone, copy "name — title, company", open email (`mailto:`).
- Add/edit in a simple side panel; `N` = new contact.
- **Import / export CSV** (with a downloadable template header) so contacts can be bulk-entered from Excel. Detect duplicates on import.

### 5.7 Reminders
- Quick add (`Ctrl+Alt+R` or the Reminders screen): one line of text, parsed in plain English, with a live preview of the understood time before saving:
  - `in 20m check booking`, `in 2h …`, `3pm call Ahmad`, `15:30 …`, `tomorrow 9am send report`, `fri 10am …`, `25/11 2pm …` (day/month order).
  - If no time is found, ask with a small time picker.
- Repeat options: none, daily, weekdays, weekly, monthly.
- When due: show a small **always-on-top pop-up** (bottom-right) with the text and buttons **Done**, **Snooze 5m / 15m / 1h**, plus a gentle sound (toggleable). Also a Windows notification if available.
- If the PC was asleep/app closed, show missed reminders on next launch.
- List view: Today / Upcoming / Done, edit and delete.
- Write unit tests for the date/time parser covering the examples above and edge cases (past times roll to tomorrow, 12am/12pm, etc.).

### 5.8 Timers
- Preset buttons: 5, 10, 15, 25, 30, 60 min + custom; optional label. Stopwatch too.
- Multiple timers can run at once; shown on Home, in the Timers screen, and in the tray tooltip.
- Pause/resume/reset. On finish: same pop-up + sound as reminders, with "+5 min" button.
- Timers run in Rust and survive the window being hidden.

### 5.9 File management
- **Pinned folders:** add frequently used folders (including OneDrive/SharePoint-synced folders). One click opens in Explorer.
- **Quick find:** search file names across pinned folders (indexed in Rust in the background, refreshed on demand and every few minutes; skip huge/system folders). `Enter` opens, `Shift+Enter` reveals in Explorer.
- **Recent files:** most recently modified files across pinned folders.
- **Tidy a folder** (e.g. Downloads): sort files into subfolders by type (Documents, PDFs, Images, Spreadsheets, Archives, Others) or by month — always show a **preview** first, then apply, with **one-click Undo**.
- **Bulk rename** with live preview: find/replace, prefix/suffix, numbering, add date, change case. Undo supported.
- The app **never permanently deletes** user files. If deletion is ever offered, it goes to the Recycle Bin.

### 5.10 Settings
Data folder, theme, hotkeys, start with Windows, close-to-tray, sound on/off, date format, default output folders, backup now / restore from backup, open data folder.

## 6. Quality & delivery

- Clean, modular code: one folder per feature on both frontend and Rust side; shared storage layer.
- Rust: handle all errors (no `unwrap()` on user-facing paths); file operations never block the UI.
- Tests: reminder parser, template placeholder engine, rename/tidy preview logic, CSV import.
- Run `cargo clippy`, `cargo test`, `npm run check`, `npm run build` and fix everything before calling it done.
- Provide a **GitHub Actions workflow** (`windows-latest`) that builds the portable exe and the per-user installer on every push to `main` and on version tags, uploading them as artifacts/releases — so the app can be built without installing Rust/Visual Studio Build Tools locally.
- **README.md**: what the app does, hotkeys, where data is stored, how to build locally (`npm install`, `npm run tauri dev`, `npm run tauri build`), and how to get the exe from GitHub Actions.
- At the end, report: final exe size, measured idle RAM if possible, list of dependencies and why each is needed, and anything that couldn't be done exactly as specified.
