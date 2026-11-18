# OfficeKit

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

## Hotkeys (global, rebindable in Settings)

| Keys | Action |
|---|---|
| `Ctrl+Alt+Space` | Quick Search |
| `Ctrl+Alt+N` | Quick Note |
| `Ctrl+Alt+T` | Reply templates |
| `Ctrl+Alt+R` | Quick Reminder |

Inside the app: `Ctrl+1 … Ctrl+9` jump to Home, PDF, Images, Notes, Templates, Contacts, Reminders & Timers, Files and Settings. `N` creates a new item on Notes / Templates / Contacts. `Enter` does the obvious thing, `Esc` closes.

If another program already owns a hotkey, OfficeKit tells you in plain English and keeps running; pick another one in Settings.

## Where your data lives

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

## No admin rights

OfficeKit runs as a normal user. The installer is **per‑user** (`installMode: currentUser`) and never touches Program Files or HKLM. "Start with Windows" uses the per‑user `HKCU\…\Run` key.

## Build it yourself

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

## Get the exe without installing anything (GitHub Actions)

Push to `main` (or push a tag such as `v0.1.0`). The **Build OfficeKit** workflow runs on `windows-latest`, runs every check, builds both files and uploads them as the **OfficeKit-windows-x64** artifact (Actions → the run → Artifacts). Tags starting with `v` also publish them on the repository's Releases page.

## Project layout

```
src/                       Svelte 5 + TypeScript front end
  lib/                     pure, unit-tested logic (reminder parser, template engine, CSV, rename/tidy preview, PDF ranges …)
  features/<tool>/         one folder per feature (pdf/, files/, popups/ …)
  windows/                 main window, shared pop-up, reminder pop-up
src-tauri/src/             Rust: storage.rs, sched.rs (reminders + timers), files.rs, windows.rs, hotkeys.rs
```

## Dependencies and why

**Rust crates:** `tauri` (app shell + system WebView2), plugins `global-shortcut`, `dialog`, `clipboard-manager`, `opener`, `single-instance`, `autostart`, `notification` (Windows toast when a reminder fires); `serde`/`serde_json` (data files), `chrono` (calendar maths for repeating reminders), `walkdir` (file index).
**JavaScript:** `@tauri-apps/api` + `@tauri-apps/plugin-dialog` (IPC and file pickers), `lucide-svelte` (icons, tree‑shaken), `pdf-lib` (PDF editing), `pdfjs-dist` (PDF rendering, lazy), `libheif-js` (HEIC decoding, lazy), `svelte`/`vite`/`typescript`/`vitest` (build and tests).
