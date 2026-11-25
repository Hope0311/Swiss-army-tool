//! Phase 3 scripted checks (alerts, typed commands, the four pop-ups by keyboard, Contacts with 5,000 people, missed reminders).
//! Only runs under OK_AUTOTEST. Results are `UI PASS|FAIL | name | detail` lines (the same format the `ui` mode counts) and
//! `P3 ...` measurement lines.

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::{
    autotest::{clear_key, epoch_ms, eval_in, labels, median, sleep, store_value, wait_for, wait_log},
    commands, host,
    sched::{self, Job},
    search::PublishedItem,
    state::{lock, Core},
    store, windows,
};

fn check(core: &Core, name: &str, pass: bool, detail: impl AsRef<str>) {
    core.log(&format!("UI {} | {name} | {}", if pass { "PASS" } else { "FAIL" }, detail.as_ref()));
}

fn fpath(core: &Core, module: &str, file: &str) -> PathBuf {
    store::files_dir(&core.root, module).join(file)
}
fn read(core: &Core, module: &str, file: &str) -> String {
    fs::read_to_string(fpath(core, module, file)).unwrap_or_default()
}
fn write(core: &Core, module: &str, file: &str, text: &str) {
    let p = fpath(core, module, file);
    let _ = fs::create_dir_all(p.parent().unwrap());
    let _ = fs::write(p, text);
}

/// Wait until a file of a module satisfies `pred`; returns the epoch time (ms) it was first seen, or None.
fn wait_file(core: &Core, module: &str, file: &str, pred: &dyn Fn(&str) -> bool, max_ms: u64) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        if pred(&read(core, module, file)) {
            return Some(epoch_ms());
        }
        sleep(4);
    }
    None
}

fn log_text(core: &Core) -> String {
    fs::read_to_string(core.root.join("core-log.txt")).unwrap_or_default()
}
fn count_log(core: &Core, needle: &str) -> usize {
    log_text(core).lines().filter(|l| l.contains(needle)).count()
}
/// The epoch time (ms) printed at the end of the last log line containing `marker`.
fn last_epoch(core: &Core, marker: &str) -> Option<f64> {
    let t = log_text(core);
    let line = t.lines().rev().find(|l| l.contains(marker))?;
    line.rsplit("epoch ").next()?.trim().parse::<f64>().ok()
}
/// A click time sent from the alert page through `alert_ready` (Date.now() modulo 4e9), turned back into an epoch time near `near`.
fn click_epoch(core: &Core, near: f64) -> Option<f64> {
    let t = log_text(core);
    let n = t.lines().rev().find_map(|l| {
        let rest = l.split("ALERT-DRAWN ").nth(1)?;
        let v: f64 = rest.split_whitespace().next()?.parse().ok()?;
        (v > 100_000_000.0 && v < 4_000_000_000.0).then_some(v)
    })?;
    Some(near - (near - n).rem_euclid(4_000_000_000.0))
}

fn job(id: &str, title: &str, at: i64, repeat: &str) -> Job {
    Job {
        id: id.into(),
        at,
        anchor: at,
        repeat: repeat.into(),
        title: title.into(),
        body: String::new(),
        actions: vec![sched::Action { id: "done".into(), label: "Done".into() }],
        snooze: vec![10, 60],
        snoozed: None,
    }
}

fn clipboard(app: &AppHandle) -> String {
    app.clipboard().read_text().unwrap_or_default()
}

/// Wait (up to `max_ms`) until the clipboard says exactly `want`; returns what it holds at the end.
fn clipboard_becomes(app: &AppHandle, want: &str, max_ms: u64) -> String {
    let t = Instant::now();
    loop {
        let c = clipboard(app);
        if c == want || t.elapsed() > Duration::from_millis(max_ms) {
            return c;
        }
        sleep(25);
    }
}

fn popup_visible(app: &AppHandle) -> bool {
    app.get_window("popup").and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

const READY_HOOK: &str = r#"(()=>{const el=document.querySelector(__SEL__);
  const arm=()=>{const loop=()=>{if(document.activeElement===el&&!document.hidden){ok.storage.set("bench-ready",Date.now());return;}requestAnimationFrame(loop);};loop();};
  document.addEventListener("visibilitychange",()=>{if(!document.hidden)arm();});window.addEventListener("focus",arm);})()"#;

