//! Commands for the core's own windows (the shell and the pop-up). Module webviews can never call
//! these: the capabilities don't grant them, AND every command refuses callers whose label starts with `mod-`.

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, Webview};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

use crate::{
    calls, host, hotkeys, sched,
    manifest::{self, Manifest},
    search::{self, Entry, Hit},
    state::{lock, Approval, Core},
    store, windows,
};

type Res<T> = Result<T, String>;

/// Only the shell windows may use the core's commands.
pub fn guard(webview: &Webview) -> Res<()> {
    let l = webview.label();
    if l.starts_with(host::LABEL_PREFIX) || !(l == "main" || l == "popup") {
        return Err("Only OfficeKit itself can do that.".into());
    }
    Ok(())
}

/// Only the core's own alert window may use the alert commands.
fn guard_alert(webview: &Webview) -> Res<()> {
    if webview.label() != "alert" {
        return Err("Only OfficeKit itself can do that.".into());
    }
    Ok(())
}

fn find_manifest(core: &Core, id: &str) -> Res<Manifest> {
    core.module(id).and_then(|r| r.manifest).ok_or_else(|| "That module isn't available (it may be broken).".to_string())
}

fn state_json(core: &Core) -> Value {
    let (theme, idle) = {
        let s = lock(&core.settings);
        (s.theme.clone(), s.idle_minutes)
    };
    let h = lock(&core.host);
    let responding: Vec<String> = h.views.iter().filter(|(_, v)| v.flagged).map(|(_, v)| v.module.clone()).collect();
    let active = h.active.as_ref().and_then(|l| h.views.get(l).map(|v| json!({ "label": l, "id": v.module })));
    drop(h);
    let mut mods = serde_json::to_value(core.module_infos()).unwrap_or(Value::Null);
    if let Some(arr) = mods.as_array_mut() {
        for m in arr {
            if m["status"] == "on" && responding.iter().any(|r| Some(r.as_str()) == m["id"].as_str()) {
                m["status"] = json!("unresponsive");
            }
        }
    }
    json!({
        "root": core.root.to_string_lossy(),
        "portable": core.portable,
        "version": env!("CARGO_PKG_VERSION"),
        "theme": theme,
        "idleMinutes": idle,
        "modules": mods,
        "badges": lock(&core.badges).clone(),
        "hotkeys": hotkeys::rows(core),
        "active": active,
        "autotest": core.autotest,
    })
}

#[tauri::command]
pub async fn core_state(app: AppHandle, webview: Webview) -> Res<Value> {
    guard(&webview)?;
    Ok(state_json(&app.state::<Core>()))
}

fn modules_changed(app: &AppHandle) {
    hotkeys::apply(app);
    // a module switched on or off changes which scheduled alerts may fire
    {
        let core = app.state::<Core>();
        let active: std::collections::HashSet<String> = core.active_manifests().into_iter().map(|m| m.id).collect();
        lock(&core.badges).retain(|id, _| active.contains(id));
        lock(&core.sched).alerts.retain(|a| a.members.iter().all(|(m, _)| active.contains(m)));
    }
    sched::poke(&app.state::<Core>());
    sched::alerts_changed(app);
    let _ = app.emit("modules-changed", ());
}

/// Rescan the module folders; modules that vanished, broke or switched off lose their webviews and Quick Search items.
pub fn reload_modules(app: &AppHandle) -> Value {
    let core = app.state::<Core>();
    let ms = core.rescan();
    let ids: Vec<String> = lock(&core.host).views.values().map(|v| v.module.clone()).collect();
    for id in ids {
        if core.active_manifest(&id).is_none() {
            host::destroy_module(app, &id);
        }
    }
    let live: Vec<String> = lock(&core.search).published.keys().cloned().collect();
    for id in live {
        if core.active_manifest(&id).is_none() {
            lock(&core.search).remove(&id);
        }
    }
    modules_changed(app);
    json!({ "ms": ms, "count": lock(&core.mods).len() })
}

#[tauri::command]
pub async fn modules_reload(app: AppHandle, webview: Webview) -> Res<Value> {
    guard(&webview)?;
    Ok(reload_modules(&app))
}

