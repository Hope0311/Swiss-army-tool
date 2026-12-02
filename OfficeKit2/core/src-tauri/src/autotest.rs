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

pub(crate) fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

pub(crate) fn store_value(core: &Core, module: &str, key: &str) -> Option<Value> {
    lock(&core.stores).get(module).and_then(|s| s.map.get(key).cloned())
}

pub(crate) fn wait_for(core: &Core, module: &str, key: &str, max_ms: u64) -> Option<Value> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        if let Some(v) = store_value(core, module, key) {
            return Some(v);
        }
        sleep(100);
    }
    None
}

pub(crate) fn clear_key(core: &Core, module: &str, key: &str) {
    if let Some(s) = lock(&core.stores).get_mut(module) {
        s.map.remove(key);
    }
}

pub(crate) fn labels(app: &AppHandle) -> Vec<String> {
    let mut v: Vec<String> = app.webviews().keys().cloned().collect();
    v.sort();
    v
}

/// Open the "nosy" module, wait for its report, and cross-check what the core itself logged about
/// blocked navigation, new windows and downloads. Returns true when every check passed.
pub fn nosy(app: &AppHandle, core: &Core) -> bool {
    // a file in Sample's folder that nosy will try to move away (see its check 7b)
    let sample_files = crate::store::files_dir(&core.root, "sample");
    let _ = std::fs::create_dir_all(&sample_files);
    let _ = std::fs::write(sample_files.join("planted.txt"), "sample's file");
    clear_key(core, "sample", "probe");
    // Sample's own scheduled job: nosy will try to cancel it, overwrite it and pretend to be Sample (it must survive untouched)
    let sample_job = crate::sched::Job {
        id: "sample-job".into(),
        at: crate::sched::now_ms() + 3_600_000,
        anchor: crate::sched::now_ms() + 3_600_000,
        repeat: "none".into(),
        title: "Sample's secret reminder".into(),
        body: String::new(),
        actions: vec![],
        snooze: vec![],
        snoozed: None,
    };
    let _ = crate::sched::set(app, core, "sample", sample_job.clone());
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
    sleep(1500);
    // host-side checks of what nosy tried to do to Sample
    let mut host_check = |name: &str, pass: bool, detail: String| {
        all_pass &= pass;
        core.log(&format!("NOSY {} | host check: {name} | {detail}", if pass { "PASS" } else { "FAIL" }));
    };
    let planted = sample_files.join("planted.txt").is_file();
    host_check("Sample's file is still in Sample's folder after nosy tried to move it", planted, format!("planted.txt present: {planted}"));
    let nosy_files = crate::store::files_dir(&core.root, "nosy");
    let leaked = ["stolen.txt", "got.txt", "x.txt"].iter().any(|n| nosy_files.join(n).exists() || sample_files.join(n).exists() || core.root.join("data").join(n).exists());
    host_check("nothing nosy tried to move landed anywhere", !leaked, format!("stolen/got/x.txt anywhere: {leaked}"));
    let heard = store_value(core, "sample", "probe");
    host_check("Sample did not hear nosy's broadcast", heard.is_none(), format!("sample probe = {heard:?}"));
    // control: Sample's listener does work when the core itself sends the event, so "heard nothing" means something
    host::send_to_label(app, "mod-sample", "nosy-probe", json!({ "from": "core" }));
    let control = wait_for(core, "sample", "probe", 4000);
    host_check("control: Sample's listener works (the core's own event arrives)", control == Some(json!({ "from": "core" })), format!("{control:?}"));
    // ---- Phase 3 additions: what nosy tried with the scheduler, shared data, email, badge and the core's own folder
    let sample_jobs = crate::sched::list(core, "sample");
    let intact = sample_jobs.len() == 1 && sample_jobs[0] == sample_job;
    host_check("Sample's scheduled job is exactly as Sample left it (not cancelled, not overwritten, not replaced by 'HIJACKED')", intact, format!("{:?}", sample_jobs.iter().map(|j| (&j.id, &j.title)).collect::<Vec<_>>()));
    let nosy_jobs = crate::sched::list(core, "nosy");
    let mut ids: Vec<&str> = nosy_jobs.iter().map(|j| j.id.as_str()).collect();
    ids.sort();
    host_check("nosy's own jobs are in nosy's list only (the same id as Sample's is a separate job)", ids == ["nosy-html", "nosy-own", "sample-job"] && nosy_jobs.iter().any(|j| j.id == "sample-job" && j.title == "HIJACK 2"), format!("{ids:?}"));
    let real = std::fs::read_to_string(crate::sched::jobs_file(&core.root, "nosy")).unwrap_or_default();
    let parsed = serde_json::from_str::<Vec<Value>>(&real).map(|v| v.len()).unwrap_or(0);
    let fake = std::fs::read_to_string(crate::store::files_dir(&core.root, "nosy").join(".core").join("schedule.json")).unwrap_or_default();
    host_check("the real schedule file is untouched by writes through ok.files (a folder named .core inside files is only a folder)", parsed == 3 && fake == "THIS IS NOT THE SCHEDULE" && !real.contains("NOT THE SCHEDULE"), format!("real file parses to {parsed} jobs; fake file holds {:?}", fake.chars().take(20).collect::<String>()));
    let share = std::fs::read_to_string(crate::share::share_file(&core.root, "nosy", "probe")).unwrap_or_default();
    host_check("the shared rows keep only the declared field (the extra fields are gone from the file)", share.contains("\"a\":\"kept\"") && !share.contains("SECRET") && !share.contains("\"b\"") && !share.contains("\"name\""), share.chars().take(80).collect::<String>());
    let planted_share = crate::share::share_file(&core.root, "nosy", "people");
    host_check("a share nosy never declared was not written", !planted_share.exists(), planted_share.display().to_string());
    let log0 = std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default();
    let mails: Vec<&str> = log0.lines().filter(|l| l.contains("EMAIL-OPEN")).collect();
    host_check(
        "of the 13 emails nosy tried, only the plain address was started, and the injected subject header came out encoded inside the link",
        mails.len() == 1 && mails[0].ends_with("mailto:ivan@example.com?subject=Hello%20Bcc%3A%20evil%40x.com%26body%3Dinjected"),
        format!("{mails:?}"),
    );
    let badge = lock(&core.badges).clone();
    host_check("the badge number was recorded for nosy and nobody else", badge.get("nosy") == Some(&7) && badge.len() == 1, format!("{badge:?}"));
    // the alert window must show nosy's HTML-looking alert as plain words (it fires 3.5 s after nosy scheduled it)
    let shown = wait_log(core, "ALERT-SHOWN", 12000);
    sleep(700);
    eval_in(
        app,
        "alert",
        "(async()=>{const t=[...document.querySelectorAll('.title')].map(e=>e.textContent);const bad=document.querySelectorAll('.card img[src=\"x\"], .card script, .card b, .card a').length;const okTitle=t.some(x=>x.includes('<img src=x onerror=alert(1)>')&&x.includes('<script>'));const pwned=document.title==='pwned';await window.__TAURI_INTERNALS__.invoke('alert_ready',{shown:1000+bad*10+(okTitle?0:1)+(pwned?100:0)});})()",
    );
    let plain = wait_log(core, "ALERT-DRAWN 1000 ", 5000);
    host_check("the core's alert window shows an alert made of HTML and a script as plain words (no image, no script, no bold, no link, title unchanged)", shown && plain, format!("alert shown: {shown}; DOM check passed: {plain}"));
    let log = std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default();
    for (marker, what) in [("NAV-BLOCKED", "the core stopped a navigation")] {
        let seen = log.contains(marker);
        host_check(&format!("{what} ({marker})"), seen, String::new());
    }
    core.log(&format!("WEBVIEWS after nosy: {:?}", labels(app)));
    core.log(&format!("NOSY-RESULT {}", if all_pass { "ALL PASS" } else { "FAILED" }));
    all_pass
}