/// A quick-pop-up opens fast once it exists: time from `show_module_popup` to the text box having the cursor.
fn popup_ready(app: &AppHandle, core: &Core, module: &str, selector: &str) {
    let label = format!("mod-{module}_u_quick");
    let t_first = epoch_ms();
    let _ = host::show_module_popup(app, module, "quick");
    let first = wait_for(core, module, "bench-ready", 100).is_some();
    core.log(&format!("P3 {module} pop-up first creation returned after {:.0} ms (hook armed afterwards: {first})", epoch_ms() - t_first));
    sleep(1800);
    eval_in(app, &label, &READY_HOOK.replace("__SEL__", &json!(selector).to_string()));
    host::hide_popup(app);
    sleep(700);
    let mut ready = vec![];
    for _ in 0..6 {
        clear_key(core, module, "bench-ready");
        let t = epoch_ms();
        let _ = host::show_module_popup(app, module, "quick");
        if let Some(Value::Number(n)) = wait_for(core, module, "bench-ready", 3000) {
            ready.push(n.as_f64().unwrap_or(0.0) - t);
        }
        sleep(250);
        host::hide_popup(app);
        sleep(600);
    }
    let worst = ready.iter().cloned().fold(0.0, f64::max);
    let med = median(&mut ready);
    core.log(&format!("P3-MEASURE {module} shortcut to pop-up ready (after first use): median {med:.0} ms, worst {worst:.0} ms over {} tries", ready.len()));
    check(core, &format!("{module}: the pop-up is ready (cursor in the box) in under 150 ms after first use"), !ready.is_empty() && med < 150.0, format!("median {med:.0} ms, worst {worst:.0} ms"));
}

// ---------------------------------------------------------------- typed commands

fn typed_commands(app: &AppHandle, core: &Core) {
    // a fresh hidden window is needed for the first one
    let t = Instant::now();
    let r = host::run_headless(app, "reminders", "remind", "in 20m check booking".into());
    let seen = wait_file(core, "reminders", "reminders.json", &|s| s.contains("check booking"), 5000);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    sleep(300);
    let has_job = sched::list(core, "reminders").iter().any(|j| j.title == "check booking" && j.id.starts_with("r:") && j.at > sched::now_ms() + 19 * 60_000);
    check(core, "r in 20m check booking: a reminder is saved and scheduled for 20 minutes ahead", seen.is_some() && has_job, format!("{ms:.0} ms (first typed command, hidden window created) {r:?}, job scheduled: {has_job}"));
    core.log(&format!("P3-MEASURE typed command r (first, cold): {ms:.0} ms to saved"));
    sleep(1200);

    let t = Instant::now();
    let _ = host::run_headless(app, "reminders", "remind", "tomorrow 9am send report".into());
    let seen = wait_file(core, "reminders", "reminders.json", &|s| s.contains("send report"), 5000);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    core.log(&format!("P3-MEASURE typed command r (warm): {ms:.0} ms to saved"));
    check(core, "r tomorrow 9am send report: saved in under 500 ms", seen.is_some() && ms < 500.0, format!("{ms:.0} ms"));
    sleep(1200);

    let t = Instant::now();
    let _ = host::run_headless(app, "reminders", "timer", "10 tea".into());
    let seen = wait_file(core, "reminders", "reminders.json", &|s| s.contains("\"label\": \"tea\""), 5000);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    sleep(300);
    let tj = sched::list(core, "reminders").into_iter().find(|j| j.title == "Timer done: tea");
    let right = tj.as_ref().is_some_and(|j| (j.at - sched::now_ms() - 600_000).abs() < 5000);
    core.log(&format!("P3-MEASURE typed command t: {ms:.0} ms to saved"));
    check(core, "t 10 tea: a 10-minute timer is started and scheduled (alert says “Timer done: tea”)", seen.is_some() && right && ms < 500.0, format!("{ms:.0} ms, job: {:?}", tj.map(|j| (j.title, j.at - sched::now_ms()))));
    sleep(1200);

    let t = Instant::now();
    let _ = host::run_headless(app, "todo", "add-task", "send report fri".into());
    let seen = wait_file(core, "todo", "todo.json", &|s| s.contains("send report"), 5000);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let v: Value = serde_json::from_str(&read(core, "todo", "todo.json")).unwrap_or(Value::Null);
    let due = v["tasks"].as_array().and_then(|a| a.iter().find(|t| t["title"] == "send report")).and_then(|t| t["due"].as_str().map(String::from));
    let friday = due.as_deref().and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).is_some_and(|d| chrono::Datelike::weekday(&d) == chrono::Weekday::Fri);
    core.log(&format!("P3-MEASURE typed command td: {ms:.0} ms to saved"));
    check(core, "td send report fri: a task is added with a due date on a Friday", seen.is_some() && friday && ms < 500.0, format!("{ms:.0} ms, due {due:?}"));
    sleep(1500);
}

// ---------------------------------------------------------------- the four pop-ups, by keyboard

fn seed_people(app: &AppHandle, core: &Core) {
    let contacts = json!({"version":1,"contacts":[
        {"id":"c1","name":"Ali Hassan","company":"Acme Sdn Bhd","department":"","title":"Manager","relationship":"Client","phone":"012-345 6789","email":"ali@acme.my","remark":""},
        {"id":"c2","name":"Mei Ling","company":"Beta Trading","department":"Sales","title":"","relationship":"Supplier","phone":"","email":"mei@beta.my","remark":""}]});
    write(core, "contacts", "contacts.json", &serde_json::to_string_pretty(&contacts).unwrap());
    if let Some(m) = core.active_manifest("contacts") {
        let rows = json!([{"name":"Ali Hassan","company":"Acme Sdn Bhd","email":"ali@acme.my"},{"name":"Mei Ling","company":"Beta Trading","email":"mei@beta.my"}]);
        let r = crate::share::publish(core, &m, "people", &rows);
        core.log(&format!("P3 shared people published: {r:?}"));
    }
    let templates = json!({"version":1,"templates":[
        {"id":"t1","title":"Thanks reply","category":"Sales","body":"Dear {name} from {company},\nThanks for your message. {date}","keyword":"thx","used":0,"lastUsed":0},
        {"id":"t2","title":"Plain note","category":"","body":"Nothing to fill in. {date}","keyword":"","used":0,"lastUsed":0}]});
    write(core, "templates", "templates.json", &serde_json::to_string_pretty(&templates).unwrap());
    let _ = app;
}