/// Turn a module on after the user pressed Allow: remember exactly what they approved.
#[tauri::command]
pub async fn module_enable(app: AppHandle, webview: Webview, id: String) -> Res<()> {
    guard(&webview)?;
    let core = app.state::<Core>();
    let m = find_manifest(&core, &id)?;
    {
        let mut s = lock(&core.settings);
        s.approvals.insert(id.clone(), Approval { version: m.version.clone(), permissions: m.grants() });
        s.enabled.insert(id.clone(), true);
    }
    core.save_settings()?;
    modules_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn module_disable(app: AppHandle, webview: Webview, id: String) -> Res<()> {
    guard(&webview)?;
    let core = app.state::<Core>();
    lock(&core.settings).enabled.insert(id.clone(), false);
    core.save_settings()?;
    host::destroy_module(&app, &id);
    lock(&core.search).remove(&id);
    modules_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn module_open(app: AppHandle, webview: Webview, id: String, page: Option<String>) -> Res<Value> {
    guard(&webview)?;
    let core = app.state::<Core>();
    let m = find_manifest(&core, &id)?;
    if core.needs_approval(&m) {
        return Err("needs-approval".into());
    }
    let label = host::open_page(&app, &id, page.as_deref())?;
    Ok(json!({ "label": label }))
}

#[tauri::command]
pub async fn module_hide_all(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    host::hide_pages(&app);
    Ok(())
}

#[tauri::command]
pub async fn module_set_rect(app: AppHandle, webview: Webview, x: f64, y: f64, w: f64, h: f64) -> Res<()> {
    guard(&webview)?;
    host::set_rect(&app, x, y, w, h);
    Ok(())
}

#[tauri::command]
pub async fn modules_modal(app: AppHandle, webview: Webview, open: bool) -> Res<()> {
    guard(&webview)?;
    host::set_modal(&app, open);
    Ok(())
}

#[tauri::command]
pub async fn module_close(app: AppHandle, webview: Webview, label: String) -> Res<()> {
    guard(&webview)?;
    host::destroy(&app, &label);
    Ok(())
}

#[tauri::command]
pub async fn module_wait(app: AppHandle, webview: Webview, label: String) -> Res<()> {
    guard(&webview)?;
    host::wait_more(&app, &label);
    Ok(())
}

#[tauri::command]
pub async fn module_setting_set(app: AppHandle, webview: Webview, id: String, key: String, value: Value) -> Res<Value> {
    guard(&webview)?;
    let core = app.state::<Core>();
    let m = find_manifest(&core, &id)?;
    let def = m.contributes.settings.iter().find(|s| s.key == key).ok_or("That setting doesn't exist.")?;
    let v = manifest::check_setting_value(def, &value)?;
    lock(&core.settings).module_settings.entry(id.clone()).or_default().insert(key.clone(), v.clone());
    core.save_settings()?;
    host::send_to_module(&app, &id, "settings.changed", json!({ "key": key, "value": v }));
    Ok(v)
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, webview: Webview, key: String, value: Value) -> Res<()> {
    guard(&webview)?;
    let core = app.state::<Core>();
    let mut theme_changed: Option<String> = None;
    {
        let mut s = lock(&core.settings);
        match key.as_str() {
            "theme" => {
                let t = value.as_str().unwrap_or("system");
                if !["system", "light", "dark"].contains(&t) {
                    return Err("Theme must be system, light or dark.".into());
                }
                s.theme = t.to_string();
                theme_changed = Some(t.to_string());
            }
            "idleMinutes" => {
                let n = value.as_u64().ok_or("Enter a whole number of minutes.")?;
                if !(1..=240).contains(&n) {
                    return Err("Choose between 1 and 240 minutes.".into());
                }
                s.idle_minutes = n as u32;
            }
            _ => return Err("Unknown setting.".into()),
        }
    }
    core.save_settings()?;
    if let Some(t) = theme_changed {
        host::send_to_all_modules(&app, "theme.changed", json!({ "theme": t }));
    }
    let _ = app.emit("core-settings-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn hotkey_set(app: AppHandle, webview: Webview, key: String, accel: String) -> Res<Value> {
    guard(&webview)?;
    let core = app.state::<Core>();
    {
        let mut s = lock(&core.settings);
        if accel.trim().is_empty() {
            s.hotkeys.remove(&key);
        } else {
            s.hotkeys.insert(key, accel.trim().to_string());
        }
    }
    core.save_settings()?;
    hotkeys::apply(&app);
    Ok(serde_json::to_value(hotkeys::rows(&core)).unwrap_or(Value::Null))
}

// ---------------------------------------------------------------- Quick Search

fn core_entries(core: &Core) -> Vec<(Entry, Option<String>)> {
    let mut v = vec![(search::make_entry("core", "settings", "Open Settings", "OfficeKit"), None)];
    let ids: Vec<String> = lock(&core.mods).iter().map(|m| m.id.clone()).collect();
    for id in ids {
        let Some(m) = core.active_manifest(&id) else { continue };
        for p in &m.contributes.pages {
            let title = if m.contributes.pages.len() > 1 { format!("Open {} - {}", m.name, p.title) } else { format!("Open {}", m.name) };
            v.push((search::make_entry("core", &format!("open:{}", p.id), &title, "OfficeKit"), Some(id.clone())));
        }
        for c in &m.contributes.commands {
            v.push((search::make_entry("command", &c.id, &c.title, &m.name), Some(id.clone())));
        }
    }
    v
}

pub fn query(core: &Core, q: &str, limit: usize) -> Vec<Hit> {
    let local = core_entries(core);
    let names: std::collections::HashMap<String, String> = lock(&core.mods).iter().filter_map(|r| r.manifest.as_ref().map(|m| (m.id.clone(), m.name.clone()))).collect();
    let mut all: Vec<(i32, Hit)> = vec![];
    // "n buy toner": a typed command always comes first
    if let Some((p, text)) = search::parse_typed(q) {
        if let Some(t) = core.prefix_table().0.get(p) {
            all.push((100_000, Hit { kind: "typed".into(), module: Some(t.module.clone()), id: t.command_id.clone(), title: format!("{}: {text}", t.title), subtitle: t.module_name.clone(), text: Some(text.to_string()) }));
        }
    }
    for (s, e, m) in search::rank(local.iter().map(|(e, m)| (e, m.as_deref())), q, limit) {
        all.push((s + 50, Hit { kind: e.kind.into(), module: m.map(String::from), id: e.id.clone(), title: e.title.clone(), subtitle: e.subtitle.clone(), text: None }));
    }
    let idx = lock(&core.search);
    let published = idx.published.iter().flat_map(|(m, v)| v.iter().map(move |e| (e, Some(m.as_str()))));
    for (s, e, m) in search::rank(published, q, limit) {
        let sub = if e.subtitle.is_empty() { m.and_then(|m| names.get(m).cloned()).unwrap_or_default() } else { e.subtitle.clone() };
        all.push((s, Hit { kind: "item".into(), module: m.map(String::from), id: e.id.clone(), title: e.title.clone(), subtitle: sub, text: None }));
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.truncate(limit);
    all.into_iter().map(|(_, h)| h).collect()
}

#[tauri::command]
pub async fn search_query(app: AppHandle, webview: Webview, q: String) -> Res<Vec<Hit>> {
    guard(&webview)?;
    let core = app.state::<Core>();
    Ok(query(&core, &q, 30))
}

/// Choosing a published Quick Search item: open the module's page, or the pop-up the item asked for (the core checks it is a real
/// pop-up of that module). The module hears `command {itemId}` either way.
pub fn run_item(app: &AppHandle, module: &str, id: &str) -> Res<()> {
    let core = app.state::<Core>();
    let popup = lock(&core.search).published.get(module).and_then(|v| v.iter().find(|e| e.id == id)).and_then(|e| e.popup.clone());
    let popup = popup.filter(|p| core.active_manifest(module).is_some_and(|mf| mf.contributes.popups.iter().any(|x| &x.id == p)));
    match popup {
        Some(p) => {
            host::show_module_popup(app, module, &p)?;
            host::send_to_label(app, &host::popup_label(module, &p), "command", json!({ "itemId": id }));
            Ok(())
        }
        None => host::run_command(app, module, json!({ "itemId": id })),
    }
}

#[tauri::command]
pub async fn search_run(app: AppHandle, webview: Webview, kind: String, module: Option<String>, id: String, text: Option<String>) -> Res<()> {
    guard(&webview)?;
    host::hide_popup(&app);
    std::thread::spawn(move || {
        let core = app.state::<Core>();
        let res = match (kind.as_str(), module) {
            ("core", None) if id == "settings" => {
                windows::navigate_settings(&app);
                Ok(())
            }
            ("core", Some(m)) => {
                let page = id.strip_prefix("open:").map(String::from);
                windows::ensure_main(&app).and_then(|_| host::open_page(&app, &m, page.as_deref())).map(|label| {
                    windows::show_main(&app);
                    let _ = app.emit_to("main", "navigate", json!({ "kind": "module", "id": m, "label": label }));
                })
            }
            ("command", Some(m)) => host::run_command(&app, &m, json!({ "commandId": id })),
            ("item", Some(m)) => run_item(&app, &m, &id),
            ("typed", Some(m)) => host::run_headless(&app, &m, &id, text.unwrap_or_default()),
            _ => Err("Unknown Quick Search item.".to_string()),
        };
        if let Err(e) = res {
            core.log(&format!("search_run failed: {e}"));
            let _ = app.emit_to("main", "toast", json!({ "text": e, "module": "OfficeKit" }));
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn popup_hide(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    host::hide_popup(&app);
    Ok(())
}

#[tauri::command]
pub async fn popup_state(app: AppHandle, webview: Webview) -> Res<Value> {
    guard(&webview)?;
    let core = app.state::<Core>();
    calls::load_persisted_search(&core);
    let mode = lock(&core.host).popup_mode.clone();
    let theme = lock(&core.settings).theme.clone();
    Ok(json!({ "mode": mode, "autotest": core.autotest, "theme": theme }))
}

// ---------------------------------------------------------------- the alert window

#[tauri::command]
pub async fn alert_state(app: AppHandle, webview: Webview) -> Res<Value> {
    guard_alert(&webview)?;
    let core = app.state::<Core>();
    let theme = lock(&core.settings).theme.clone();
    Ok(json!({ "alerts": sched::alert_views(&core), "theme": theme }))
}

/// kind: "action" (arg = the action's id), "snooze" (arg = minutes) or "dismiss".
#[tauri::command]
pub async fn alert_answer(app: AppHandle, webview: Webview, id: u64, kind: String, arg: Option<String>) -> Res<()> {
    guard_alert(&webview)?;
    if !["action", "snooze", "dismiss"].contains(&kind.as_str()) {
        return Err("Unknown button.".into());
    }
    sched::answer(&app, id, &kind, arg.as_deref().unwrap_or(""))
}

#[tauri::command]
pub async fn alert_resize(app: AppHandle, webview: Webview, height: f64) -> Res<()> {
    guard_alert(&webview)?;
    if height.is_finite() {
        sched::place_alert(&app, height);
    }
    Ok(())
}

/// The alert page has drawn `shown` cards (for timing in the logs).
#[tauri::command]
pub async fn alert_ready(app: AppHandle, webview: Webview, shown: u32) -> Res<()> {
    guard_alert(&webview)?;
    let core = app.state::<Core>();
    core.log(&format!("ALERT-DRAWN {shown} epoch {}", sched::now_ms()));
    Ok(())
}

// ---------------------------------------------------------------- data folder

const PORTABLE_MSG: &str = "Portable mode is on (an “OfficeKit2-data” folder sits next to the program), so the data folder can't be changed.";

/// Ask which folder to use. Returns None when the person cancels.
#[tauri::command]
pub async fn data_dir_pick(app: AppHandle, webview: Webview) -> Res<Option<String>> {
    guard(&webview)?;
    if app.state::<Core>().portable {
        return Err(PORTABLE_MSG.into());
    }
    let mut d = app.dialog().file();
    if let Some(w) = app.get_window("main") {
        d = d.set_parent(&w);
    }
    Ok(d.blocking_pick_folder().and_then(|f| f.into_path().ok()).map(|p| p.to_string_lossy().to_string()))
}

/// Switch the data folder: optionally copy the data across (never overwriting), remember the choice, then restart
/// OfficeKit so every part of it starts on the new folder.
#[tauri::command]
pub async fn data_dir_set(app: AppHandle, webview: Webview, path: String, copy: bool) -> Res<()> {
    guard(&webview)?;
    set_data_dir_inner(&app, &path, copy)?;
    app.exit(0);
    Ok(())
}

pub fn set_data_dir_inner(app: &AppHandle, path: &str, copy: bool) -> Res<()> {
    let core = app.state::<Core>();
    if core.portable {
        return Err(PORTABLE_MSG.into());
    }
    let new = std::path::PathBuf::from(path);
    if !new.is_absolute() {
        return Err("Pick a folder with the Choose button (it needs to be a full path).".into());
    }
    if store::nested(&core.root, &new) {
        return Err("Pick a different folder: it can't be the current data folder or sit inside it.".into());
    }
    std::fs::create_dir_all(&new).map_err(|e| format!("Can't use that folder: {e}"))?;
    flush_everything(app);
    if copy {
        store::copy_data(&core.root, &new).map_err(|e| format!("Couldn't copy your data: {e}"))?;
    }
    let loc = store::location_file().ok_or("Couldn't find a place to remember the choice.")?;
    store::write_location(&loc, &new)?;
    if !core.autotest {
        relaunch_soon();
    }
    Ok(())
}

/// Start OfficeKit again a moment after this copy has exited (the single-instance guard needs this one gone first).
fn relaunch_soon() {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new("cmd")
            .raw_arg(format!("/C ping -n 3 127.0.0.1 >nul & start \"\" \"{}\"", exe.display()))
            .creation_flags(0x0800_0000)
            .spawn();
    }
}

// ---------------------------------------------------------------- app

/// The shell has drawn: show the window now (no white flash).
#[tauri::command]
pub async fn app_ready(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    if webview.label() != "main" {
        return Ok(());
    }
    let core = app.state::<Core>();
    core.log(&format!("SHELL-READY {:.0}", core.start.elapsed().as_secs_f64() * 1000.0));
    if lock(&core.host).show_on_ready {
        if let Some(w) = app.get_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
        core.log(&format!("WINDOW-SHOWN {:.0}", core.start.elapsed().as_secs_f64() * 1000.0));
    }
    Ok(())
}

#[tauri::command]
pub async fn app_quit(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    app.exit(0);
    Ok(())
}

fn open_in_explorer(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

#[tauri::command]
pub async fn open_modules_folder(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    open_in_explorer(&app.state::<Core>().root.join("modules"));
    Ok(())
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle, webview: Webview) -> Res<()> {
    guard(&webview)?;
    open_in_explorer(&app.state::<Core>().root);
    Ok(())
}

#[tauri::command]
pub async fn autostart_get(app: AppHandle, webview: Webview) -> Res<bool> {
    guard(&webview)?;
    Ok(app.autolaunch().is_enabled().unwrap_or(false))
}

#[tauri::command]
pub async fn autostart_set(app: AppHandle, webview: Webview, on: bool) -> Res<()> {
    guard(&webview)?;
    let a = app.autolaunch();
    (if on { a.enable() } else { a.disable() }).map_err(|e| format!("Couldn't change start with Windows: {e}"))
}

#[tauri::command]
pub async fn log_line(app: AppHandle, webview: Webview, msg: String) -> Res<()> {
    guard(&webview)?;
    app.state::<Core>().log(&format!("[{}] {msg}", webview.label()));
    Ok(())
}

pub fn flush_everything(app: &AppHandle) {
    let core = app.state::<Core>();
    calls::flush_all_stores(&core);
    let _ = core.save_settings();
}
