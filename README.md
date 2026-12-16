# OfficeKit

A small, fast, **fully offline** Windows toolkit for everyday office work. It lives in the system tray and always can be called with shortcuts of your choice and is built as a tiny core plus **modules** (tools) that each run in their own sealed window with only the permissions you approve. You can now build a swiss army knife that suits you the best.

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

## Get started (no coding needed)

OfficeKit runs on Windows 10 and 11. It needs no installer and no admin rights.

1. **Download.** On this page press the green **Code** button, then **Download ZIP**, and unzip it.
2. **Put the program somewhere handy.** Copy `OfficeKit2\release\OfficeKit2.exe` to any folder you like (for example `Documents\OfficeKit`).
3. **Run it.** The program isn't code-signed, so the first time Windows may show "Windows protected your PC". Press **More info**, then **Run anyway**. OfficeKit opens and puts an icon in the system tray.
4. **Add the tools you want.** OfficeKit starts empty, like a new phone with no apps. In OfficeKit go to **Settings → Modules → Open modules folder**. Copy the tool folders you want from the unzipped `OfficeKit2\modules\` (for example `notes`, `todo`, `pdf`) into that folder.
5. **Turn them on.** Back in **Settings → Modules**, press **Reload modules**, then **Turn on** next to each tool. OfficeKit shows what the tool is asking to do. Press **Allow**.

Press `Ctrl+Alt+Space` from anywhere to open Quick Search.

**Where your data lives:** `Documents\OfficeKit2\` (you can move it in Settings). For a **portable** setup, for example on a USB stick, create an empty folder named `OfficeKit2-data` next to `OfficeKit2.exe`; everything is then kept there instead.

To check that your download is the genuine file, compare its SHA-256 with [`OfficeKit2.exe.sha256`](OfficeKit2/release/OfficeKit2.exe.sha256) (in PowerShell: `Get-FileHash OfficeKit2.exe`).

## Make your own tool with AI (no coding needed)

[`OfficeKit2/build-your-own-module.md`](OfficeKit2/build-your-own-module.md) is a single file that teaches an AI coding agent (Claude, ChatGPT, Copilot, Cursor…) everything it needs to build an OfficeKit tool.

1. Give the agent that whole file, and say in a sentence or two what you want. For example: *"Using this guide, build me an OfficeKit module that counts words in text I paste."*
2. Put the folder it gives you into your modules folder, then **Reload modules → Turn on → Allow** as above.
3. If the tool shows as **Broken**, paste the reason back to the agent so it can fix it.

Every tool runs in its own sealed window, has no internet access, and can only do what you allowed, so a home-made tool can't harm OfficeKit or your other tools.

## Repository layout

| Path | Contents |
|---|---|
| `OfficeKit2/core/` | The app: Tauri 2 (Rust) + Svelte 5 + TypeScript, and the module SDK |
| `OfficeKit2/modules-src/` | Source for the built-in modules (Svelte + Vite) and `_shared` code |
| `OfficeKit2/modules/` | Built output of those modules (committed so they work without a build) |
| `OfficeKit2/release/` | The ready-to-run `OfficeKit2.exe` and its SHA-256 checksum |
| `OfficeKit2/templates/` | Starter templates for a new module |
| `OfficeKit2/tools/okpack/` | Module checker / packer |
| `OfficeKit2/docs/` | Module API and API-change notes |
| `OfficeKit2/build-your-own-module.md` | Single-file guide for writing a module (also usable by an AI agent) |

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

## Write your own module (for developers)

A module is a folder of plain web files plus a `module.json`. Start from [`OfficeKit2/templates/module-basic`](OfficeKit2/templates/module-basic) (plain JavaScript, no build step) or [`OfficeKit2/templates/module-svelte`](OfficeKit2/templates/module-svelte) (Svelte + TypeScript). The full reference is [`OfficeKit2/docs/module-api.md`](OfficeKit2/docs/module-api.md); every API change and its reason is in [`OfficeKit2/docs/api-changes.md`](OfficeKit2/docs/api-changes.md).

Check a module folder with the same rules OfficeKit uses:

```powershell
OfficeKit2.exe --check-module C:\path\to\my-tool
```

## Contributing & security

See [CONTRIBUTING.md](CONTRIBUTING.md). Please be kind and constructive in issues and pull requests.

Found a security problem, such as a way for a module to get around its permissions? Please don't post the details in a public issue. Use **Security → Report a vulnerability** on this repository instead.

## License

[MIT](LICENSE). Bundled third-party components keep their own licenses — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