pub(crate) fn epoch_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

pub(crate) fn eval_in(app: &AppHandle, label: &str, js: &str) -> bool {
    app.get_webview(label).map(|w| w.eval(js).is_ok()).unwrap_or(false)
}

pub(crate) fn log_has(core: &Core, needle: &str) -> bool {
    std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default().contains(needle)
}

pub(crate) fn wait_log(core: &Core, needle: &str, max_ms: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        if log_has(core, needle) {
            return true;
        }
        sleep(50);
    }
    false
}

pub(crate) fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

/// Typing in the editor and searching, measured inside the Notes page with synthetic key/input events:
/// `work` = until the page's own code, Svelte and a forced layout are done; `frame` = until the next frame has been produced.
const BENCH_TYPING: &str = r#"(async()=>{
  const ta=document.querySelector("textarea.editor");
  if(!ta){ok.storage.set("bench-typing",{error:"no editor"});return;}
  ta.focus();
  const work=[],frame=[];
  for(let i=0;i<40;i++){
    const t=performance.now();
    ta.value=ta.value+"x"; ta.dispatchEvent(new Event("input",{bubbles:true}));
    await Promise.resolve(); void ta.offsetHeight; work.push(performance.now()-t);
    await new Promise(r=>requestAnimationFrame(()=>r())); await new Promise(r=>setTimeout(r,0)); frame.push(performance.now()-t);
    await new Promise(r=>setTimeout(r,8));
  }
  const s=a=>{a.sort((x,y)=>x-y);return {median:+a[a.length>>1].toFixed(2),p95:+a[Math.floor(a.length*0.95)].toFixed(2),max:+a[a.length-1].toFixed(2)}};
  ok.storage.set("bench-typing",{n:work.length,work:s(work),frame:s(frame)});
})()"#;