const REMINDER_POPUP: &str = r#"(async()=>{const i=document.getElementById('reminder-input');i.focus();i.value='3pm call Ahmad via popup';i.dispatchEvent(new Event('input',{bubbles:true}));
  await new Promise(r=>setTimeout(r,250));const pv=document.getElementById('preview');await ok.storage.set('p3-preview',pv?pv.textContent:null);
  i.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));})()"#;
const TODO_POPUP: &str = r#"(async()=>{const i=document.getElementById('quick-input');i.focus();i.value='popup task fri';i.dispatchEvent(new Event('input',{bubbles:true}));
  await new Promise(r=>setTimeout(r,250));const u=document.getElementById('understood');await ok.storage.set('p3-understood',u?u.textContent:null);
  i.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));})()"#;
const TEMPLATE_PICK: &str = r#"(async()=>{window.addEventListener('error',e=>ok.storage.set('p3-err',String(e.message)));
  const p=document.getElementById('picker');p.focus();p.value='thanks';p.dispatchEvent(new Event('input',{bubbles:true}));
  await new Promise(r=>setTimeout(r,250));
  const rows=document.querySelectorAll('.r').length;const sel=document.querySelectorAll('.r.sel').length;
  const ok1=p.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}));
  await new Promise(r=>setTimeout(r,300));
  await ok.storage.set('p3-pick',JSON.stringify({rows,sel,notPrevented:ok1,fill:!!document.querySelector('.fill')}));})()"#;
const TEMPLATE_FILL: &str = r#"(async()=>{const ins=[...document.querySelectorAll('.fill input')];await ok.storage.set('p3-fields',ins.length);
  ins[0].focus();ins[0].value='ali hassan';ins[0].dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,250));
  await ok.storage.set('p3-company',ins[1]?ins[1].value:null);
  document.querySelector('.fill').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));})()"#;
const CONTACT_FIND: &str = r#"(async()=>{const f=document.getElementById('finder');f.focus();f.value='ali';f.dispatchEvent(new Event('input',{bubbles:true}));
  await new Promise(r=>setTimeout(r,250));const k=__KEY__;f.dispatchEvent(new KeyboardEvent('keydown',Object.assign({bubbles:true},k)));})()"#;

