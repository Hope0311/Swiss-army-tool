//! `module_call`: the ONE door modules use to reach the core.
//!
//! Rust works out who is calling from the webview label (never from anything the module sends),
//! checks that the method's permission is declared in the manifest AND approved by the user,
//! and only then runs it. The shell's own JS checks are only a convenience.

use std::{collections::HashMap, fs, path::PathBuf};

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::RngCore;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager, Webview};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

use crate::{
    host::{self, Kind},
    manifest::{Manifest, API_VERSION},
    extras, sched, share,
    search::PublishedItem,
    state::{lock, Core},
    store::{self, cerr, CallError, CallRes},
};

const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_BROADCAST_BYTES: usize = 256 * 1024;

/// Events OfficeKit sends itself; a module can't pretend to be one of them.
const RESERVED_EVENTS: [&str; 6] = ["command", "settings.changed", "theme.changed", "schedule.action", "schedule.fired", "share.changed"];

pub fn valid_event_name(n: &str) -> bool {
    (1..=64).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:".contains(&b)) && !RESERVED_EVENTS.contains(&n)
}

/// The permission a method needs. `Some(None)` = open to every module, `None` = no such method.
pub fn required_permission(method: &str) -> Option<Option<&'static str>> {
    Some(match method {
        "_hello" | "_pong" | "ping" | "ready" | "storage.get" | "storage.set" | "storage.delete" | "storage.keys" | "files.read" | "files.write"
        | "files.list" | "files.delete" | "files.move" | "settings.get" | "ui.toast" | "ui.close" | "ui.badge" | "broadcast" | "done" => None,
        // shared data is checked inside the call: the module must list it in "uses" and the user must have approved it
        "share.publish" | "share.get" => None,
        "clipboard.writeText" | "clipboard.readText" | "clipboard.writeHtml" => Some("clipboard"),
        "schedule.set" | "schedule.cancel" | "schedule.list" => Some("schedule"),
        "os.email" => Some("email"),
        "search.publish" => Some("search"),
        "files.pick" | "files.readPicked" => Some("files:pick"),
        "files.saveAs" | "files.pickFolder" | "files.saveInto" => Some("files:save"),
        "notify" => Some("notify"),
        _ => return None,
    })
}

#[tauri::command]
pub async fn module_call(app: AppHandle, webview: Webview, method: String, args: Option<Value>) -> Result<Value, CallError> {
    let label = webview.label().to_string();
    let core = app.state::<Core>();
    let denied = || cerr("denied", "OfficeKit didn't recognise this window as a module.");
    // identity comes from the webview label, and only webviews the host itself created count
    let module = host::module_of_label(&label).ok_or_else(denied)?;
    let known = lock(&core.host).views.get(&label).is_some_and(|v| v.module == module);
    if !known {
        return Err(denied());
    }
    let manifest = core.active_manifest(&module).ok_or_else(|| cerr("disabled", "This module is switched off."))?;
    check_and_run(&app, &core, &label, &manifest, &method, args.unwrap_or(Value::Null))
}

/// Permission check, then the call itself. Split out so it can be unit tested without a window.
pub fn check_and_run(app: &AppHandle, core: &Core, label: &str, m: &Manifest, method: &str, args: Value) -> CallRes<Value> {
    let need = required_permission(method).ok_or_else(|| cerr("unknown-method", format!("OfficeKit doesn't have a call named “{method}”.")))?;
    if let Some(p) = need {
        if !core.permission_ok(m, p) {
            core.log(&format!("DENIED {} -> {method} (needs '{p}')", m.id));
            let declared = m.permissions.iter().any(|x| x == p);
            return Err(cerr(
                "permission-denied",
                if declared {
                    format!("You haven't approved the “{p}” permission for this module yet.")
                } else {
                    format!("This module didn't ask for the “{p}” permission, so it can't do that.")
                },
            ));
        }
    }
    run(app, core, label, m, method, &args)
}

fn str_arg<'a>(args: &'a Value, key: &str) -> CallRes<&'a str> {
    args.get(key).and_then(|v| v.as_str()).ok_or_else(|| cerr("bad-args", format!("The “{key}” argument is missing or isn't text.")))
}

fn with_store<T>(core: &Core, id: &str, f: impl FnOnce(&mut store::StoreState) -> T) -> T {
    let mut stores = lock(&core.stores);
    let st = stores.entry(id.to_string()).or_insert_with(|| store::load_store(&core.root, id));
    f(st)
}