const BENCH_SEARCH: &str = r#"(async()=>{
  const el=document.querySelector("input[type=search]");
  if(!el){ok.storage.set("bench-search",{error:"no search box"});return;}
  const qs=["t","to","ton","tone","toner","toner b","toner bl","report","rep","repo","rept","budg","budget","meet","meeting","zzz","","inv","invoice","invoice 4"];
  const work=[],frame=[],counts=[];
  for(const q of qs){
    const t=performance.now();
    el.value=q; el.dispatchEvent(new Event("input",{bubbles:true}));
    await Promise.resolve(); void document.body.offsetHeight; work.push(performance.now()-t);
    await new Promise(r=>requestAnimationFrame(()=>r())); await new Promise(r=>setTimeout(r,0)); frame.push(performance.now()-t);
    counts.push(document.querySelectorAll("ul.list li.note").length);
    await new Promise(r=>setTimeout(r,20));
  }
  el.value=""; el.dispatchEvent(new Event("input",{bubbles:true}));
  const s=a=>{a.sort((x,y)=>x-y);return {median:+a[a.length>>1].toFixed(2),p95:+a[Math.floor(a.length*0.95)].toFixed(2),max:+a[a.length-1].toFixed(2)}};
  ok.storage.set("bench-search",{n:qs.length,work:s(work),frame:s(frame),counts});
})()"#;

const HOOK_MAIN_SEES: &str = r#"(()=>{const ul=document.querySelector("ul.list");window.__seen=false;
  new MutationObserver(()=>{if(!window.__seen&&ul.textContent.includes("benchpopup")){window.__seen=true;ok.storage.set("bench-popup-seen",Date.now());}}).observe(ul,{childList:true,subtree:true,characterData:true});})()"#;

const HOOK_QUICK_READY: &str = r#"(()=>{const ta=document.querySelector("textarea");
  const arm=()=>{const loop=()=>{if(document.activeElement===ta&&!document.hidden){ok.storage.set("bench-quick-ready",Date.now());return;}requestAnimationFrame(loop);};loop();};
  document.addEventListener("visibilitychange",()=>{if(!document.hidden)arm();});window.addEventListener("focus",arm);})()"#;

const QUICK_TYPE_AND_SAVE: &str = r#"(async()=>{const ta=document.querySelector("textarea");
  ta.value="benchpopup saved from the pop-up";ta.dispatchEvent(new Event("input",{bubbles:true}));
  await ok.storage.set("bench-popup-start",Date.now());
  ta.dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",ctrlKey:true,bubbles:true}));})()"#;

const WHICH_SELECTED: &str = r#"ok.storage.set("bench-selected",(document.querySelector("li.note.selected strong")||{}).textContent||null)"#;

pub(crate) fn notes_dir(core: &Core) -> std::path::PathBuf {
    crate::store::files_dir(&core.root, "notes")
}

fn note_with(core: &Core, needle: &str) -> Option<std::path::PathBuf> {
    std::fs::read_dir(notes_dir(core)).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().map(|n| n.to_string_lossy().contains(needle)).unwrap_or(false))
}