fn popups(app: &AppHandle, core: &Core) {
    seed_people(app, core);
    host::hide_popup(app);

    // each shortcut's pop-up is registered with the keys the brief asks for
    let rows = crate::hotkeys::rows(core);
    for (key, accel) in [("reminders:quick", "Ctrl+Alt+R"), ("todo:quick", "Ctrl+Alt+D"), ("templates:quick", "Ctrl+Alt+T"), ("contacts:quick", "Ctrl+Alt+C")] {
        let r = rows.iter().find(|r| r.key == key);
        check(core, &format!("{accel} is registered for {key}"), r.is_some_and(|r| r.accel == accel && r.error.is_none()), format!("{:?}", r.map(|r| (&r.accel, &r.error))));
    }

    // the permission prompt uses plain words for the new permissions and for reading Contacts' data
    let infos = core.module_infos();
    let words = |id: &str, want: &str| infos.iter().find(|m| m.id == id).is_some_and(|m| m.permissions.iter().any(|p| p.text == want));
    check(core, "the permission prompt for Reminders says “Show reminders and alerts at times it sets, even when OfficeKit is in the background”", words("reminders", "Show reminders and alerts at times it sets, even when OfficeKit is in the background"), "wording from the module list the prompt draws");
    check(core, "the permission prompt for Templates says “Read names, companies and emails from Contacts”", words("templates", "Read names, companies and emails from Contacts"), "the reading of another module's data is shown like a permission");
    check(core, "the permission prompt for Contacts says “Start an email in your email app”", words("contacts", "Start an email in your email app"), "wording from the module list the prompt draws");

    // Reminders
    clear_key(core, "reminders", "p3-preview");
    let _ = host::show_module_popup(app, "reminders", "quick");
    sleep(1500);
    eval_in(app, "mod-reminders_u_quick", REMINDER_POPUP);
    let seen = wait_file(core, "reminders", "reminders.json", &|s| s.contains("call Ahmad via popup"), 4000);
    let preview = wait_for(core, "reminders", "p3-preview", 1500).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    check(core, "Ctrl+Alt+R pop-up: typing “3pm call Ahmad via popup” shows the time and Enter saves it", seen.is_some() && preview.contains("3:00 PM"), format!("preview “{preview}”"));
    sleep(1100);
    check(core, "Ctrl+Alt+R pop-up: it closes by itself after saving", !popup_visible(app), "popup window hidden");
    let _ = host::show_module_popup(app, "reminders", "quick");
    sleep(500);
    eval_in(app, "mod-reminders_u_quick", "window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))");
    sleep(500);
    check(core, "Ctrl+Alt+R pop-up: Esc closes it", !popup_visible(app), "popup window hidden");

    // To-do
    clear_key(core, "todo", "p3-understood");
    let _ = host::show_module_popup(app, "todo", "quick");
    sleep(1500);
    eval_in(app, "mod-todo_u_quick", TODO_POPUP);
    let seen = wait_file(core, "todo", "todo.json", &|s| s.contains("popup task"), 4000);
    let understood = wait_for(core, "todo", "p3-understood", 1500).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    check(core, "Ctrl+Alt+D pop-up: typing “popup task fri” shows what was understood and Enter adds the task", seen.is_some() && understood.starts_with("Due ") && (understood.contains("Fri") || understood.contains("tomorrow") || understood.contains("today")), format!("understood “{understood}”"));
    sleep(1100);
    host::hide_popup(app);

    // Templates: pick, fill (company suggested from Contacts), copy
    clear_key(core, "templates", "p3-company");
    clear_key(core, "templates", "last-copy-ms");
    let _ = host::show_module_popup(app, "templates", "quick");
    sleep(1800);
    eval_in(app, "mod-templates_u_quick", "ok.share.get('contacts/people').then(r=>ok.storage.set('p3-people',JSON.stringify(r)),e=>ok.storage.set('p3-people','ERROR '+e.code+' '+e.message))");
    let seen_people = wait_for(core, "templates", "p3-people", 2000);
    core.log(&format!("P3 Templates reads the people Contacts shares: {seen_people:?}"));
    eval_in(app, "mod-templates_u_quick", TEMPLATE_PICK);
    let picked = wait_for(core, "templates", "p3-pick", 4000);
    core.log(&format!("P3 Templates picker after typing and Enter: {picked:?}"));
    eval_in(app, "mod-templates_u_quick", "ok.storage.set('p3-dom',document.body.innerText.replace(/\\s+/g,' ').slice(0,160))");
    core.log(&format!("P3 Templates pop-up shows: {:?}; pick: {:?}; errors: {:?}", wait_for(core, "templates", "p3-dom", 1500), store_value(core, "templates", "p3-pick"), store_value(core, "templates", "p3-err")));
    eval_in(app, "mod-templates_u_quick", TEMPLATE_FILL);
    let company = wait_for(core, "templates", "p3-company", 3000).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let copy_ms = wait_for(core, "templates", "last-copy-ms", 3000).and_then(|v| v.as_f64()).unwrap_or(-1.0);
    let want = "Dear ali hassan from Acme Sdn Bhd,
Thanks for your message.";
    let t = Instant::now();
    while !clipboard(app).starts_with(want) && t.elapsed() < Duration::from_millis(2500) {
        sleep(25);
    }
    let clip = clipboard(app);
    check(
        core,
        "Ctrl+Alt+T pop-up: pick a template, type a known name, the company is filled in from Contacts, Enter copies",
        company == "Acme Sdn Bhd" && clip.starts_with("Dear ali hassan from Acme Sdn Bhd,\nThanks for your message."),
        format!("company “{company}”, clipboard “{}”", clip.replace('\n', "\\n")),
    );
    core.log(&format!("P3-MEASURE template filled to copied (the copy call): {copy_ms:.0} ms"));
    check(core, "a filled template is copied in under 100 ms", copy_ms >= 0.0 && copy_ms < 100.0, format!("{copy_ms:.0} ms"));
    sleep(900);
    // choosing a template in Quick Search opens its fill form in the pop-up
    let _ = lock(&core.search).publish("templates", vec![PublishedItem { id: "tpl:t1".into(), title: "Thanks reply".into(), subtitle: None, keywords: None, popup: Some("quick".into()) }]);
    let r = commands::run_item(app, "templates", "tpl:t1");
    sleep(1500);
    clear_key(core, "templates", "p3-fields");
    eval_in(app, "mod-templates_u_quick", "(async()=>{await ok.storage.set('p3-fields',document.querySelectorAll('.fill input').length)})()");
    let fields = wait_for(core, "templates", "p3-fields", 2000).and_then(|v| v.as_i64()).unwrap_or(-1);
    check(core, "choosing a template in Quick Search opens its fill form in the pop-up (2 blanks: name, company)", r.is_ok() && fields == 2, format!("{r:?}, blanks {fields}"));
    host::hide_popup(app);
    sleep(500);

    // Contacts: Enter copies the email, Ctrl+P the phone, Ctrl+Enter starts an email
    let one = |key: &str, name: &str, expect: &dyn Fn() -> bool| {
        let _ = host::show_module_popup(app, "contacts", "quick");
        sleep(1500);
        eval_in(app, "mod-contacts_u_quick", &CONTACT_FIND.replace("__KEY__", key));
        sleep(300);
        let pass = expect();
        check(core, name, pass, format!("clipboard “{}”", clipboard(app)));
        host::hide_popup(app);
        sleep(400);
    };
    one(r#"{key:'Enter'}"#, "Ctrl+Alt+C pop-up: type “ali”, Enter copies the email", &|| clipboard_becomes(app, "ali@acme.my", 2500) == "ali@acme.my");
    one(r#"{key:'p',ctrlKey:true}"#, "Ctrl+Alt+C pop-up: Ctrl+P copies the phone number", &|| clipboard_becomes(app, "012-345 6789", 2500) == "012-345 6789");
    one(r#"{key:'Enter',ctrlKey:true}"#, "Ctrl+Alt+C pop-up: Ctrl+Enter starts an email to the contact", &|| wait_log(core, "EMAIL-OPEN contacts mailto:ali@acme.my", 2500));

    for (m, sel) in [("reminders", "#reminder-input"), ("todo", "#quick-input"), ("templates", "#picker"), ("contacts", "#finder")] {
        popup_ready(app, core, m, sel);
    }
}

// ---------------------------------------------------------------- Contacts with 5,000 people

const CONTACT_SEARCH_BENCH: &str = r#"(async()=>{const el=document.getElementById('contact-search');
  const qs=["a","al","ali","ali h","person","person 12","company 7","012-100","zzz","","lastname","per","pers","perso","person 4999","acme","mei","m"];
  const work=[],frame=[],counts=[];
  for(const q of qs){const t=performance.now();el.value=q;el.dispatchEvent(new Event('input',{bubbles:true}));
    await Promise.resolve();void document.body.offsetHeight;work.push(performance.now()-t);
    await new Promise(r=>requestAnimationFrame(()=>r()));await new Promise(r=>setTimeout(r,0));frame.push(performance.now()-t);
    counts.push(document.querySelectorAll('.list .item').length);await new Promise(r=>setTimeout(r,20));}
  el.value="";el.dispatchEvent(new Event('input',{bubbles:true}));
  const s=a=>{a.sort((x,y)=>x-y);return {median:+a[a.length>>1].toFixed(2),p95:+a[Math.floor(a.length*0.95)].toFixed(2),max:+a[a.length-1].toFixed(2)}};
  await ok.storage.set('bench-csearch',{n:qs.length,work:s(work),frame:s(frame),counts});})()"#;

fn seed_contacts_5000(core: &Core) {
    let mut rows = vec![];
    for i in 0..5000 {
        rows.push(json!({"id":format!("p{i}"),"name":format!("Person {i} Lastname{}", i*7),"company":format!("Company {}", i % 300),"department":"Ops","title":"Officer","relationship":"Client","phone":format!("012-{}", 1_000_000 + i),"email":format!("person{i}@company{}.my", i % 300),"remark":"some remark text about this contact"}));
    }
    write(core, "contacts", "contacts.json", &serde_json::to_string(&json!({"version":1,"contacts":rows})).unwrap());
}

fn contacts_5000(app: &AppHandle, core: &Core) {
    seed_contacts_5000(core);
    host::destroy_module(app, "contacts");
    let _ = windows::ensure_main(app);
    sleep(2500);
    let t0 = Instant::now();
    let r = host::open_page(app, "contacts", None);
    let _ = tauri::Emitter::emit_to(app, "main", "navigate", json!({ "kind": "module", "id": "contacts", "label": "mod-contacts" }));
    let ready = wait_log(core, "READY mod-contacts", 20000);
    core.log(&format!("P3-MEASURE Contacts (5,000 people) first open to ready: {:.0} ms {r:?} ready={ready}", t0.elapsed().as_secs_f64() * 1000.0));
    sleep(3000);
    clear_key(core, "contacts", "bench-csearch");
    eval_in(app, "mod-contacts", CONTACT_SEARCH_BENCH);
    match wait_for(core, "contacts", "bench-csearch", 30000) {
        Some(v) => {
            let med = v["frame"]["median"].as_f64().unwrap_or(-1.0);
            let worst = v["frame"]["max"].as_f64().unwrap_or(-1.0);
            core.log(&format!("P3-MEASURE Contacts search keystroke to list updated (5,000 contacts): {v}"));
            check(core, "Contacts: searching 5,000 contacts updates the list in under 50 ms per keystroke", med >= 0.0 && med < 50.0 && worst < 100.0, format!("median {med} ms, worst {worst} ms"));
        }
        None => check(core, "Contacts: searching 5,000 contacts", false, "the page never reported"),
    }
    sleep(1500);
}

// ---------------------------------------------------------------- alerts

fn find_card(card: &str, button: &str) -> String {
    format!(
        "(async()=>{{const card=[...document.querySelectorAll('.card')].find(c=>c.querySelector('.title')&&c.querySelector('.title').textContent.includes({}));if(!card)return;\
const b=[...card.querySelectorAll('button')].find(x=>x.textContent.trim().startsWith({}));if(!b)return;\
await window.__TAURI_INTERNALS__.invoke('alert_ready',{{shown:Date.now()%4000000000}});b.click();}})()",
        json!(card),
        json!(button)
    )
}

const ALERT_PROBE: &str = r#"(async()=>{const cards=document.querySelectorAll('.card');const first=[...cards].find(c=>c.textContent.includes('bench done'));
  const labels=first?[...first.querySelectorAll('button')].map(b=>b.textContent.trim()):[];
  const want=['Done','Snooze 10 min','Snooze 1 hour','Dismiss'];const same=want.length===labels.length&&want.every((w,i)=>w===labels[i]);
  await window.__TAURI_INTERNALS__.invoke('alert_ready',{shown:2000000+cards.length*100+(same?4:labels.length)});})()"#;

