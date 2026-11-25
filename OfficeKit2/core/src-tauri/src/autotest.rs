//! Scripted self-test, only when the OK_AUTOTEST environment variable is set (scripts/measure.ps1 sets it).
//! It drives the real host (opens modules, freezes one, checks the watchdog) and writes `STAGE` lines
//! to core-log.txt so the measuring script can sample memory at each stage.

use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::{
    commands, host,
    search::PublishedItem,
    state::{lock, Core},
};

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn store_value(core: &Core, module: &str, key: &str) -> Option<Value> {
    lock(&core.stores).get(module).and_then(|s| s.map.get(key).cloned())
}

fn wait_for(core: &Core, module: &str, key: &str, max_ms: u64) -> Option<Value> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        if let Some(v) = store_value(core, module, key) {
            return Some(v);
        }
        sleep(100);
    }
    None
}

fn clear_key(core: &Core, module: &str, key: &str) {
    if let Some(s) = lock(&core.stores).get_mut(module) {
        s.map.remove(key);
    }
}

fn labels(app: &AppHandle) -> Vec<String> {
    let mut v: Vec<String> = app.webviews().keys().cloned().collect();
    v.sort();
    v
}

/// Open the "nosy" module, wait for its report, and cross-check what the core itself logged about
/// blocked navigation, new windows and downloads. Returns true when every check passed.
pub fn nosy(app: &AppHandle, core: &Core) -> bool {
    let _ = host::open_page(app, "nosy", None);
    let mut all_pass = false;
    match wait_for(core, "nosy", "report", 40000) {
        Some(Value::Array(rows)) => {
            let pass = rows.iter().filter(|r| r["pass"] == true).count();
            all_pass = pass == rows.len();
            core.log(&format!("NOSY {pass}/{} PASS", rows.len()));
            for r in rows {
                core.log(&format!("NOSY {} | {} | {}", if r["pass"] == true { "PASS" } else { "FAIL" }, r["name"].as_str().unwrap_or("?"), r["detail"].as_str().unwrap_or("")));
            }
        }
        _ => core.log("NOSY report missing (the page may have been navigated away or crashed): FAIL"),
    }
    sleep(500);
    let log = std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default();
    for (marker, what) in [("NAV-BLOCKED", "the core stopped a navigation")] {
        let seen = log.contains(marker);
        all_pass &= seen;
        core.log(&format!("NOSY {} | host check: {what} ({marker})", if seen { "PASS" } else { "FAIL" }));
    }
    core.log(&format!("WEBVIEWS after nosy: {:?}", labels(app)));
    core.log(&format!("NOSY-RESULT {}", if all_pass { "ALL PASS" } else { "FAILED" }));
    all_pass
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let core = app.state::<Core>();
        let stage = |n: &str, ms: u64| {
            core.log(&format!("STAGE {n}"));
            sleep(ms);
        };
        let scenario = std::env::var("OK_AUTOTEST").unwrap_or_default();
        sleep(2500);

        // timing of a manifest rescan (the harness may have added many dummy modules)
        let n = lock(&core.mods).len();
        let mut times: Vec<f64> = (0..20).map(|_| core.rescan()).collect();
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        core.log(&format!("SCAN modules={n} warm-median={:.3}ms per-module={:.4}ms", times[10], times[10] / n.max(1) as f64));

        if let Some(id) = scenario.strip_prefix("open:") {
            let r = host::open_page(&app, id, None);
            let _ = tauri::Emitter::emit_to(&app, "main", "navigate", json!({ "kind": "module", "id": id, "label": format!("mod-{id}") }));
            core.log(&format!("open {id}: {r:?}"));
            sleep(if std::env::var("OK_HOLD").is_ok() { 25000 } else { 9000 });
            app.exit(0);
            return;
        }
        if scenario == "nosy" {
            // Sample runs first so it has left a secret in the browser storage and in its own store for nosy to go after
            let _ = host::open_page(&app, "sample", None);
            sleep(2500);
            let ok = nosy(&app, &core);
            sleep(300);
            app.exit(if ok { 0 } else { 1 });
            return;
        }
        if scenario == "search" {
            for m in 0..4 {
                let items: Vec<PublishedItem> = (0..5000)
                    .map(|i| PublishedItem { id: i.to_string(), title: format!("Invoice {i} for customer {m}-{}", i * 7), subtitle: Some("x".into()), keywords: Some(vec!["acme".into()]) })
                    .collect();
                let _ = lock(&core.search).publish(&format!("bulk{m}"), items);
            }
            let _ = host::ensure_popup(&app);
            stage("search-ready", 120000);
            return;
        }
        stage("idle", 4000);
        if scenario == "idle" {
            stage("done", 500);
            return;
        }
        let _ = host::ensure_popup(&app);
        stage("popup-created", 3000);

        // ---- sample
        if let Err(e) = host::open_page(&app, "sample", None) {
            core.log(&format!("ERROR opening sample: {e}"));
        }
        stage("sample-open", 3000);
        let sample_label = "mod-sample".to_string();
        clear_key(&core, "sample", "bench");
        host::send_to_label(&app, &sample_label, "command", json!({ "commandId": "bench" }));
        match wait_for(&core, "sample", "bench", 15000) {
            Some(b) => core.log(&format!("BENCH module_call round trip: {b}")),
            None => core.log("BENCH missing"),
        }

        nosy(&app, &core);
        stage("nosy-open", 500);

        // ---- freeze
        let _ = host::open_page(&app, "freeze", None);
        stage("freeze-open", 2500);
        // make sure sample can answer, then freeze
        let _ = host::open_page(&app, "sample", None);
        sleep(300);
        let _ = host::open_page(&app, "freeze", None);
        sleep(500);
        let t0 = Instant::now();
        host::send_to_label(&app, "mod-freeze", "command", json!({ "commandId": "freeze" }));
        core.log("FREEZE command sent (endless loop in module 'freeze')");
        let mut flagged_after = None;
        let mut alive_checks = (0, 0);
        let mut last_alive = store_value(&core, "sample", "alive");
        let mut i = 0;
        while t0.elapsed() < Duration::from_secs(20) {
            sleep(500);
            i += 1;
            if i % 2 == 0 {
                host::send_to_label(&app, "mod-sample", "command", json!({ "commandId": "heartbeat" }));
                sleep(300);
                let now = store_value(&core, "sample", "alive");
                alive_checks.1 += 1;
                if now != last_alive {
                    alive_checks.0 += 1;
                }
                last_alive = now;
            }
            if flagged_after.is_none() && lock(&core.host).views.get("mod-freeze").is_some_and(|v| v.flagged) {
                flagged_after = Some(t0.elapsed().as_secs_f64());
                break;
            }
        }
        core.log(&format!("WATCHDOG flagged the frozen module after {} s", flagged_after.map(|s| format!("{s:.1}")).unwrap_or("NEVER".into())));
        core.log(&format!("OTHERS-ALIVE sample answered {}/{} heartbeats while 'freeze' was looping", alive_checks.0, alive_checks.1));
        stage("frozen", 2500);
        host::destroy(&app, "mod-freeze");
        core.log(&format!("CLOSE destroyed the frozen module; webviews now {:?}", labels(&app)));
        stage("after-close", 3000);
        // does sample still answer after the frozen one is gone, and is a fresh 'freeze' healthy?
        host::send_to_label(&app, "mod-sample", "command", json!({ "commandId": "heartbeat" }));
        sleep(500);
        let _ = host::open_page(&app, "freeze", None);
        sleep(2500);
        core.log(&format!("REOPEN freeze flagged={}", lock(&core.host).views.get("mod-freeze").is_some_and(|v| v.flagged)));

        // ---- Quick Search over 20,000 items (pure Rust part; the pop-up measures the whole keystroke)
        for m in 0..4 {
            let items: Vec<PublishedItem> = (0..5000)
                .map(|i| PublishedItem { id: i.to_string(), title: format!("Invoice {i} for customer {m}-{}", i * 7), subtitle: Some("x".into()), keywords: Some(vec!["acme".into()]) })
                .collect();
            let _ = lock(&core.search).publish(&format!("bulk{m}"), items);
        }
        let mut qt: Vec<f64> = vec![];
        for q in ["inv", "invoice 4", "cust 3", "iv99", "zzzz", "sample", "open", "set"] {
            let t = Instant::now();
            let _ = commands::query(&core, q, 30);
            qt.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        qt.sort_by(|a, b| a.partial_cmp(b).unwrap());
        core.log(&format!("SEARCH 20000 items: median {:.2} ms, worst {:.2} ms (Rust only)", qt[qt.len() / 2], qt[qt.len() - 1]));
        for m in 0..4 {
            lock(&core.search).remove(&format!("bulk{m}"));
        }

        // ---- idle unload
        host::hide_pages(&app);
        stage("hidden-wait", 18000);
        core.log(&format!("UNLOAD webviews left after the idle limit: {:?}", labels(&app)));
        stage("after-unload", 2500);
        stage("done", 500);
    });
}
