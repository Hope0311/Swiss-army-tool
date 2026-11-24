//! OfficeKit 2.0 spike: module scan, okmod:// scheme, storage, clipboard, hotkeys, popup.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{
    http::{header, Response, StatusCode},
    Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const MODULE_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:";

struct AppState {
    root: PathBuf,
    start: Instant,
    hotkey_at: Mutex<Option<Instant>>,
    hotkeys: Mutex<Vec<(Shortcut, Manifest)>>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    entry: String,
    #[serde(default)]
    permissions: Vec<String>,
    hotkey: Option<String>,
}

#[derive(Serialize)]
struct Scan {
    modules: Vec<Manifest>,
    ms: f64,
}

type Res<T> = Result<T, String>;

fn root_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
    } else {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn log(st: &AppState, msg: &str) {
    let line = format!("[{:>9.1}ms] {}\n", st.start.elapsed().as_secs_f64() * 1000.0, msg);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(st.root.join("spike-log.txt")) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn scan_modules(root: &Path) -> Scan {
    let t = Instant::now();
    let mut modules = Vec::new();
    if let Ok(rd) = fs::read_dir(root.join("modules")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('_') || !e.path().is_dir() {
                continue;
            }
            let Ok(text) = fs::read_to_string(e.path().join("module.json")) else { continue };
            let Ok(m) = serde_json::from_str::<Manifest>(&text) else { continue };
            if m.id != name || !valid_id(&m.id) || m.entry.contains("..") || m.entry.starts_with('/') {
                continue;
            }
            modules.push(m);
        }
    }
    modules.sort_by(|a, b| a.id.cmp(&b.id));
    Scan { modules, ms: t.elapsed().as_secs_f64() * 1000.0 }
}

// ---------- okmod:// file server ----------

fn pct_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn serve(mods: &Path, uri_path: &str) -> Result<(Vec<u8>, &'static str), StatusCode> {
    let decoded = pct_decode(uri_path.trim_start_matches('/')).ok_or(StatusCode::BAD_REQUEST)?;
    if decoded.contains('\\') || decoded.contains(':') || decoded.contains('\0') {
        return Err(StatusCode::FORBIDDEN);
    }
    let segs: Vec<&str> = decoded.split('/').collect();
    if segs.len() < 2 || segs.iter().any(|s| s.is_empty() || *s == "." || *s == "..") {
        return Err(StatusCode::FORBIDDEN);
    }
    let first = segs[0];
    if !(valid_id(first) || first == "_sdk") {
        return Err(StatusCode::FORBIDDEN);
    }
    let base = fs::canonicalize(mods).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut p = base.clone();
    for s in &segs {
        p.push(s);
    }
    let real = fs::canonicalize(&p).map_err(|_| StatusCode::NOT_FOUND)?;
    // must stay inside modules/<same module folder> (also catches symlinks)
    if !real.starts_with(base.join(first)) || !real.is_file() {
        return Err(StatusCode::FORBIDDEN);
    }
    let bytes = fs::read(&real).map_err(|_| StatusCode::NOT_FOUND)?;
    Ok((bytes, mime(&real)))
}

fn respond(mods: &Path, uri_path: &str) -> Response<Vec<u8>> {
    match serve(mods, uri_path) {
        Ok((bytes, ct)) => Response::builder()
            .status(200)
            .header(header::CONTENT_TYPE, ct)
            .header("Content-Security-Policy", MODULE_CSP)
            .header("Access-Control-Allow-Origin", "*")
            .header("X-Content-Type-Options", "nosniff")
            .body(bytes)
            .unwrap(),
        Err(code) => Response::builder()
            .status(code)
            .header("Content-Security-Policy", MODULE_CSP)
            .body(Vec::new())
            .unwrap(),
    }
}

// ---------- commands ----------

#[tauri::command]
fn modules_scan(st: State<AppState>) -> Scan {
    scan_modules(&st.root)
}

#[tauri::command]
fn ping() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

fn store_path(st: &AppState, id: &str) -> Res<PathBuf> {
    if !valid_id(id) {
        return Err("bad module id".into());
    }
    Ok(st.root.join("data").join(id).join("store.json"))
}

fn read_store(p: &Path) -> Map<String, Value> {
    fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Res<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

#[tauri::command]
fn storage_get(st: State<AppState>, module_id: String, key: String) -> Res<Value> {
    Ok(read_store(&store_path(&st, &module_id)?).get(&key).cloned().unwrap_or(Value::Null))
}

#[tauri::command]
fn storage_set(st: State<AppState>, module_id: String, key: String, value: Value) -> Res<()> {
    let p = store_path(&st, &module_id)?;
    let mut m = read_store(&p);
    m.insert(key, value);
    atomic_write(&p, serde_json::to_string(&m).map_err(|e| e.to_string())?.as_bytes())
}

#[tauri::command]
fn clipboard_write(app: tauri::AppHandle, text: String) -> Res<()> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn log_line(st: State<AppState>, msg: String) {
    log(&st, &msg);
}

#[tauri::command]
fn autotest() -> bool {
    std::env::var("OK_AUTOTEST").is_ok()
}

#[tauri::command]
fn popup_ready(st: State<AppState>, id: String) {
    let ms = st.hotkey_at.lock().unwrap().map(|t| t.elapsed().as_secs_f64() * 1000.0);
    log(&st, &format!("popup content ready for '{id}': {:.1} ms after hotkey handler start", ms.unwrap_or(-1.0)));
}

#[tauri::command]
fn popup_hide(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("popup") {
        let _ = w.hide();
    }
}

pub fn run() {
    let start = Instant::now();
    let root = root_dir();
    let mods_dir = root.join("modules");

    tauri::Builder::default()
        .register_uri_scheme_protocol("okmod", move |_ctx, req| respond(&mods_dir, req.uri().path()))
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            modules_scan, ping, storage_get, storage_set, clipboard_write, log_line, autotest, popup_ready, popup_hide
        ])
        .setup(move |app| {
            app.manage(AppState { root: root.clone(), start, hotkey_at: Mutex::new(None), hotkeys: Mutex::new(vec![]) });
            let st = app.state::<AppState>();
            log(&st, "setup start");

            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, shortcut, event| {
                        if event.state() != ShortcutState::Pressed {
                            return;
                        }
                        let t0 = Instant::now();
                        let st = app.state::<AppState>();
                        let m = st.hotkeys.lock().unwrap().iter().find(|(s, _)| s == shortcut).map(|(_, m)| m.clone());
                        let Some(m) = m else { return };
                        *st.hotkey_at.lock().unwrap() = Some(t0);
                        if let Some(w) = app.get_webview_window("popup") {
                            let _ = w.show();
                            let _ = w.set_focus();
                            log(&st, &format!("hotkey '{}': popup show() returned after {:.2} ms", m.id, t0.elapsed().as_secs_f64() * 1000.0));
                            let _ = app.emit_to("popup", "popup-open", json!({ "id": m.id, "entry": m.entry }));
                        }
                    })
                    .build(),
            )?;

            // Popup window: created hidden at startup.
            if std::env::var("OK_NOPOPUP").is_err() {
                WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("index.html".into()))
                    .title("OK Popup")
                    .inner_size(420.0, 320.0)
                    .visible(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .center()
                    .build()?;
            }

            let scan = scan_modules(&root);
            log(&st, &format!("startup scan: {} modules in {:.3} ms", scan.modules.len(), scan.ms));
            for m in scan.modules {
                if let Some(h) = m.hotkey.clone() {
                    match h.parse::<Shortcut>() {
                        Ok(s) => match app.global_shortcut().register(s) {
                            Ok(_) => {
                                log(&st, &format!("registered hotkey {h} for {}", m.id));
                                st.hotkeys.lock().unwrap().push((s, m));
                            }
                            Err(e) => log(&st, &format!("hotkey {h} failed: {e}")),
                        },
                        Err(e) => log(&st, &format!("hotkey {h} unparsable: {e}")),
                    }
                }
            }
            log(&st, "setup done");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the spike");
}