/// The Notes measurements (Phase 2). Needs the generated notes in the data folder (scripts/measure.ps1 -Mode notes does that).
fn notes_scenario(app: &AppHandle, core: &Core, stage: &dyn Fn(&str, u64)) {
    let count = std::fs::read_dir(notes_dir(core)).map(|r| r.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count()).unwrap_or(0);
    core.log(&format!("NOTES notes on disk: {count}"));
    let _ = host::ensure_popup(app);
    stage("idle", 3000);

    // 1. first open to list drawn
    let t0 = Instant::now();
    let r = host::open_page(app, "notes", None);
    let _ = tauri::Emitter::emit_to(app, "main", "navigate", json!({ "kind": "module", "id": "notes", "label": "mod-notes" }));
    if !wait_log(core, "READY mod-notes", 20000) {
        core.log(&format!("NOTES-OPEN FAIL: the page never said ready ({r:?})"));
    }
    core.log(&format!("NOTES-OPEN first open to list drawn: {:.0} ms (wall) | {}", t0.elapsed().as_secs_f64() * 1000.0,
        std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default().lines().rev().find(|l| l.contains("READY mod-notes")).unwrap_or("").trim()));
    stage("notes-open", 2500);

    // 2. typing and searching inside the page
    clear_key(core, "notes", "bench-typing");
    eval_in(app, "mod-notes", BENCH_TYPING);
    match wait_for(core, "notes", "bench-typing", 20000) {
        Some(v) => core.log(&format!("NOTES-TYPING keystroke to screen: {v}")),
        None => core.log("NOTES-TYPING missing"),
    }
    sleep(1500); // let the auto-save settle
    clear_key(core, "notes", "bench-search");
    eval_in(app, "mod-notes", BENCH_SEARCH);
    match wait_for(core, "notes", "bench-search", 20000) {
        Some(v) => core.log(&format!("NOTES-SEARCH keystroke to list updated ({count} notes): {v}")),
        None => core.log("NOTES-SEARCH missing"),
    }

    // 3. the Quick note pop-up: hotkey to a text box that is ready to type in
    let t_first = epoch_ms();
    let _ = host::show_module_popup(app, "notes", "quick");
    core.log(&format!("NOTES-QUICK first creation returned after {:.0} ms", epoch_ms() - t_first));
    sleep(1500);
    eval_in(app, "mod-notes_u_quick", HOOK_QUICK_READY);
    host::hide_popup(app);
    sleep(800);
    let mut ready = vec![];
    for _ in 0..6 {
        clear_key(core, "notes", "bench-quick-ready");
        let t = epoch_ms();
        let _ = host::show_module_popup(app, "notes", "quick");
        if let Some(Value::Number(n)) = wait_for(core, "notes", "bench-quick-ready", 3000) {
            ready.push(n.as_f64().unwrap_or(0.0) - t);
        }
        sleep(300);
        host::hide_popup(app);
        sleep(700);
    }
    let w = ready.iter().cloned().fold(0.0, f64::max);
    core.log(&format!("NOTES-QUICK hotkey to text box ready (after first use): median {:.0} ms, worst {w:.0} ms over {} tries", median(&mut ready), ready.len()));

    // 4. save in the pop-up -> the open Notes page shows it
    eval_in(app, "mod-notes", HOOK_MAIN_SEES);
    clear_key(core, "notes", "bench-popup-seen");
    clear_key(core, "notes", "bench-popup-start");
    let _ = host::show_module_popup(app, "notes", "quick");
    sleep(600);
    eval_in(app, "mod-notes_u_quick", QUICK_TYPE_AND_SAVE);
    let seen = wait_for(core, "notes", "bench-popup-seen", 5000);
    let start = store_value(core, "notes", "bench-popup-start");
    match (seen, start) {
        (Some(Value::Number(s)), Some(Value::Number(t))) => core.log(&format!("NOTES-POPUP-SYNC pop-up save to main page updated: {:.0} ms", s.as_f64().unwrap_or(0.0) - t.as_f64().unwrap_or(0.0))),
        other => core.log(&format!("NOTES-POPUP-SYNC missing: {other:?}")),
    }
    host::hide_popup(app);
    sleep(500);
    core.log(&format!("NOTES-FILE pop-up note on disk: {}", note_with(core, "benchpopup").map(|p| p.display().to_string()).unwrap_or("MISSING".into())));

    // 5. open a specific note from Quick Search: (a) the module page was unloaded, (b) the main window was closed to the tray
    let target = note_with(core, "benchpopup").and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
    let check_selected = |what: &str| {
        clear_key(core, "notes", "bench-selected");
        sleep(2500);
        eval_in(app, "mod-notes", WHICH_SELECTED);
        let got = wait_for(core, "notes", "bench-selected", 4000);
        let ok_ = got.as_ref().and_then(|v| v.as_str()).is_some_and(|s| s.contains("benchpopup"));
        core.log(&format!("ITEM-OPEN {} | {what} | selected title: {got:?}", if ok_ { "PASS" } else { "FAIL" }));
    };
    host::destroy_module(app, "notes");
    sleep(500);
    let _ = host::run_command(app, "notes", json!({ "itemId": target }));
    check_selected("the module's page had been unloaded (idle)");
    host::destroy_parent(app, "main");
    if let Some(w) = app.get_window("main") {
        let _ = w.destroy();
    }
    sleep(800);
    let _ = host::run_command(app, "notes", json!({ "itemId": target }));
    check_selected("the main window had been closed to the tray");

    // 6. typed command, with the page closed (warm: the hidden window already exists)
    host::destroy_module(app, "notes");
    sleep(500);
    for round in 0..2 {
        let marker = format!("typedbench{round}");
        let t = Instant::now();
        let r = host::run_headless(app, "notes", "new-note", format!("{marker} buy toner"));
        let mut ms = -1.0;
        while t.elapsed() < Duration::from_secs(5) {
            if note_with(core, &marker).is_some() {
                ms = t.elapsed().as_secs_f64() * 1000.0;
                break;
            }
            sleep(5);
        }
        core.log(&format!("NOTES-TYPED typed command to file saved ({}): {ms:.0} ms {r:?}", if round == 0 { "first, hidden window may be created now" } else { "warm" }));
        sleep(1500);
    }
    core.log(&format!("WEBVIEWS at the end: {:?}", labels(app)));
    stage("notes-end", 1500);
}

