# OfficeKit

A small, fast, **fully offline** Windows toolkit for everyday office work. It lives in the system tray and is built as a tiny core plus **modules** (tools) that each run in their own sealed window with only the permissions you approve.

![Home](OfficeKit2/docs/screenshots/home-dark.png)

## Included modules

| Module | What it does |
|---|---|
| Notes | Quick capture to Markdown files; search, pin, trash |
| To-do | Lists and quick add |
| Reminders & Timers | Plain-English input, repeats, snooze; fire while the window is hidden |
| Templates | Reply templates with `{name}`, `{date}` and your own fields |
| Contacts | Instant search, CSV import/export |
| PDF tools | Merge, organise, split, pictures ↔ PDF, PDF → Excel, reduce size |
| Images | Convert (incl. HEIC), resize, black & white |

No server, no network access, no telemetry, no updater. A strict Content-Security-Policy blocks outbound connections.

## Repository layout

| Path | Contents |
|---|---|
| `OfficeKit2/core/` | The app: Tauri 2 (Rust) + Svelte 5 + TypeScript, and the module SDK |
| `OfficeKit2/modules-src/` | Source for the built-in modules (Svelte + Vite) and `_shared` code |
| `OfficeKit2/modules/` | Built output of those modules (committed so they work without a build) |
| `OfficeKit2/templates/` | Starter templates for a new module |
| `OfficeKit2/tools/okpack/` | Module checker / packer |
| `OfficeKit2/docs/` | Module API and API-change notes |
| `OfficeKit2/build-your-own-module.md` | Single-file guide for writing a module (also usable by an AI agent) |
| `OfficeKit/` | OfficeKit 1.0 (legacy, kept for reference) |

## Build from source

Requirements: Windows 10/11, [Node.js](https://nodejs.org) 20+, [Rust](https://rustup.rs) (stable), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (WebView2, MSVC build tools).

```powershell
cd OfficeKit2\core
npm install
npm run tauri dev        # run in development
npm run tauri build      # release build
cd src-tauri; cargo test --lib
```

Rebuild a module (example: notes):

```powershell
cd OfficeKit2\modules-src\notes
npm install
npm run build            # see the module's package.json for exact scripts
npm test
```

## Write your own module

Read [`OfficeKit2/build-your-own-module.md`](OfficeKit2/build-your-own-module.md) and [`OfficeKit2/docs/module-api.md`](OfficeKit2/docs/module-api.md). A module is a folder of plain web files plus a `module.json`.

## Contributing & security

See [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). Bundled third-party components keep their own licenses — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