fn encode_bytes(bytes: &[u8], as_kind: &str) -> CallRes<Value> {
    if as_kind == "text" {
        let s = String::from_utf8(bytes.to_vec()).map_err(|_| cerr("not-text", "That file isn't plain text."))?;
        Ok(json!({ "encoding": "utf8", "data": s.strip_prefix('\u{feff}').unwrap_or(&s) }))
    } else {
        Ok(json!({ "encoding": "base64", "data": B64.encode(bytes) }))
    }
}

fn decode_data(args: &Value) -> CallRes<Vec<u8>> {
    let d = args.get("data").ok_or_else(|| cerr("bad-args", "There's no data to write."))?;
    match d.get("encoding").and_then(|e| e.as_str()) {
        Some("base64") => B64.decode(d.get("data").and_then(|x| x.as_str()).unwrap_or("")).map_err(|_| cerr("bad-args", "The file data isn't valid.")),
        _ => Ok(d.get("data").and_then(|x| x.as_str()).unwrap_or("").as_bytes().to_vec()),
    }
}

fn as_kind(args: &Value) -> &str {
    args.get("opts").and_then(|o| o.get("as")).and_then(|a| a.as_str()).unwrap_or("text")
}

fn read_limited(p: &std::path::Path) -> CallRes<Vec<u8>> {
    let meta = fs::metadata(p).map_err(|_| cerr("not-found", "That file doesn't exist."))?;
    if !meta.is_file() {
        return Err(cerr("not-found", "That isn't a file."));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(cerr("too-big", "That file is too large (the limit is 100 MB)."));
    }
    fs::read(p).map_err(|e| cerr("io", format!("Couldn't read the file: {e}")))
}

/// A file name that is safe to create inside a folder the person chose: one plain name, never a path, a device
/// or a program that Windows would run.
pub fn save_name_ok(name: &str) -> bool {
    const BAD_EXT: [&str; 22] = [
        "exe", "com", "bat", "cmd", "scr", "msi", "msp", "dll", "lnk", "pif", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "cpl", "reg", "jar",
    ];
    if name.is_empty() || name.chars().count() > 150 || name == "." || name == ".." || name.ends_with('.') || name.ends_with(' ') || name.starts_with(' ') {
        return false;
    }
    if name.chars().any(|c| c.is_control() || r#"/\:*?"<>|"#.contains(c)) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    if ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"].contains(&stem.as_str()) {
        return false;
    }
    // every dot-separated part after the first counts as a possible extension ("a.exe.txt" is fine, "a.txt.exe" is not)
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    !(name.contains('.') && BAD_EXT.contains(&ext.as_str()))
}

/// `name`, or `name (2)`, `name (3)` … so a file that is already there is never replaced.
fn unique_in(dir: &std::path::Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2..10_000 {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
    }
    first
}