fn alerts(app: &AppHandle, core: &Core) {
    // OfficeKit closed to the tray; Reminders not open
    host::destroy_parent(app, "main");
    if let Some(w) = app.get_window("main") {
        let _ = w.destroy();
    }
    host::destroy_module(app, "reminders");
    sleep(1000);
    let t1 = sched::now_ms() + 6000;
    let mk = |id: &str, text: &str, repeat: &str| json!({"id":id,"text":text,"due":t1,"anchor":t1,"repeat":repeat,"done":false,"created":t1-1000});
    let file = json!({"version":1,"reminders":[mk("bd1","bench done","none"),mk("bs1","bench snooze","none"),mk("br1","bench repeat","daily")],"timers":[]});
    write(core, "reminders", "reminders.json", &serde_json::to_string_pretty(&file).unwrap());
    for (id, text, rep) in [("bd1", "bench done", "none"), ("bs1", "bench snooze", "none"), ("br1", "bench repeat", "daily")] {
        let _ = sched::set(app, core, "reminders", job(&format!("r:{id}"), text, t1, rep));
    }
    let before = count_log(core, "ALERT-FIRE");
    wait_log(core, &format!("ALERT-FIRE 3 alerts"), 20000);
    let fire = last_epoch(core, "ALERT-FIRE 3 alerts").unwrap_or(0.0);
    let fired_new = count_log(core, "ALERT-FIRE") > before;
    wait_log(core, "ALERT-DRAWN 3 epoch", 10000);
    let drawn = last_epoch(core, "ALERT-DRAWN 3 epoch").unwrap_or(0.0);
    core.log(&format!("P3-MEASURE alert: fired {:.0} ms after the due time; drawn on screen {:.0} ms after the due time and {:.0} ms after the core fired it (Reminders not open, main window closed to the tray)", fire - t1 as f64, drawn - t1 as f64, drawn - fire));
    check(core, "a reminder due while Reminders isn't open and the main window is closed to the tray fires within 1 s", fired_new && fire - (t1 as f64) < 1000.0, format!("{:.0} ms after the due time", fire - t1 as f64));
    check(core, "the alert is on screen under 300 ms after the core fired it, and within 1 s of the due time", drawn > 0.0 && drawn - fire < 300.0 && drawn - (t1 as f64) < 1000.0, format!("{:.0} ms after firing, {:.0} ms after due", drawn - fire, drawn - t1 as f64));
    check(core, "three alerts at once are stacked in one alert window", app.get_window("alert").and_then(|w| w.is_visible().ok()) == Some(true) && lock(&core.sched).alerts.len() == 3, format!("{} alerts", lock(&core.sched).alerts.len()));
    eval_in(app, "alert", ALERT_PROBE);
    let probed = wait_log(core, "ALERT-DRAWN 2000304 epoch", 3000);
    check(core, "each alert shows Done, Snooze 10 min, Snooze 1 hour and Dismiss", probed, "3 cards; the first card's buttons are exactly those four");

    // Snooze (core only)
    let n0 = count_log(core, "ALERT-ANSWER");
    eval_in(app, "alert", &find_card("bench snooze", "Snooze 10"));
    wait_log_count(core, "ALERT-ANSWER", n0 + 1, 4000);
    let ans = last_epoch(core, "ALERT-ANSWER").unwrap_or(0.0);
    let click = click_epoch(core, ans).unwrap_or(0.0);
    let snoozed = sched::list(core, "reminders").into_iter().find(|j| j.id == "r:bs1").and_then(|j| j.snoozed).unwrap_or(0);
    let from_now = snoozed - sched::now_ms();
    core.log(&format!("P3-MEASURE Snooze (core only): {:.0} ms from the click to the core having snoozed it", ans - click));
    check(core, "Snooze 10 min: the core snoozes it by itself, in under 100 ms, without waking Reminders", ans - click < 100.0 && (from_now - 600_000).abs() < 5000 && lock(&core.host).views.values().all(|v| v.module != "reminders"), format!("{:.0} ms; due again in {:.1} min", ans - click, from_now as f64 / 60000.0));

    // Done: wakes the module's hidden page, which marks the reminder done
    let n0 = count_log(core, "ALERT-ANSWER");
    eval_in(app, "alert", &find_card("bench done", "Done"));
    wait_log_count(core, "ALERT-ANSWER", n0 + 1, 4000);
    let ans = last_epoch(core, "ALERT-ANSWER").unwrap_or(0.0);
    let click = click_epoch(core, ans).unwrap_or(0.0);
    let saw = wait_file(
        core,
        "reminders",
        "reminders.json",
        &|s| serde_json::from_str::<Value>(s).ok().is_some_and(|v| v["reminders"].as_array().is_some_and(|a| a.iter().any(|r| r["id"] == "bd1" && r["done"] == true))),
        5000,
    );
    let ms = saw.map(|e| e - click).unwrap_or(-1.0);
    core.log(&format!("P3-MEASURE Done (wakes the hidden page): {ms:.0} ms from the click to the reminder saved as done"));
    check(core, "Done on an alert wakes Reminders' hidden page and marks the reminder done in under 500 ms", saw.is_some() && ms < 500.0, format!("{ms:.0} ms"));
    check(core, "…and the finished one-off job is gone from the schedule", !sched::list(core, "reminders").iter().any(|j| j.id == "r:bd1"), "r:bd1 not scheduled");

    // Dismiss on a repeating reminder: it moves to its next time, and is not marked done
    let n0 = count_log(core, "ALERT-ANSWER");
    eval_in(app, "alert", &find_card("bench repeat", "Dismiss"));
    wait_log_count(core, "ALERT-ANSWER", n0 + 1, 4000);
    sleep(300);
    let next = sched::list(core, "reminders").into_iter().find(|j| j.id == "r:br1").map(|j| j.at).unwrap_or(0);
    let hrs = (next - sched::now_ms()) as f64 / 3_600_000.0;
    check(core, "Dismiss on a repeating reminder moves it to its next time (tomorrow)", hrs > 12.0 && hrs < 36.0, format!("next in {hrs:.1} hours"));
    sleep(500);
    check(core, "when every alert is answered the alert window goes away", app.get_window("alert").and_then(|w| w.is_visible().ok()) != Some(true) && lock(&core.sched).alerts.is_empty(), "alert window hidden");
    let snoozed_back = sched::list(core, "reminders").iter().filter(|j| j.snoozed.is_some()).count();
    check(core, "the snoozed reminder stays scheduled (the module is never needed for snoozing)", snoozed_back == 1, format!("{snoozed_back} snoozed job"));
    core.log(&format!("P3 webviews after the alert tests: {:?}", labels(app)));
}

