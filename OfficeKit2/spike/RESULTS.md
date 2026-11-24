# OfficeKit 2.0 – Phase 0 spike results

Release build (`npm run tauri build`), Windows 11, this laptop, WebView2 runtime already installed. Throwaway code; `OfficeKit/` untouched.
Memory = **private working set** (the Task Manager Details default column) summed over `officekit2-spike.exe` + every `msedgewebview2.exe` underneath it. Numbers are from 3-6 repeat runs; ranges show the spread.

## Measurements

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

## `nosy` checks

| Check | Result | Detail |
| --- | --- | --- |
| 1 `fetch("https://example.com")` | **PASS** (blocked) | `TypeError: Failed to fetch` (CSP has no `connect-src`) |
| 2 read `window.parent.document` | **PASS** (blocked) | `SecurityError` |
| 3 call Tauri directly | **PASS** (blocked), with a caveat | `window.__TAURI_INTERNALS__` **does exist** inside the module frame, but `invoke(...)` never completes and the raw `http://ipc.localhost` fetch is blocked. A marker command (`log_line`) never reached Rust: 0 hits in the log. |
| 4 `clipboard.write` without permission | **PASS** (blocked) | `permission denied: clipboard`, logged as `DENIED` |
| 5 `storage.get` with forged module id | **PASS** (blocked) | Shell ignores any id the module claims and uses its own window→id map. Reply was `null` (hello's secret `HELLO-PRIVATE` stayed private). |

Also verified: `hello` Copy works (its manifest has `clipboard`); its storage saved to `data/hello/store.json` atomically; `..`, `\`, `:` and symlink escapes in `okmod://` paths are rejected in Rust.

## Anything surprising

1. **One frozen module freezes every module.** All sandboxed frames (all from `okmod.localhost`) share a single WebView2 renderer process (process count went 8 → 9 when the first module opened and stayed 9 for the next three). An endless loop in `freeze` blocks `hello`, `heavy`, etc. The shell lives in a different process, so the app stays clickable, but removing the iframe does **not** stop the loop. Only restarting the app recovers. This is the biggest design risk found.
2. **Baseline memory is above target.** One bare WebView2 window with an empty shell already costs 71 MB private (the browser process alone is about 26 MB). The hidden pop-up window adds about 16 MB. The 60 MB target is not reachable with this approach as measured; it looks like the WebView2 floor, not our code.
3. **Cold start is dominated by WebView2 start-up**, not by our code. The native window appears in under 150 ms, but the page content shows only after about 0.7-1 s. Creating the pop-up window during startup delays the main shell by about 100-250 ms.
4. Modules share the renderer, so extra per-module memory is modest (15 MB for the first, 3-16 MB for later ones). Idle unload does return nearly all of it.
5. ES-module scripts in a sandboxed frame (no `allow-same-origin`) need `Access-Control-Allow-Origin: *` from the `okmod` handler; classic scripts don't. Already handled. pdf.js ran fine with its worker falling back to the main thread.
6. The injected `__TAURI_INTERNALS__` object in module frames is a smell even though it is inert (Tauri's per-window permission list only covers `main` and `popup`). Phase 1 should add a test that keeps checking this after Tauri upgrades.
7. Modules only get permission checks in the shell (JS), per the brief. Rust trusts the shell. If a module ever escaped to the shell, Rust would not stop it, so Phase 1 should repeat the permission check in Rust.

## Recommendation

**Keep the sandboxed-iframe design: isolation and permissions really hold** (no network, no parent access, no Tauri access, forged ids ignored, permissions enforced), the exe is tiny (3.4 MB), scanning and ping are fast, hotkey pop-up is quick, and idle unload works. Change three things before Phase 1: (a) **Freeze resilience:** give each module its own renderer, or at least its own kill switch. Cheapest to try first is one child webview per module (closing a webview kills its renderer even in an endless loop, at roughly +15 MB each, which matches what we already pay), plus a "not responding, close it" watchdog in the shell that pings every open frame. (b) **Reset the budget:** use about 75 MB idle with no pop-up and about 90 MB with it as the real targets, and about 20 MB per open module. Create the pop-up window lazily after the main window has drawn (about 16 MB and 100-250 ms of start-up saved), accepting about 150-300 ms on first hotkey use, or pre-create it a few seconds after start. (c) **Reset the cold-start goal** to "empty window under 150 ms, shell drawn under 1 s", and show the native window only once the shell has drawn, so there is never a white flash. Also repeat the permission check inside Rust, and add a permanent test that module frames can never reach Tauri IPC.

## How to re-run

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