/// Run a little script inside the shell (the main window's own page). Its helpers: L(message) writes to the core log.
pub(crate) fn shell_js(app: &AppHandle, code: &str) -> bool {
    let pre = "(async()=>{const L=m=>window.__TAURI_INTERNALS__.invoke('log_line',{msg:m});const wait=ms=>new Promise(r=>setTimeout(r,ms));\
const q=s=>document.querySelector(s);const qa=s=>[...document.querySelectorAll(s)];const byText=(s,t)=>qa(s).find(x=>x.textContent.trim().startsWith(t));\
const click=(s,t)=>{const e=byText(s,t);if(e){e.click();}return !!e};\
const check=(name,pass,detail)=>L('UI '+(pass?'PASS':'FAIL')+' | '+name+' | '+detail);try{";
    let post = "}catch(e){L('UI FAIL | script error | '+e)}})()";
    eval_in(app, "main", &format!("{pre}{code}{post}"))
}

/// Run a shell script and wait until it has logged `UI-STEP <name>`.
fn step(app: &AppHandle, core: &Core, name: &str, code: &str) {
    let marker = format!("UI-STEP {name}");
    shell_js(app, &format!("{code};L('{marker}')"));
    if !wait_log(core, &marker, 20000) {
        core.log(&format!("UI FAIL | {name} | the step never finished"));
    }
}

fn shot(core: &Core, name: &str) {
    core.log(&format!("SHOT {name}"));
    sleep(2200);
}

/// Is a module webview where the shell's content area is? (Physical pixels, a few pixels of slack.)
fn bounds_check(app: &AppHandle, core: &Core, label: &str, name: &str) {
    let rect = lock(&core.host).rect;
    let (Some(win), Some(wv)) = (app.get_window("main"), app.get_webview(label)) else {
        return core.log(&format!("UI FAIL | {name} | no {label} webview to measure"));
    };
    let sf = win.scale_factor().unwrap_or(1.0);
    let (Ok(p), Ok(s)) = (wv.position(), wv.size()) else { return core.log(&format!("UI FAIL | {name} | can't read bounds")) };
    let want = (rect.0 * sf, rect.1 * sf, rect.2 * sf, rect.3 * sf);
    let got = (p.x as f64, p.y as f64, s.width as f64, s.height as f64);
    let ok_ = (want.0 - got.0).abs() <= 3.0 && (want.1 - got.1).abs() <= 3.0 && (want.2 - got.2).abs() <= 3.0 && (want.3 - got.3).abs() <= 3.0;
    core.log(&format!("UI {} | {name} | wanted {want:.0?} got {got:.0?}", if ok_ { "PASS" } else { "FAIL" }));
}