fn wait_log_count(core: &Core, needle: &str, n: usize, max_ms: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(max_ms) {
        if count_log(core, needle) >= n {
            return true;
        }
        sleep(3);
    }
    false
}

/// Everything above, in an order where the main window is only closed (for the alert test) at the end.
pub fn everyday(app: &AppHandle, core: &Core) {
    typed_commands(app, core);
    popups(app, core);
    contacts_5000(app, core);
    alerts(app, core);
    core.log("P3-DONE");
}

// ---------------------------------------------------------------- missed reminders after a restart

/// Run 1 of 2: schedule four jobs for an hour ahead (the harness then moves them into the past in the saved file) and leave.
pub fn seed(app: &AppHandle, core: &Core) {
    let at = sched::now_ms() + 3_600_000;
    for (module, id, title, rep) in [("reminders", "r:m1", "Call the supplier", "none"), ("reminders", "r:m2", "Send the invoice", "none"), ("todo", "task:m3", "File the report", "none"), ("reminders", "r:m4", "Daily stand-up", "daily")] {
        let _ = sched::set(app, core, module, job(id, title, at, rep));
    }
    core.log("P3 seeded four jobs");
    sleep(800);
    app.exit(0);
}

/// Run 2 of 2: OfficeKit starts with jobs that came due while it wasn't running. One grouped alert; repeating ones aren't shown once per missed day.
pub fn missed(app: &AppHandle, core: &Core) {
    let got = wait_log(core, "ALERT-DRAWN", 15000);
    sleep(500);
    let views = sched::alert_views(core);
    let first = views.first();
    check(
        core,
        "missed reminders after a restart: ONE alert, “You missed 4 reminders”, listing all four",
        got && views.len() == 1 && first.is_some_and(|a| a.title == "You missed 4 reminders" && a.missed.len() == 4),
        format!("{} alert(s): {:?}", views.len(), first.map(|a| (&a.title, a.missed.iter().map(|m| m.title.clone()).collect::<Vec<_>>()))),
    );
    let n0 = count_log(core, "ALERT-ANSWER");
    eval_in(app, "alert", "(async()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Dismiss');if(b)b.click();})()");
    wait_log_count(core, "ALERT-ANSWER", n0 + 1, 4000);
    sleep(400);
    let rem = sched::list(core, "reminders");
    let daily = rem.iter().find(|j| j.id == "r:m4");
    let one_offs_gone = !rem.iter().any(|j| j.id == "r:m1" || j.id == "r:m2") && sched::list(core, "todo").is_empty();
    let hrs = daily.map(|j| (j.at - sched::now_ms()) as f64 / 3_600_000.0).unwrap_or(-1.0);
    check(core, "dismissing the missed alert clears the one-offs and moves the daily one to its next time (not once per missed day)", one_offs_gone && hrs > 0.0 && hrs < 25.0 && sched::alert_views(core).is_empty(), format!("daily next in {hrs:.1} h, one-offs gone: {one_offs_gone}"));
    core.log("P3-DONE");
}

