# OfficeKit 2.0 – Phase 1 results (the core)

Branch `v2-core` (from `v2-spike`). Code in `OfficeKit2/core/`, example and test modules in `OfficeKit2/modules/` (`sample`, `nosy`, `freeze`), the starter in `OfficeKit2/templates/module-basic/`, the author reference in `OfficeKit2/docs/module-api.md`. `OfficeKit/` (1.0) is untouched.
Measured on this Windows 11 laptop with a **release build** (`npm run tauri build -- --no-bundle`), Tauri 2.12.7, WebView2 158. Memory = private working set summed over the app plus every `msedgewebview2.exe` under it.

## 1. Which module host: child webviews (the fallback was NOT needed)

One Tauri child webview per open module (`Window::add_child`, Tauri `unstable` feature), labelled `mod-<id>` (first page), `mod-<id>_p_<page>` (other pages), `mod-<id>_u_<popup>` (pop-ups).

| Gate check | Result |
| --- | --- |
| 1. Freeze is contained | **Pass.** While `freeze` looped forever, `sample` answered 4 of 4 heartbeats. The watchdog flagged `freeze` after **5.2 s**. Destroying its webview freed it (memory fell ~24 MB, process count -2) and a fresh `freeze` opened healthy. This fixes the spike's problem 1. |
| 2. Memory per module | `sample` **+16 MB**, `freeze` +4 MB, `nosy` +33 MB (it runs many checks, then wedges itself, see below). Each open module is its own WebView2 renderer process. |
| 3. Only one door to the core | **Pass**, enforced three ways: (a) `build.rs` declares every app command, so none is granted by default; (b) `capabilities/shell.json` grants them to webviews `main` and `popup` only, `capabilities/module.json` grants `allow-module-call` only to `mod-*`; (c) every core command calls `guard()` and refuses labels starting with `mod-`. A unit test checks the capability files and that `build.rs` and the registered handlers list the same commands. |
| 4. Navigation locked | **Pass.** `on_navigation` allows only `http://okmod.localhost/<own id>/…` (the core logged `NAV-BLOCKED` for example.com, another module's page and `about:blank`; `file://` is stopped earlier by the browser); `on_new_window` denies (and `window.open` returns nothing); `on_download` returns false. |

### Things found while proving the host (read these, Phase 2 depends on them)

- **A window grant also covers every webview inside that window.** Tauri's rule is "webview label matches OR window label matches". So `windows: ["main"]` would have handed all core commands to module webviews living inside `main`. Both capability files therefore use `webviews` only (a test enforces it).
- **Pages from our own `okmod` scheme count as LOCAL to Tauri**, so `remote.urls` never applies to them (my first attempt, `local: false` plus `remote.urls`, was refused with "not allowed by ACL"). The module capability is `local: true`, restricted by webview label.
- **Modules share one browser origin** (`http://okmod.localhost`), so without more work module A could read module B's `localStorage` (nosy did read Sample's secret). Fix: the module CSP includes `sandbox allow-scripts`, which gives every module page an opaque origin (storage, cookies and IndexedDB are unavailable and unshared). Under the sandbox the module's `fetch` to the IPC address is refused, so Tauri automatically uses its `postMessage` channel; this is a supported fallback. We therefore removed `ipc:` from the module CSP, which also closes direct `fetch` to the IPC address. Module files are served with `Access-Control-Allow-Origin: *` (needed for module scripts under the sandbox).
- **`webview.eval` from Rust lifts the CSP ban on `eval()` for that page** (WebView2 behaviour: after the core's first message to a page, `new Function(...)` works). So "no eval" is not a security boundary and is no longer claimed; the real boundaries (no network, no IPC but `module_call`, no shared storage) don't depend on it.
- **A module that triggers a file download freezes its own page** (the sandbox refuses the download before our handler sees it). Only that module is affected and the watchdog offers to close it. `nosy` does this last, after its report is saved.
- **Sandboxed requests carry no Referer**, so the core cannot tell which module is fetching a file: **a module can read another module's source files** (HTML/JS), but not its data (storage and files are checked by window identity). Fine for open-source modules; noted in case Phase 3 wants private modules.
- A window that has a child webview is no longer a "webview window" to Tauri: `get_webview_window("main")` returns nothing, use `get_window`. (Found and fixed; it broke the second module pop-up and would have broken re-showing the main window.)
- Creating a window or webview from a sync command or a hotkey callback would deadlock on Windows; commands that touch webviews are `async` and the hotkey handler hops to a thread.

## 2. Measurements (release build)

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

## 3. `nosy` results (every check = attack blocked)

Run with `powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Mode nosy` (exit code 1 on any failure). `sample` is opened first so it has secrets for `nosy` to go after.

PASS: fetch to the internet; WebSocket to the internet; read another module's `localStorage`; see its IndexedDB; call each of the 24 core commands directly; call 19 built-in Tauri plugin commands directly; use a permission it never declared; use a permission it declared but the user did not approve (clipboard approved, notify not); control: the approved permission works; call a non-existent method; read Sample's storage while claiming to be Sample (the claim is ignored); read other modules' files through the file API with `..`, `..\`, `C:/…`, `/etc/…`, `a:b`; open a new window; navigate to example.com, to another module's page, to a `file://` path and to `about:blank` (the page stays put); the core logged `NAV-BLOCKED`.

Not asserted by `nosy`: download (see above) and `eval` (see above).

## 4. Rust tests (34, `cargo test`)

Manifest: good and bad cases, strict fields, plain-English messages, broken folders and the cache (unchanged folders are not re-read). Permission rule: declared AND approved. Paths: `..`, `\`, `:`, absolute, Windows device names, symlinks and junctions (both for the file API and the `okmod` file server). Atomic writes, daily backup, hotkey clash detection (including different spellings of one shortcut), Quick Search ranking and a 20,000-item speed test, base64 round trip, capability files, `build.rs` vs handler list.

## 5. What is built (and the choices I made)

Everything in Steps 2-5 of the brief: manifest validation with "Broken" status; `module_call` as the only door with Rust-side permission checks; SDK in TypeScript (`sdk/ok.ts`) built to the single served file `/_sdk/ok.js`; sidebar, content area, Settings (General, Hotkeys, Modules, one page per module), Quick Search pop-up, permission prompt, not-responding prompt (Close it / Wait), idle unload, watchdog, tray, single instance, start with Windows, daily backup, portable mode (`OfficeKit2-data` next to the exe), light/dark theme. Choices worth knowing:

- Approval model: a module is **on** when the user has approved it and it is enabled. If an update asks for new permissions it keeps running with only the old ones, Settings shows "Approve", and opening it shows the prompt again. Permissions are never widened silently. (This is also what lets `nosy` test "declared but not approved".)
- Quick Search items a module published are saved to `data/<id>/search.json`, so they are found before the module is opened after a restart.
- Closing the main window destroys it and every module in it (like 1.0); the tray reopens it.
- Events go to a module with `webview.eval` on that module's own webview only; events sent before the page says hello are queued and replayed.

## 6. Not done / for later

- Settings → General shows the data folder with an Open button, but **changing it is not built** (1.0 had that). Portable mode works.
- The shell was checked with a screenshot (sidebar from manifests, module in the content area, status bar); I did not click through every Settings screen, the permission prompt or the not-responding prompt by hand, so please try them (`powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Mode show` only screenshots the Sample module). The prompts hide the module webview while open, as designed, but that interaction is untested.
- The module `icon` is validated but not drawn in the sidebar yet.
- No automatic update/rollback, signing, `.okmod` installs, scheduler or file index (out of scope).

## 7. For Phase 2

- Put module code in separate `.js` files (inline scripts are blocked); no network, so bundle libraries into the module folder. `wasm` works (`'wasm-unsafe-eval'` is allowed).
- Module pages have no browser storage; use `ok.storage` / `ok.files`.
- Use `app.get_window(...)`, not `get_webview_window(...)`, for `main` and `popup`.
- Re-run `scripts/measure.ps1 -Mode nosy` after every Tauri upgrade (build with `npm run tauri build -- --no-bundle` first; or pass `-Exe`). PowerShell may need `-ExecutionPolicy Bypass`.
- Test hooks live behind the `OK_AUTOTEST` environment variable only (`core-log.txt` is written only then).
- Other scripts: `-Mode auto` (memory stages, bench, freeze, unload; add `-Dummies` for 24 modules), `-Mode idle [-Popup]`, `-Mode cold`, `-Mode hotkey`.