fn dialog_filters(args: &Value) -> Vec<(String, Vec<String>)> {
    args.get("opts")
        .and_then(|o| o.get("filters"))
        .and_then(|f| f.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|f| {
                    let name = f.get("name")?.as_str()?.to_string();
                    let exts = f.get("extensions")?.as_array()?.iter().filter_map(|e| e.as_str().map(|s| s.trim_start_matches('.').to_string())).collect();
                    Some((name, exts))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn run(app: &AppHandle, core: &Core, label: &str, m: &Manifest, method: &str, args: &Value) -> CallRes<Value> {
    let id = m.id.as_str();
    match method {
        "_hello" => {
            host::mark_loaded(app, label);
            let mut settings = Map::new();
            for s in &m.contributes.settings {
                if let Some(v) = core.setting_value(m, &s.key) {
                    settings.insert(s.key.clone(), v);
                }
            }
            let kind = lock(&core.host)
                .views
                .get(label)
                .map(|v| match v.kind {
                    Kind::Popup => "popup",
                    Kind::Headless => "headless",
                    Kind::Page => "page",
                })
                .unwrap_or("page");
            let theme = lock(&core.settings).theme.clone();
            Ok(json!({ "id": id, "api": API_VERSION, "kind": kind, "settings": settings, "theme": theme }))
        }
        "_pong" => {
            host::pong(app, label);
            Ok(Value::Null)
        }
        "ping" => Ok(json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0))),
        "ready" => {
            let ms = lock(&core.host).views.get(label).map(|v| v.created.elapsed().as_secs_f64() * 1000.0).unwrap_or(0.0);
            core.log(&format!("READY {label} {ms:.0} ms after creation"));
            let _ = app.emit_to("main", "module-ready", json!({ "id": id, "label": label, "ms": ms }));
            if label.contains("_u_") {
                core.log(&format!("POPUP-READY {label} {:.1}", core.start.elapsed().as_secs_f64() * 1000.0));
            }
            Ok(Value::Null)
        }
        // ---- storage
        "storage.get" => {
            let k = str_arg(args, "key")?;
            Ok(with_store(core, id, |s| s.map.get(k).cloned().unwrap_or(Value::Null)))
        }
        "storage.set" => {
            let k = str_arg(args, "key")?.to_string();
            let v = args.get("value").cloned().unwrap_or(Value::Null);
            let size = serde_json::to_vec(&v).map(|b| b.len()).unwrap_or(0);
            if size > store::MAX_STORE_BYTES {
                return Err(cerr("too-big", "That value is too large to store."));
            }
            with_store(core, id, |s| {
                s.map.insert(k, v);
                s.dirty = true;
                s.last_change = std::time::Instant::now();
            });
            Ok(Value::Null)
        }
        "storage.delete" => {
            let k = str_arg(args, "key")?;
            with_store(core, id, |s| {
                if s.map.remove(k).is_some() {
                    s.dirty = true;
                    s.last_change = std::time::Instant::now();
                }
            });
            Ok(Value::Null)
        }
        "storage.keys" => Ok(with_store(core, id, |s| Value::Array(s.map.keys().map(|k| Value::String(k.clone())).collect()))),
        // ---- the module's own file folder
        "files.read" => {
            let p = store::resolve_in_files(&store::files_dir(&core.root, id), str_arg(args, "path")?)?;
            encode_bytes(&read_limited(&p)?, as_kind(args))
        }
        "files.write" => {
            let p = store::resolve_in_files(&store::files_dir(&core.root, id), str_arg(args, "path")?)?;
            let bytes = decode_data(args)?;
            if bytes.len() as u64 > MAX_FILE_BYTES {
                return Err(cerr("too-big", "That is too large to save (the limit is 100 MB)."));
            }
            store::atomic_write(&p, &bytes).map_err(|e| cerr("io", format!("Couldn't save the file: {e}")))?;
            Ok(Value::Null)
        }
        "files.list" => {
            let rel = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
            let base = store::files_dir(&core.root, id);
            let dir = if rel.is_empty() || rel == "." { fs::create_dir_all(&base).ok(); base } else { store::resolve_in_files(&base, rel)? };
            let mut out = vec![];
            if let Ok(rd) = fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let md = e.metadata().ok();
                    let ft = e.file_type().ok();
                    if ft.as_ref().is_some_and(|t| t.is_symlink()) {
                        continue;
                    }
                    let modified = md
                        .as_ref()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    out.push(json!({
                        "name": e.file_name().to_string_lossy(),
                        "isDir": md.as_ref().is_some_and(|m| m.is_dir()),
                        "size": md.map(|m| m.len()).unwrap_or(0),
                        "modified": modified,
                    }));
                }
            }
            Ok(Value::Array(out))
        }
        "files.delete" => {
            let p = store::resolve_in_files(&store::files_dir(&core.root, id), str_arg(args, "path")?)?;
            if p.is_dir() {
                fs::remove_dir_all(&p)
            } else {
                fs::remove_file(&p)
            }
            .map_err(|_| cerr("not-found", "That file doesn't exist."))?;
            Ok(Value::Null)
        }
        "files.move" => {
            let base = store::files_dir(&core.root, id);
            store::move_in_files(&base, str_arg(args, "from")?, str_arg(args, "to")?)?;
            Ok(Value::Null)
        }
        // ---- talking between a module's own pages
        "broadcast" => {
            let name = str_arg(args, "name")?;
            if !valid_event_name(name) {
                return Err(cerr("bad-args", "An event name is 1 to 64 letters, digits, “.”, “-”, “_” or “:”, and can't be one OfficeKit uses itself."));
            }
            let data = args.get("data").cloned().unwrap_or(Value::Null);
            if serde_json::to_vec(&data).map(|b| b.len()).unwrap_or(usize::MAX) > MAX_BROADCAST_BYTES {
                return Err(cerr("too-big", "That message is too large to send between pages (the limit is 256 KB)."));
            }
            // the module id comes from the caller's window (never from the arguments), so this can only reach its own windows
            host::broadcast(app, id, label, name, data);
            Ok(Value::Null)
        }
        // ---- a hidden typed-command run is finished
        "done" => {
            if lock(&core.host).views.get(label).is_some_and(|v| v.kind == Kind::Headless) {
                let (a, l) = (app.clone(), label.to_string());
                // closing a webview from inside its own call: let the call return first
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    host::destroy(&a, &l);
                    let core = a.state::<Core>();
                    core.log(&format!("HEADLESS-DONE {l} {:.1}", core.start.elapsed().as_secs_f64() * 1000.0));
                });
            }
            Ok(Value::Null)
        }
        // ---- settings
        "settings.get" => Ok(core.setting_value(m, str_arg(args, "key")?).unwrap_or(Value::Null)),
        // ---- clipboard
        "clipboard.writeText" => {
            let t = str_arg(args, "text")?.to_string();
            app.clipboard().write_text(t).map_err(|e| cerr("io", format!("Couldn't copy: {e}")))?;
            Ok(Value::Null)
        }
        "clipboard.readText" => Ok(json!(app.clipboard().read_text().unwrap_or_default())),
        "clipboard.writeHtml" => {
            let html = str_arg(args, "html")?;
            let text = str_arg(args, "text")?;
            if html.len() > extras::MAX_HTML_BYTES || text.len() > extras::MAX_HTML_BYTES {
                return Err(cerr("too-big", "That is too large to copy (the limit is 1 MB)."));
            }
            app.clipboard().write_html(extras::sanitize_html(html), Some(text.to_string())).map_err(|e| cerr("io", format!("Couldn't copy: {e}")))?;
            Ok(Value::Null)
        }
        // ---- start an email in the person's email app
        "os.email" => {
            let url = extras::mailto_url(str_arg(args, "address")?, args.get("subject").and_then(|v| v.as_str())).map_err(|e| cerr("bad-args", e))?;
            if core.autotest {
                core.log(&format!("EMAIL-OPEN {id} {url}"));
            } else {
                extras::open_mailto(&url).map_err(|e| cerr("io", e))?;
            }
            Ok(Value::Null)
        }
        // ---- the scheduler
        "schedule.set" => {
            let job = sched::job_from_args(args, sched::now_ms())?;
            sched::set(app, core, id, job)?;
            Ok(Value::Null)
        }
        "schedule.cancel" => {
            sched::cancel(app, core, id, str_arg(args, "id")?);
            Ok(Value::Null)
        }
        "schedule.list" => Ok(serde_json::to_value(sched::list(core, id)).unwrap_or(Value::Null)),
        // ---- data one module offers another
        "share.publish" => {
            let name = str_arg(args, "share")?;
            let n = share::publish(core, m, name, args.get("rows").unwrap_or(&Value::Null))?;
            for c in share::consumers_of(core, id, name) {
                host::send_to_module(app, &c, "share.changed", json!({ "share": format!("{id}/{name}") }));
            }
            Ok(json!(n))
        }
        "share.get" => share::get(core, m, str_arg(args, "share")?),
        // ---- a number next to the module's sidebar entry
        "ui.badge" => {
            let n = args.get("count").and_then(|v| v.as_f64()).filter(|n| n.is_finite()).unwrap_or(0.0).clamp(0.0, 999.0) as u32;
            {
                let mut b = lock(&core.badges);
                if n == 0 {
                    b.remove(id);
                } else {
                    b.insert(id.to_string(), n);
                }
            }
            let _ = app.emit_to("main", "badges-changed", ());
            Ok(Value::Null)
        }
        // ---- Quick Search
        "search.publish" => {
            let items: Vec<PublishedItem> = serde_json::from_value(args.get("items").cloned().unwrap_or(Value::Null))
                .map_err(|_| cerr("bad-args", "Each Quick Search item needs an id and a title (text)."))?;
            let n = lock(&core.search).publish(id, items).map_err(|e| cerr("bad-args", e))?;
            // keep them for next time, so Quick Search still finds them before the module is opened
            if let Ok(bytes) = serde_json::to_vec(args.get("items").unwrap_or(&Value::Null)) {
                let _ = store::atomic_write(&core.root.join("data").join(id).join("search.json"), &bytes);
            }
            Ok(json!(n))
        }
        // ---- native dialogs
        "files.pick" => {
            let mut d = app.dialog().file();
            if let Some(w) = app.get_window("main") {
                d = d.set_parent(&w);
            }
            for (name, exts) in dialog_filters(args) {
                let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                d = d.add_filter(name, &refs);
            }
            let multiple = args.get("opts").and_then(|o| o.get("multiple")).and_then(|b| b.as_bool()).unwrap_or(false);
            let paths: Vec<PathBuf> = if multiple {
                d.blocking_pick_files().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect()
            } else {
                d.blocking_pick_file().and_then(|f| f.into_path().ok()).into_iter().collect()
            };
            let mut out = vec![];
            for p in paths {
                let mut raw = [0u8; 16];
                rand::thread_rng().fill_bytes(&mut raw);
                let handle: String = raw.iter().map(|b| format!("{b:02x}")).collect();
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                lock(&core.picks).insert(handle.clone(), (id.to_string(), p));
                out.push(json!({ "handle": handle, "name": name, "size": size }));
            }
            Ok(Value::Array(out))
        }
        "files.readPicked" => {
            let h = str_arg(args, "handle")?;
            let path = lock(&core.picks).get(h).filter(|(owner, _)| owner == id).map(|(_, p)| p.clone());
            let path = path.ok_or_else(|| cerr("bad-handle", "That file handle isn't valid any more. Ask the user to choose the file again."))?;
            encode_bytes(&read_limited(&path)?, as_kind(args))
        }
        "files.saveAs" => {
            let bytes = decode_data(args)?;
            let mut d = app.dialog().file();
            if let Some(w) = app.get_window("main") {
                d = d.set_parent(&w);
            }
            if let Some(n) = args.get("opts").and_then(|o| o.get("defaultName")).and_then(|n| n.as_str()) {
                d = d.set_file_name(n);
            }
            for (name, exts) in dialog_filters(args) {
                let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                d = d.add_filter(name, &refs);
            }
            match d.blocking_save_file().and_then(|f| f.into_path().ok()) {
                None => Ok(json!({ "saved": false })),
                Some(p) => {
                    store::atomic_write(&p, &bytes).map_err(|e| cerr("io", format!("Couldn't save the file: {e}")))?;
                    Ok(json!({ "saved": true, "name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }))
                }
            }
        }
        // ---- a folder the person chose, to save results into (never read from, never listed)
        "files.pickFolder" => {
            let mut d = app.dialog().file();
            if let Some(w) = app.get_window("main") {
                d = d.set_parent(&w);
            }
            match d.blocking_pick_folder().and_then(|f| f.into_path().ok()) {
                None => Ok(Value::Null),
                Some(p) => {
                    let mut raw = [0u8; 16];
                    rand::thread_rng().fill_bytes(&mut raw);
                    let handle: String = raw.iter().map(|b| format!("{b:02x}")).collect();
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string());
                    lock(&core.picks).insert(handle.clone(), (id.to_string(), p));
                    Ok(json!({ "handle": handle, "name": name }))
                }
            }
        }
        "files.saveInto" => {
            let h = str_arg(args, "handle")?;
            let dir = lock(&core.picks).get(h).filter(|(owner, _)| owner == id).map(|(_, p)| p.clone());
            let dir = dir.ok_or_else(|| cerr("bad-handle", "That folder isn't valid any more. Ask the user to choose the folder again."))?;
            let name = str_arg(args, "name")?;
            if !save_name_ok(name) {
                return Err(cerr("bad-path", "That file name isn't allowed. Use a plain name like “report.pdf” (no folders, no program files)."));
            }
            let bytes = decode_data(args)?;
            if bytes.len() as u64 > MAX_FILE_BYTES {
                return Err(cerr("too-big", "That file is too large (the limit is 100 MB)."));
            }
            if !dir.is_dir() {
                return Err(cerr("not-found", "The folder you chose isn't there any more."));
            }
            let target = unique_in(&dir, name);
            store::atomic_write(&target, &bytes).map_err(|e| cerr("io", format!("Couldn't save the file: {e}")))?;
            Ok(json!({ "name": target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }))
        }
        "notify" => {
            let title = str_arg(args, "title")?.to_string();
            let body = args.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
            app.notification().builder().title(title).body(body).show().map_err(|e| cerr("io", format!("Couldn't show the notification: {e}")))?;
            Ok(Value::Null)
        }
        // ---- the core's own UI
        "ui.toast" => {
            let t: String = str_arg(args, "text")?.chars().take(300).collect();
            let name = m.name.clone();
            let _ = app.emit_to("main", "toast", json!({ "text": t, "module": name }));
            Ok(Value::Null)
        }
        "ui.close" => {
            if lock(&core.host).views.get(label).is_some_and(|v| v.kind == Kind::Popup) {
                host::hide_popup(app);
            }
            Ok(Value::Null)
        }
        _ => Err(cerr("unknown-method", format!("OfficeKit doesn't have a call named “{method}”."))),
    }
}

