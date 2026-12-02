# OfficeKit 2.0 — Phase 0: the spike (quick test)

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

## Goal

Find out whether the planned OfficeKit 2.0 design is **fast, light and safe enough on a real Windows laptop**, before anything is built on it. The answer is a set of measurements plus a keep-or-change recommendation.

## Background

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

## What to build

Create a new Tauri v2 app at `OfficeKit2/spike/`, using Svelte 5 + TypeScript for the shell UI, like 1.0. Copy 1.0's release profile in `Cargo.toml` (`opt-level = "s"`, `lto`, `strip`, etc.) so sizes are comparable.

### 1. Module loading
- Rust command `modules_scan` reads every `modules/*/module.json`, parses it, and returns the list plus how long the scan took in milliseconds. During dev, `modules/` sits next to the project; in a release build, it sits next to the exe.
- Minimal manifest fields: `id`, `name`, `version`, `entry`, `permissions` (string array), and `hotkey` (optional).
- The shell window shows a sidebar built **only** from the scan result, with no hard-coded module names.

### 2. Serving module files
- Register a custom URI scheme (`okmod`) that serves files from `modules/<id>/`. Every response carries the header `Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:`. That means no network and no `connect-src`.
- Refuse any path that escapes the module's folder (for example `..`).

### 3. Sandboxed frames
- Clicking a sidebar entry creates `<iframe sandbox="allow-scripts">` pointing at that module's entry page through the `okmod` scheme. Do **not** add `allow-same-origin`.
- Create the frame lazily, on the first click. Keep it hidden (not destroyed) when switching away. Destroy it after **30 seconds** unused, so we can test idle unloading (real value later: about 10 minutes).

### 4. The message bridge (the SDK)
- Write a tiny `sdk.js` that modules load. It wraps `postMessage` into promises: `ok.call(method, args)`.
- The shell keeps a map from each iframe's `contentWindow` to its module id. Ignore messages from unknown windows, and never trust a module id the module claims about itself.
- Before forwarding a request to Rust, the shell checks it against the module's manifest `permissions`.
- Implement two methods:
  - `ping`: needs no permission. Returns the time, for round-trip measurement.
  - `storage.get` / `storage.set`: needs no permission. Rust reads and writes `data/<module-id>/store.json` atomically (write a temp file, then rename, like 1.0's `storage.rs`).
- Add one method that **needs** a permission, `clipboard.write` (permission `"clipboard"`), so we can see both a refusal and an approval.

### 5. Test modules (in `OfficeKit2/spike/modules/`)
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

### 6. Hotkey and pop-up
- Register each manifest's `hotkey` with `tauri-plugin-global-shortcut`.
- Create a small pop-up window **hidden at startup**. On the hotkey, show it with the module's pop-up view (it can be the same page) and log the time from key press to visible.

## What to measure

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

## What to hand back

1. Write `OfficeKit2/spike/RESULTS.md`, containing:
   - the table above with the real numbers
   - PASS/FAIL for each check
   - anything surprising
   - your one-paragraph recommendation: keep the sandboxed-iframe design, or what to change
2. Commit on a new branch called `v2-spike` and push it.
3. Give Ivan a summary of three or four sentences: is the design feasible, and what (if anything) should change before Phase 1. Phase 1 is building the real core shell.

## Out of scope

Real tools, nice design, settings screens, Quick Search, installing `.okmod` files, signing. All of that comes in later phases.
