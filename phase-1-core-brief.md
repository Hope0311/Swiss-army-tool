# OfficeKit 2.0 — Phase 1: build the core

This file is self-contained: everything you need is here. Start by giving a short plan, then build it.

The owner, Ivan, is not technical. Keep your updates to him short and in plain English.

## Goal

Build the real OfficeKit 2.0 **core**: the app that every tool (module) plugs into. When this phase is done, a new tool can add a page, a Quick Search command, a global hotkey, a pop-up and settings just by being dropped into the modules folder, **with zero changes to the core**.

This phase builds no real tools. Tools are ported in Phase 2 and later.

## Background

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

## Step 1 (gate): prove the new module host before building on it

Replace iframes with **one Tauri child webview per open module**. This needs Tauri's `unstable` feature, using `Window::add_child`. Give each webview the label `mod-<id>`. Verify the following with small throwaway modules **before** building anything else:

1. **Freeze is contained.** A frozen module doesn't freeze other modules, and closing its webview stops it. Check Task Manager for a separate renderer process per module webview.
2. **Memory.** Note the cost per open module webview, expected about 15-20 MB.
3. **No Tauri access except the one door.** A module webview must not be able to call any core command except `module_call` (see Step 3). Enforce this two ways:
   - Restrict app commands with capabilities: declare app commands in `build.rs` with `tauri_build::AppManifest::commands`, so they need explicit grants. Grant everything to `main` and `popup` only. Grant `module_call` only to webviews matching `mod-*`.
   - In every core command, reject callers whose webview label starts with `mod-`.

   Confirm that capabilities apply to content served from the custom `okmod` scheme. If they don't, find the right setting (for example `remote.urls`) and document it.
4. **Navigation is locked.** A module webview can't navigate away from its own `okmod` origin, can't open new windows, and can't download files. Use `on_navigation` and related hooks.

**Fallback if child webviews fail any of 1-4:** keep iframes and add a watchdog plus a "Restart tools" action that tears down and recreates the module renderer (reload all module frames) in about 1 second. Write down which path you took and why.

## Step 2: manifest and module loading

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

## Step 3: the SDK and the single door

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

## Step 4: the core interface (Svelte 5, light and dark theme)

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

## Step 5: test modules and the module kit (in `OfficeKit2/modules/`)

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

## Step 6: tests and measurements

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

## Hand back

1. Put the code in `OfficeKit2/core/`, with modules, template and docs as above. Commit on a branch `v2-core`, created from `v2-spike`, and push it.
2. Write `OfficeKit2/core/RESULTS-phase1.md` with:
   - which module host you used (child webviews or the fallback) and why
   - the measurement table with real numbers
   - the `nosy` results
   - anything surprising
   - anything Phase 2 needs to know
3. Give Ivan a summary of three or four sentences in plain English.

## Out of scope for Phase 1

Porting real tools (Notes, Images, PDF, ...), the scheduler and file-index services, `.okmod` install files, signing, update and rollback, and polished visual design. These come in later phases.