/// Persisted Quick Search items for modules that haven't published yet this session.
pub fn load_persisted_search(core: &Core) {
    let ids: Vec<String> = lock(&core.mods).iter().map(|m| m.id.clone()).collect();
    let mut have: HashMap<String, bool> = lock(&core.search).published.keys().map(|k| (k.clone(), true)).collect();
    for id in ids {
        if have.contains_key(&id) || core.active_manifest(&id).is_none() {
            continue;
        }
        if let Some(text) = store::read_text(&core.root.join("data").join(&id).join("search.json")) {
            if let Ok(items) = serde_json::from_str::<Vec<PublishedItem>>(&text) {
                let _ = lock(&core.search).publish(&id, items);
            }
        }
        have.insert(id, true);
    }
}

pub fn flush_all_stores(core: &Core) {
    let mut stores = lock(&core.stores);
    for (id, st) in stores.iter_mut() {
        store::flush_store(&core.root, id, st);
    }
}

pub fn start_store_flusher(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let core = app.state::<Core>();
        let mut stores = lock(&core.stores);
        for (id, st) in stores.iter_mut() {
            // debounce: write when it has been quiet for 250 ms
            if st.dirty && st.last_change.elapsed() >= std::time::Duration::from_millis(250) {
                store::flush_store(&core.root, id, st);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_method_has_a_declared_permission_rule() {
        assert_eq!(required_permission("clipboard.readText"), Some(Some("clipboard")));
        assert_eq!(required_permission("search.publish"), Some(Some("search")));
        assert_eq!(required_permission("files.pick"), Some(Some("files:pick")));
        assert_eq!(required_permission("files.saveAs"), Some(Some("files:save")));
        assert_eq!(required_permission("files.pickFolder"), Some(Some("files:save")));
        assert_eq!(required_permission("files.saveInto"), Some(Some("files:save")));
        assert_eq!(required_permission("notify"), Some(Some("notify")));
        assert_eq!(required_permission("storage.get"), Some(None));
        assert_eq!(required_permission("files.move"), Some(None));
        assert_eq!(required_permission("broadcast"), Some(None));
        assert_eq!(required_permission("done"), Some(None));
        assert_eq!(required_permission("schedule.set"), Some(Some("schedule")));
        assert_eq!(required_permission("schedule.cancel"), Some(Some("schedule")));
        assert_eq!(required_permission("schedule.list"), Some(Some("schedule")));
        assert_eq!(required_permission("clipboard.writeHtml"), Some(Some("clipboard")));
        assert_eq!(required_permission("os.email"), Some(Some("email")));
        assert_eq!(required_permission("share.get"), Some(None), "checked inside: uses + approval");
        assert_eq!(required_permission("share.publish"), Some(None), "checked inside: declared share");
        assert_eq!(required_permission("tauri.exit"), None);
        assert_eq!(required_permission(""), None);
    }

    #[test]
    fn permission_needs_declared_and_approved() {
        use crate::state::Approval;
        let m: Manifest = serde_json::from_str(r#"{"id":"demo","name":"D","version":"0.1.0","api":1,"permissions":["clipboard","notify"]}"#).unwrap();
        let core = Core::new(std::env::temp_dir().join("ok2-perm-test"), false, vec![]);
        // declared but not approved
        assert!(!core.permission_ok(&m, "clipboard"));
        lock(&core.settings).approvals.insert("demo".into(), Approval { version: "0.1.0".into(), permissions: vec!["clipboard".into(), "files:save".into()] });
        // declared + approved
        assert!(core.permission_ok(&m, "clipboard"));
        // declared, not approved
        assert!(!core.permission_ok(&m, "notify"));
        // approved but never declared (a hand-edited approval can't widen a manifest)
        assert!(!core.permission_ok(&m, "files:save"));
        // not declared, not approved
        assert!(!core.permission_ok(&m, "search"));
    }

    #[test]
    fn save_names_are_plain_and_never_programs() {
        for ok in ["report.pdf", "scan (2).png", "a.exe.txt", "no-extension", "ünï.jpg", ".hidden"] {
            assert!(save_name_ok(ok), "{ok}");
        }
        for bad in [
            "", ".", "..", "a/b.pdf", r"a\b.pdf", r"..\x.pdf", "C:x.pdf", "a:b", "x.exe", "X.EXE", "run.bat", "a.txt.cmd", "a.lnk", "a.ps1", "con.txt", "NUL", "lpt1.pdf",
            "name.", "name ", " name", "a\nb.pdf", "a*b", "a?b", "a<b", "a|b", "a\"b",
        ] {
            assert!(!save_name_ok(bad), "{bad:?}");
        }
        assert!(!save_name_ok(&"a".repeat(151)));
    }

    #[test]
    fn save_into_never_replaces_a_file() {
        let dir = std::env::temp_dir().join(format!("ok2-saveinto-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_in(&dir, "a.png"), dir.join("a.png"));
        fs::write(dir.join("a.png"), b"1").unwrap();
        assert_eq!(unique_in(&dir, "a.png"), dir.join("a (2).png"));
        fs::write(dir.join("a (2).png"), b"2").unwrap();
        assert_eq!(unique_in(&dir, "a.png"), dir.join("a (3).png"));
        fs::write(dir.join("plain"), b"1").unwrap();
        assert_eq!(unique_in(&dir, "plain"), dir.join("plain (2)"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broadcast_names_are_checked() {
        let long = "a".repeat(65);
        for ok in ["notes.changed", "a", "x-y_z:1"] {
            assert!(valid_event_name(ok), "{ok}");
        }
        for bad in ["", "command", "settings.changed", "theme.changed", "schedule.action", "schedule.fired", "share.changed", "a b", "x\"y", "<script>", long.as_str()] {
            assert!(!valid_event_name(bad), "{bad}");
        }
    }

    #[test]
    fn broadcast_reaches_the_same_modules_other_windows_only() {
        use crate::host::{new_view, other_labels, Kind, View};
        let mut views: HashMap<String, View> = HashMap::new();
        views.insert("mod-notes".into(), new_view("notes", Kind::Page, "main", true));
        views.insert("mod-notes_u_quick".into(), new_view("notes", Kind::Popup, "popup", true));
        views.insert("mod-notes_h_3".into(), new_view("notes", Kind::Headless, "bg", false));
        views.insert("mod-sample".into(), new_view("sample", Kind::Page, "main", true));
        views.insert("mod-sample_u_quick".into(), new_view("sample", Kind::Popup, "popup", true));
        let mut got = other_labels(&views, "notes", "mod-notes_u_quick");
        got.sort();
        assert_eq!(got, vec!["mod-notes".to_string(), "mod-notes_h_3".to_string()], "the caller and every other module are left out");
        assert!(other_labels(&views, "sample", "mod-sample").iter().all(|l| l == "mod-sample_u_quick"));
        assert!(other_labels(&views, "nobody", "x").is_empty());
    }

    #[test]
    fn bytes_roundtrip_through_base64() {
        let v = encode_bytes(&[0, 1, 2, 255], "bytes").unwrap();
        assert_eq!(v["encoding"], "base64");
        let back = decode_data(&json!({ "data": v })).unwrap();
        assert_eq!(back, vec![0, 1, 2, 255]);
        assert!(encode_bytes(&[0xff, 0xfe, 0xfd], "text").is_err());
        assert_eq!(encode_bytes("héllo".as_bytes(), "text").unwrap()["data"], "héllo");
    }

    #[test]
    fn search_module_index_is_per_module() {
        let mut idx = crate::search::SearchIndex::default();
        idx.publish("a", vec![PublishedItem { id: "1".into(), title: "One".into(), subtitle: None, keywords: None, popup: None }]).unwrap();
        idx.publish("b", vec![PublishedItem { id: "2".into(), title: "Two".into(), subtitle: None, keywords: None, popup: None }]).unwrap();
        idx.publish("a", vec![]).unwrap();
        assert!(idx.published["a"].is_empty());
        assert_eq!(idx.published["b"].len(), 1);
    }
}