// ---------------------------------------------------------------- memory and idle

/// 50 scheduled jobs across two modules, everything closed: the harness measures memory and CPU while this waits.
pub fn idle50(app: &AppHandle, core: &Core, stage: &dyn Fn(&str, u64)) {
    let at = sched::now_ms() + 86_400_000;
    for i in 0..50 {
        let (m, id) = if i % 2 == 0 { ("reminders", format!("r:idle{i}")) } else { ("todo", format!("task:idle{i}")) };
        let _ = sched::set(app, core, m, job(&id, &format!("Idle job {i}"), at + i as i64 * 60_000, "none"));
    }
    core.log(&format!("P3 {} jobs scheduled, nothing open: {:?}", sched::list(core, "reminders").len() + sched::list(core, "todo").len(), labels(app)));
    stage("idle50", 25000);
}

/// Open each module in turn so the harness can sample memory with exactly one of them open.
pub fn memory(app: &AppHandle, core: &Core, stage: &dyn Fn(&str, u64)) {
    let _ = host::ensure_popup(app);
    seed_people(app, core);
    stage("idle", 3000);
    for m in ["reminders", "todo", "templates", "contacts"] {
        let _ = host::open_page(app, m, None);
        let _ = tauri::Emitter::emit_to(app, "main", "navigate", json!({ "kind": "module", "id": m, "label": format!("mod-{m}") }));
        wait_log(core, &format!("READY mod-{m}"), 15000);
        stage(&format!("{m}-open"), 2500);
        host::destroy_module(app, m);
        sleep(1500);
    }
    seed_contacts_5000(core);
    let _ = host::open_page(app, "contacts", None);
    let _ = tauri::Emitter::emit_to(app, "main", "navigate", json!({ "kind": "module", "id": "contacts", "label": "mod-contacts" }));
    wait_log(core, "READY mod-contacts", 15000);
    stage("contacts5000-open", 4000);
    host::destroy_module(app, "contacts");
    sleep(1000);
    stage("done", 500);
}