fn ui_scenario(app: &AppHandle, core: &Core) {
    let _ = host::ensure_popup(app);
    sleep(1500);
    // ---- Settings, every section
    step(app, core, "open-settings", "click('nav .item','Settings');await wait(900);check('Settings opens',!!q('.wrap aside'),'sections: '+qa('.wrap aside button').map(b=>b.textContent.trim()).join(', '))");
    shot(core, "settings-general");
    step(app, core, "general", "check('General: theme, autostart, idle, data folder',!!q('section select')&&!!q('section input[type=checkbox]')&&!!q('section input[type=number]')&&!!byText('section button','Change'),qa('section .field > span').map(s=>s.textContent.trim()).join(' | '));\
check('General: data folder change is disabled in portable mode',!!byText('section button','Change')&&byText('section button','Change').disabled,'portable note: '+(qa('section p.dim').map(p=>p.textContent.trim().slice(0,60)).join('/')))");
    step(app, core, "hotkeys", "click('.wrap aside button','Hotkeys');await wait(500);const rows=qa('.hk');check('Hotkeys lists Quick Search and the modules\\' hotkeys',rows.length>=3,rows.map(r=>r.querySelector('.name b').textContent+'='+r.querySelector('.keybtn').textContent.trim()).join('; '))");
    shot(core, "settings-hotkeys");
    step(app, core, "hotkey-rebind", "const b=qa('.keybtn').find(x=>x.closest('.hk').textContent.includes('Quick note'));b.click();await wait(300);\
b.dispatchEvent(new KeyboardEvent('keydown',{key:'j',ctrlKey:true,altKey:true,bubbles:true}));await wait(900);\
const after=qa('.keybtn').find(x=>x.closest('.hk').textContent.includes('Quick note')).textContent.trim();check('Hotkeys: rebind Quick note to Ctrl+Alt+J',after==='Ctrl+Alt+J',after);\
const rs=qa('.hk').find(r=>r.textContent.includes('Quick note')).querySelector('.btn:not(.keybtn)');if(rs){rs.click();await wait(900);}\
const back=qa('.keybtn').find(x=>x.closest('.hk').textContent.includes('Quick note')).textContent.trim();check('Hotkeys: Reset brings Ctrl+Alt+N back',back==='Ctrl+Alt+N',back)");
    step(app, core, "modules", "click('.wrap aside button','Modules');await wait(600);const mods=qa('.mod');check('Modules lists every module with icon, status and permissions',mods.length>=4&&mods.every(m=>m.querySelector('.ic')),mods.map(m=>m.querySelector('b').textContent+':'+m.querySelector('.badge').textContent).join(', '));\
check('Modules: icons are the module icons (Notes has one)',!!qa('.mod').find(m=>m.textContent.includes('Notes')).querySelector('img.ic'),'img.ic')");
    shot(core, "settings-modules");
    step(app, core, "module-settings", "click('.wrap aside button','Notes');await wait(600);const f=qa('section .field');check('Notes settings page shows its settings',f.length===2&&!!q('section input[type=number]')&&!!q('section select'),f.map(x=>x.textContent.trim().slice(0,40)).join(' | '));\
const n=q('section input[type=number]');n.value='900';n.dispatchEvent(new Event('change',{bubbles:true}));await wait(700);const v=await window.__TAURI_INTERNALS__.invoke('core_state');const nn=v.modules.find(m=>m.id==='notes');check('Notes setting saved',nn.settingsValues.autosaveMs===900,JSON.stringify(nn.settingsValues));\
n.value='600';n.dispatchEvent(new Event('change',{bubbles:true}));await wait(500)");
    shot(core, "settings-notes");

    // ---- Notes open in the content area, theme change reaches it
    step(app, core, "open-notes", "click('nav .item','Notes');await wait(1500)");
    bounds_check(app, core, "mod-notes", "Notes sits exactly in the content area");
    shot(core, "notes-light");
    step(app, core, "theme-dark", "click('nav .item','Settings');await wait(700);click('.wrap aside button','General');await wait(400);const s=q('section select');s.value='dark';s.dispatchEvent(new Event('change',{bubbles:true}));await wait(900);check('Settings: dark theme applied to the shell',document.documentElement.dataset.theme==='dark',document.documentElement.dataset.theme)");
    eval_in(app, "mod-notes", r#"ok.storage.set("ui-theme", document.documentElement.dataset.theme)"#);
    sleep(600);
    core.log(&format!("UI {} | theme change reaches an open module without a reload | notes page data-theme = {:?}", if store_value(core, "notes", "ui-theme") == Some(json!("dark")) { "PASS" } else { "FAIL" }, store_value(core, "notes", "ui-theme")));
    step(app, core, "show-notes-dark", "click('nav .item','Notes');await wait(1200)");
    shot(core, "notes-dark");
    step(app, core, "theme-system", "click('nav .item','Settings');await wait(700);click('.wrap aside button','General');await wait(400);const s=q('section select');s.value='system';s.dispatchEvent(new Event('change',{bubbles:true}));await wait(700)");

    // ---- the permission prompt (turn a module off, then on), and where the module comes back
    step(app, core, "turn-off", "click('nav .item','Settings');await wait(700);click('.wrap aside button','Modules');await wait(500);const m=qa('.mod').find(x=>x.textContent.includes('Notes'));m.querySelector('.head .btn').click();await wait(900);check('Turn off: Notes is off',qa('.mod').find(x=>x.textContent.includes('Notes')).querySelector('.badge').textContent==='Off','status')");
    step(app, core, "turn-on", "const m=qa('.mod').find(x=>x.textContent.includes('Notes'));m.querySelector('.head .btn').click();await wait(700);check('Turn on: the permission prompt appears',!!q('.dialog[aria-label=\"Allow module\"]'),q('.dialog')?q('.dialog').textContent.replace(/\\s+/g,' ').slice(0,200):'no dialog')");
    shot(core, "permission-prompt");
    step(app, core, "allow", "byText('.dialog .btn','Allow').click();await wait(900);check('Allow: the prompt closes and Notes is on',!q('.dialog')&&qa('.mod').find(x=>x.textContent.includes('Notes')).querySelector('.badge').textContent==='On','ok')");
    step(app, core, "back-to-notes", "click('nav .item','Notes');await wait(1500)");
    bounds_check(app, core, "mod-notes", "after the prompt, Notes is back exactly in the content area");

    // ---- "An update asks for new permissions" -> Approve
    if let Some(a) = lock(&core.settings).approvals.get_mut("notes") {
        a.permissions.clear();
    }
    let _ = tauri::Emitter::emit(app, "modules-changed", ());
    sleep(700);
    step(app, core, "approve-banner", "click('nav .item','Settings');await wait(700);click('.wrap aside button','Modules');await wait(600);const w=qa('.mod').find(x=>x.textContent.includes('Notes')).querySelector('.warn');check('An update asking for permissions shows the Approve banner',!!w&&/Approve/.test(w.textContent),w?w.textContent.trim().slice(0,80):'no banner')");
    shot(core, "approve-banner");
    step(app, core, "approve-open-prompt", "click('nav .item','Notes');await wait(900);check('Opening a module with unapproved permissions asks first',!!q('.dialog[aria-label=\"Allow module\"]')&&!!q('.dialog li.new'),q('.dialog')?q('.dialog').textContent.replace(/\\s+/g,' ').slice(0,160):'no dialog')");
    shot(core, "approve-prompt");
    step(app, core, "dont-enable", "byText('.dialog .btn','Don').click();await wait(600);check('Don\\'t enable closes the prompt',!q('.dialog'),'ok')");
    step(app, core, "approve", "await window.__TAURI_INTERNALS__.invoke('module_enable',{id:'notes'});await wait(500);const st=await window.__TAURI_INTERNALS__.invoke('core_state');const n=st.modules.find(x=>x.id==='notes');check('Approve (the command behind the Approve button): the new permission is approved',!n.needsApproval,JSON.stringify(n.permissions))");

    // ---- not responding: Wait, then Close it
    step(app, core, "open-freeze", "click('nav .item','Freeze');await wait(1500)");
    bounds_check(app, core, "mod-freeze", "Freeze sits in the content area before it freezes");
    host::send_to_label(app, "mod-freeze", "command", json!({ "commandId": "freeze" }));
    let t = Instant::now();
    wait_log(core, "WATCHDOG flagged mod-freeze", 15000);
    core.log(&format!("UI-INFO the watchdog flagged Freeze after {:.1} s", t.elapsed().as_secs_f64()));
    sleep(1000);
    step(app, core, "stuck-dialog", "check('Not responding: the dialog appears',!!q('[role=alertdialog]'),q('[role=alertdialog]')?q('[role=alertdialog]').textContent.replace(/\\s+/g,' ').slice(0,140):'no dialog')");
    shot(core, "not-responding");
    step(app, core, "wait", "byText('[role=alertdialog] .btn','Wait').click();await wait(800);check('Wait: the dialog closes',!q('[role=alertdialog]'),'ok')");
    bounds_check(app, core, "mod-freeze", "after Wait, the frozen module's window is still where it was");
    let again = wait_log_after(core, "UI-STEP wait", "WATCHDOG flagged mod-freeze", 30000);
    sleep(800);
    step(app, core, "stuck-again", &format!("check('Wait: after the grace time the question comes back',!!q('[role=alertdialog]'),'watchdog flagged again: {again}')"));
    step(app, core, "close-it", "byText('[role=alertdialog] .btn','Close it').click();await wait(1200);check('Close it: the dialog closes',!q('[role=alertdialog]'),'ok')");
    core.log(&format!("UI {} | Close it frees the frozen module | webviews now {:?}", if app.get_webview("mod-freeze").is_none() { "PASS" } else { "FAIL" }, labels(app)));
    step(app, core, "after-close", "click('nav .item','Notes');await wait(1500)");
    bounds_check(app, core, "mod-notes", "after the not-responding prompt, Notes is back exactly in the content area");
    // ---- Phase 3: the four pop-ups by keyboard, typed commands, alerts, 5,000 contacts
    crate::autotest3::everyday(app, core);
    core.log("UI-DONE");
}

/// Is there a log line `needle` after the first line containing `after`?
fn wait_log_after(core: &Core, after: &str, needle: &str, max_ms: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        let log = std::fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default();
        if let Some(i) = log.find(after) {
            if log[i..].contains(needle) {
                return true;
            }
        }
        sleep(200);
    }
    false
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
        if scenario == "ui" {
            ui_scenario(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "everyday" {
            crate::autotest3::everyday(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "p4-layout" {
            crate::autotest4::layout_scenario(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "p4-files" {
            crate::autotest4::files_scenario(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "p3-click" {
            crate::autotest3::click(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "p3-seed" {
            crate::autotest3::seed(&app, &core);
            return;
        }
        if scenario == "p3-missed" {
            crate::autotest3::missed(&app, &core);
            stage("done", 300);
            return;
        }
        if scenario == "p3-idle" {
            crate::autotest3::idle50(&app, &core, &stage);
            stage("done", 300);
            return;
        }
        if scenario == "p3-memory" {
            crate::autotest3::memory(&app, &core, &stage);
            return;
        }
        if scenario == "datadir" {
            // change the data folder like Settings does (copying everything), then quit; the harness restarts and looks
            let target = std::env::var("OK_DATADIR_TARGET").unwrap_or_default();
            let r = commands::set_data_dir_inner(&app, &target, true);
            core.log(&format!("DATADIR moved to {target}: {r:?}"));
            sleep(500);
            app.exit(0);
            return;
        }
        if scenario == "notes" {
            notes_scenario(&app, &core, &stage);
            stage("done", 500);
            return;
        }
        if scenario == "notes-typed" {
            // a fresh start, a typed command as the very first thing: the "cold" number
            let t = Instant::now();
            let r = host::run_headless(&app, "notes", "new-note", "coldtyped buy toner".into());
            let mut ms = -1.0;
            while t.elapsed() < Duration::from_secs(8) {
                if note_with(&core, "coldtyped").is_some() {
                    ms = t.elapsed().as_secs_f64() * 1000.0;
                    break;
                }
                sleep(5);
            }
            core.log(&format!("NOTES-TYPED-COLD typed command to file saved, fresh start: {ms:.0} ms {r:?}"));
            sleep(1500);
            stage("done", 300);
            return;
        }
        if scenario == "search" {
            for m in 0..4 {
                let items: Vec<PublishedItem> = (0..5000)
                    .map(|i| PublishedItem { id: i.to_string(), title: format!("Invoice {i} for customer {m}-{}", i * 7), subtitle: Some("x".into()), keywords: Some(vec!["acme".into()]), popup: None })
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
                .map(|i| PublishedItem { id: i.to_string(), title: format!("Invoice {i} for customer {m}-{}", i * 7), subtitle: Some("x".into()), keywords: Some(vec!["acme".into()]), popup: None })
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