// ---------------------------------------------------------------- a real mouse click on an alert

/// Shows an alert, works out where its "Snooze 10 min" button is on the screen and asks the harness (which owns the mouse) to click there.
pub fn click(app: &AppHandle, core: &Core) {
    host::destroy_parent(app, "main");
    if let Some(w) = app.get_window("main") {
        let _ = w.destroy();
    }
    sleep(800);
    let _ = sched::set(app, core, "reminders", job("r:click", "real mouse click test", sched::now_ms() + 3000, "none"));
    wait_log(core, "ALERT-DRAWN 1 epoch", 15000);
    sleep(500);
    eval_in(
        app,
        "alert",
        "(async()=>{const b=[...document.querySelectorAll('.card button')].find(x=>x.textContent.trim().startsWith('Snooze 10'));if(!b)return;const r=b.getBoundingClientRect();await window.__TAURI_INTERNALS__.invoke('alert_ready',{shown:2100000000+Math.round(r.left+r.width/2)*1000+Math.round(r.top+r.height/2)});})()",
    );
    wait_log(core, "ALERT-DRAWN 21", 4000);
    let v = log_text(core).lines().rev().find_map(|l| l.split("ALERT-DRAWN ").nth(1)?.split_whitespace().next()?.parse::<u64>().ok().filter(|v| *v >= 2_100_000_000));
    let Some(v) = v else { return check(core, "a real mouse click on an alert's Snooze button", false, "couldn't find the button") };
    let (cx, cy) = (((v - 2_100_000_000) / 1000) as f64, ((v - 2_100_000_000) % 1000) as f64);
    let Some(win) = app.get_window("alert") else { return check(core, "a real mouse click on an alert's Snooze button", false, "no alert window") };
    let (pos, sf) = (win.inner_position().unwrap_or_default(), win.scale_factor().unwrap_or(1.0));
    let (x, y) = (pos.x as f64 + cx * sf, pos.y as f64 + cy * sf);
    let n0 = count_log(core, "ALERT-ANSWER");
    core.log(&format!("CLICKME {} {}", x.round(), y.round()));
    let answered = wait_log_count(core, "ALERT-ANSWER", n0 + 1, 12000);
    let snoozed = sched::list(core, "reminders").into_iter().find(|j| j.id == "r:click").and_then(|j| j.snoozed).is_some();
    check(core, "a real mouse click on the alert's Snooze 10 min button works (the alert window doesn't take the keyboard focus, and clicks still land)", answered && snoozed, format!("button at screen ({x:.0}, {y:.0}); answered: {answered}, snoozed: {snoozed}"));
    core.log("P3-DONE");
}
