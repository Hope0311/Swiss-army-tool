//! The module host: one Tauri child webview per open module (its own renderer process), locked to
//! the `okmod` origin, with a watchdog and idle unloading.
//!
//! Webview labels: a module's first page is `mod-<id>`, other pages `mod-<id>_p_<page>`, pop-ups
//! `mod-<id>_u_<popup>`. Every label starts with `mod-`, and that prefix is what the access rules key on.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde_json::{json, Value};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Rect, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

use crate::state::{lock, Core};

pub const MOD_HOST: &str = "okmod.localhost";
pub const LABEL_PREFIX: &str = "mod-";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Page,
    Popup,
    /// A hidden page that runs one typed command ("n buy toner") and then calls `ok.done()`.
    Headless,
}

/// How long a hidden run may take before the core closes it.
pub const HEADLESS_LIMIT: Duration = Duration::from_secs(10);

pub struct View {
    pub module: String,
    pub kind: Kind,
    pub parent: &'static str,
    pub shown: bool,
    pub hidden_since: Option<Instant>,
    /// The SDK inside the page has said hello, so events can be delivered.
    pub loaded: bool,
    pub queue: Vec<(String, Value)>,
    pub last_ping: Option<Instant>,
    pub last_pong: Instant,
    pub flagged: bool,
    pub wait_until: Option<Instant>,
    pub created: Instant,
}

#[derive(Default)]
pub struct Host {
    pub views: HashMap<String, View>,
    /// label of the page that is currently supposed to be on screen in the main window
    pub active: Option<String>,
    /// content rectangle in the main window, CSS pixels: x, y, w, h
    pub rect: (f64, f64, f64, f64),
    /// hidden because the shell is showing a modal
    pub modal: bool,
    pub popup_mode: String,
    pub show_on_ready: bool,
}

// ---------------------------------------------------------------- labels

pub fn page_label(module: &str, page_ids: &[String], page: &str) -> String {
    if page_ids.first().map(String::as_str) == Some(page) {
        format!("{LABEL_PREFIX}{module}")
    } else {
        format!("{LABEL_PREFIX}{module}_p_{page}")
    }
}

pub fn popup_label(module: &str, popup: &str) -> String {
    format!("{LABEL_PREFIX}{module}_u_{popup}")
}

/// The module id a webview label belongs to (None when it isn't a module webview).
pub fn module_of_label(label: &str) -> Option<String> {
    let rest = label.strip_prefix(LABEL_PREFIX)?;
    let id = rest.split('_').next()?;
    (!id.is_empty()).then(|| id.to_string())
}

fn idle_limit(core: &Core) -> Duration {
    if let Ok(s) = std::env::var("OK_IDLE_SECS") {
        if let Ok(n) = s.parse::<u64>() {
            return Duration::from_secs(n);
        }
    }
    Duration::from_secs(lock(&core.settings).idle_minutes.max(1) as u64 * 60)
}

// ---------------------------------------------------------------- creating and destroying webviews

fn build_view(app: &AppHandle, label: &str, module: &str, entry: &str, parent: &'static str, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let window = app.get_window(parent).ok_or_else(|| "The OfficeKit window isn't open.".to_string())?;
    let url: tauri::Url = format!("http://{MOD_HOST}/{module}/{entry}").parse().map_err(|_| "Bad module address.".to_string())?;
    let prefix = format!("/{module}/");
    let (a1, a2, a3, l1, l2, l3) = (app.clone(), app.clone(), app.clone(), label.to_string(), label.to_string(), label.to_string());
    let builder = WebviewBuilder::new(label, WebviewUrl::External(url))
        // let the page itself receive dropped files (it gets the file contents, never the path)
        .disable_drag_drop_handler()
        // locked to its own origin and folder: no navigating away, no new windows, no downloads
        .on_navigation(move |u| {
            let ok = u.scheme() == "http" && u.host_str() == Some(MOD_HOST) && u.path().starts_with(&prefix);
            if !ok {
                a1.state::<Core>().log(&format!("NAV-BLOCKED {l1} -> {u}"));
            }
            ok
        })
        .on_new_window(move |url, _features| {
            a2.state::<Core>().log(&format!("NEWWINDOW-BLOCKED {l2} -> {url}"));
            NewWindowResponse::Deny
        })
        .on_download(move |_wv, ev| {
            if let tauri::webview::DownloadEvent::Requested { url, .. } = ev {
                a3.state::<Core>().log(&format!("DOWNLOAD-BLOCKED {l3} -> {url}"));
            }
            false
        });
    window
        .add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w.max(1.0), h.max(1.0)))
        .map(|_| ())
        .map_err(|e| format!("Couldn't open the module: {e}"))
}

pub fn new_view(module: &str, kind: Kind, parent: &'static str, shown: bool) -> View {
    View {
        module: module.to_string(),
        kind,
        parent,
        shown,
        hidden_since: None,
        loaded: false,
        queue: vec![],
        last_ping: None,
        last_pong: Instant::now(),
        flagged: false,
        wait_until: None,
        created: Instant::now(),
    }
}

pub fn destroy(app: &AppHandle, label: &str) {
    let core = app.state::<Core>();
    let removed = {
        let mut h = lock(&core.host);
        if h.active.as_deref() == Some(label) {
            h.active = None;
        }
        h.views.remove(label)
    };
    if let Some(wv) = app.get_webview(label) {
        let _ = wv.close();
    }
    if let Some(v) = removed {
        core.log(&format!("destroyed {label}"));
        // forget picked-file handles when the module has no webview left
        let still = lock(&core.host).views.values().any(|x| x.module == v.module);
        if !still {
            lock(&core.picks).retain(|_, (m, _)| *m != v.module);
        }
    }
}

pub fn destroy_module(app: &AppHandle, module: &str) {
    let labels: Vec<String> = lock(&app.state::<Core>().host).views.iter().filter(|(_, v)| v.module == module).map(|(l, _)| l.clone()).collect();
    for l in labels {
        destroy(app, &l);
    }
}

pub fn destroy_parent(app: &AppHandle, parent: &str) {
    let labels: Vec<String> = lock(&app.state::<Core>().host).views.iter().filter(|(_, v)| v.parent == parent).map(|(l, _)| l.clone()).collect();
    for l in labels {
        destroy(app, &l);
    }
}

// ---------------------------------------------------------------- pages in the main window

fn apply_rect(app: &AppHandle, label: &str) {
    let core = app.state::<Core>();
    let (x, y, w, h) = lock(&core.host).rect;
    if let Some(wv) = app.get_webview(label) {
        let _ = wv.set_bounds(Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w.max(1.0), h.max(1.0)).into() });
    }
}

/// Open (or wake) a module page and make it the visible one. Runs the Rust side only; call from a thread, not the UI thread.
pub fn open_page(app: &AppHandle, module: &str, page: Option<&str>) -> Result<String, String> {
    let core = app.state::<Core>();
    let m = core.active_manifest(module).ok_or_else(|| "That module is switched off.".to_string())?;
    let ids: Vec<String> = m.contributes.pages.iter().map(|p| p.id.clone()).collect();
    let pg = match page {
        Some(p) => m.contributes.pages.iter().find(|x| x.id == p),
        None => m.contributes.pages.first(),
    }
    .ok_or_else(|| "This module has no page to open.".to_string())?;
    let label = page_label(module, &ids, &pg.id);
    let exists = lock(&core.host).views.contains_key(&label);
    if !exists {
        let (x, y, w, h) = {
            let mut r = lock(&core.host).rect;
            if r.2 < 2.0 {
                r = (220.0, 0.0, 780.0, 600.0);
            }
            r
        };
        build_view(app, &label, module, &pg.entry, "main", x, y, w, h)?;
        lock(&core.host).views.insert(label.clone(), new_view(module, Kind::Page, "main", true));
        core.log(&format!("created {label}"));
    }
    show_only(app, &label);
    Ok(label)
}

/// Show exactly this page in the main window; hide every other page.
pub fn show_only(app: &AppHandle, label: &str) {
    let core = app.state::<Core>();
    let modal;
    {
        let mut h = lock(&core.host);
        modal = h.modal;
        h.active = Some(label.to_string());
        for (l, v) in h.views.iter_mut().filter(|(_, v)| v.kind == Kind::Page) {
            if l == label {
                v.shown = !modal;
                v.hidden_since = None;
            } else if v.shown || v.hidden_since.is_none() {
                v.shown = false;
                v.hidden_since = Some(Instant::now());
            }
        }
    }
    let labels: Vec<String> = lock(&core.host).views.iter().filter(|(_, v)| v.kind == Kind::Page).map(|(l, _)| l.clone()).collect();
    for l in labels {
        if let Some(wv) = app.get_webview(&l) {
            if l == label {
                apply_rect(app, &l);
                if !modal {
                    let _ = wv.show();
                }
            } else {
                let _ = wv.hide();
            }
        }
    }
}

/// Hide every page (the shell is showing Settings, or a modal).
pub fn hide_pages(app: &AppHandle) {
    let core = app.state::<Core>();
    let labels: Vec<String> = {
        let mut h = lock(&core.host);
        h.active = None;
        let now = Instant::now();
        h.views
            .iter_mut()
            .filter(|(_, v)| v.kind == Kind::Page)
            .map(|(l, v)| {
                if v.shown || v.hidden_since.is_none() {
                    v.hidden_since = Some(now);
                }
                v.shown = false;
                l.clone()
            })
            .collect()
    };
    for l in labels {
        if let Some(wv) = app.get_webview(&l) {
            let _ = wv.hide();
        }
    }
}

pub fn set_rect(app: &AppHandle, x: f64, y: f64, w: f64, h: f64) {
    let core = app.state::<Core>();
    let (active, modal) = {
        let mut hs = lock(&core.host);
        hs.rect = (x, y, w, h);
        (hs.active.clone(), hs.modal)
    };
    // keep every page at the right size so showing one later needs no work
    let labels: Vec<String> = lock(&core.host).views.iter().filter(|(_, v)| v.kind == Kind::Page).map(|(l, _)| l.clone()).collect();
    for l in labels {
        apply_rect(app, &l);
    }
    if let (Some(a), false) = (active, modal) {
        if let Some(wv) = app.get_webview(&a) {
            let _ = wv.show();
        }
    }
}

/// The shell is showing a modal (hide the module so the modal isn't covered) or has closed it.
pub fn set_modal(app: &AppHandle, modal: bool) {
    let core = app.state::<Core>();
    let active = {
        let mut h = lock(&core.host);
        h.modal = modal;
        h.active.clone()
    };
    if let Some(a) = active {
        if let Some(wv) = app.get_webview(&a) {
            let _ = if modal { wv.hide() } else { wv.show() };
        }
    }
}

// ---------------------------------------------------------------- events to a module

pub fn eval_event(app: &AppHandle, label: &str, name: &str, payload: &Value) {
    if let Some(wv) = app.get_webview(label) {
        let js = format!("window.__ok&&window.__ok._dispatch({},{})", json!(name), payload);
        let _ = wv.eval(js);
    }
}

/// Send an event to one webview only. If the page hasn't said hello yet it is queued.
pub fn send_to_label(app: &AppHandle, label: &str, name: &str, payload: Value) {
    let core = app.state::<Core>();
    {
        let mut h = lock(&core.host);
        match h.views.get_mut(label) {
            Some(v) if !v.loaded => {
                v.queue.push((name.to_string(), payload));
                return;
            }
            None => return,
            _ => {}
        }
    }
    eval_event(app, label, name, &payload);
}

/// The labels of a module's other open webviews (never another module's, never the caller itself).
pub fn other_labels(views: &HashMap<String, View>, module: &str, from: &str) -> Vec<String> {
    views.iter().filter(|(l, v)| v.module == module && l.as_str() != from).map(|(l, _)| l.clone()).collect()
}

/// `ok.broadcast`: deliver to the module's other webviews only.
pub fn broadcast(app: &AppHandle, module: &str, from: &str, name: &str, payload: Value) {
    let labels = other_labels(&lock(&app.state::<Core>().host).views, module, from);
    for l in labels {
        send_to_label(app, &l, name, payload.clone());
    }
}

/// Tell every open module window about something global (for example the theme changed).
pub fn send_to_all_modules(app: &AppHandle, name: &str, payload: Value) {
    let labels: Vec<String> = lock(&app.state::<Core>().host).views.keys().cloned().collect();
    for l in labels {
        send_to_label(app, &l, name, payload.clone());
    }
}

/// Send an event to a module's open PAGES (not its pop-ups or hidden runs).
pub fn send_to_module_pages(app: &AppHandle, module: &str, name: &str, payload: Value) {
    let labels: Vec<String> = lock(&app.state::<Core>().host).views.iter().filter(|(_, v)| v.module == module && v.kind == Kind::Page).map(|(l, _)| l.clone()).collect();
    for l in labels {
        send_to_label(app, &l, name, payload.clone());
    }
}

/// Send an event to every open webview of one module.
pub fn send_to_module(app: &AppHandle, module: &str, name: &str, payload: Value) {
    let labels: Vec<String> = lock(&app.state::<Core>().host).views.iter().filter(|(_, v)| v.module == module).map(|(l, _)| l.clone()).collect();
    for l in labels {
        send_to_label(app, &l, name, payload.clone());
    }
}

pub fn mark_loaded(app: &AppHandle, label: &str) {
    let core = app.state::<Core>();
    let queued = {
        let mut h = lock(&core.host);
        match h.views.get_mut(label) {
            Some(v) => {
                v.loaded = true;
                v.last_pong = Instant::now();
                std::mem::take(&mut v.queue)
            }
            None => return,
        }
    };
    for (n, p) in queued {
        eval_event(app, label, &n, &p);
    }
}

pub fn pong(app: &AppHandle, label: &str) {
    let core = app.state::<Core>();
    let was_flagged = {
        let mut h = lock(&core.host);
        match h.views.get_mut(label) {
            Some(v) => {
                v.last_pong = Instant::now();
                std::mem::replace(&mut v.flagged, false)
            }
            None => return,
        }
    };
    if was_flagged {
        let _ = app.emit_to("main", "module-responsive", json!({ "label": label }));
    }
}

/// The user chose "Wait" on the not-responding prompt.
pub fn wait_more(app: &AppHandle, label: &str) {
    if let Some(v) = lock(&app.state::<Core>().host).views.get_mut(label) {
        v.flagged = false;
        v.wait_until = Some(Instant::now() + Duration::from_secs(15));
    }
}

/// Open a module page (creating the main window first if it was closed), then tell the page what ran.
/// The page may not exist yet, or may have been unloaded for being idle: the event waits until it says hello.
pub fn run_command(app: &AppHandle, module: &str, payload: Value) -> Result<(), String> {
    let created = crate::windows::ensure_main(app)?;
    let label = open_page(app, module, None)?;
    if !created {
        crate::windows::show_main(app);
    }
    let _ = app.emit_to("main", "navigate", json!({ "kind": "module", "id": module, "label": label }));
    send_to_label(app, &label, "command", payload);
    Ok(())
}

static HEADLESS_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A hidden window that only hosts hidden module pages (typed commands). It is never shown.
fn ensure_bg_window(app: &AppHandle) -> Result<(), String> {
    if app.get_window("bg").is_some() {
        return Ok(());
    }
    tauri::window::WindowBuilder::new(app, "bg")
        .title("OfficeKit background")
        .inner_size(400.0, 300.0)
        .visible(false)
        .skip_taskbar(true)
        .build()
        .map(|_| ())
        .map_err(|e| format!("Couldn't start the background page: {e}"))
}

/// Start a hidden page of a module and give it one event. The page calls `ok.done()` when finished; after 10 seconds the
/// core closes it anyway. `entry` is the page to run (a command's hidden page, or the module's first page).
fn spawn_headless(app: &AppHandle, module: &str, entry: &str, event: &str, payload: Value) -> Result<(), String> {
    let core = app.state::<Core>();
    ensure_bg_window(app)?;
    let label = format!("{LABEL_PREFIX}{module}_h_{}", HEADLESS_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    build_view(app, &label, module, entry, "bg", 0.0, 0.0, 400.0, 300.0)?;
    lock(&core.host).views.insert(label.clone(), new_view(module, Kind::Headless, "bg", false));
    core.log(&format!("HEADLESS-START {label} {:.1}", core.start.elapsed().as_secs_f64() * 1000.0));
    send_to_label(app, &label, event, payload);
    Ok(())
}

/// Typed command ("n buy toner" + Enter): run it in a hidden page of the module, no window shown.
pub fn run_headless(app: &AppHandle, module: &str, command_id: &str, text: String) -> Result<(), String> {
    let core = app.state::<Core>();
    let m = core.active_manifest(module).ok_or_else(|| "That module is switched off.".to_string())?;
    if core.needs_approval(&m) {
        return Err(format!("“{}” needs your approval first. Open it from the sidebar.", m.name));
    }
    let cmd = m.contributes.commands.iter().find(|c| c.id == command_id).ok_or_else(|| "That command doesn't exist.".to_string())?;
    let entry = cmd
        .entry
        .clone()
        .or_else(|| m.contributes.pages.first().map(|p| p.entry.clone()))
        .ok_or_else(|| "This module has no page to run the command in.".to_string())?;
    spawn_headless(app, module, &entry, "command", json!({ "commandId": command_id, "text": text, "source": "typed" }))
}

/// Wake a module for an event it must handle even though none of its pages is open (an alert's action button):
/// a hidden page of its first typed command, or else its first page.
pub fn run_headless_event(app: &AppHandle, module: &str, event: &str, payload: Value) -> Result<(), String> {
    let core = app.state::<Core>();
    let m = core.active_manifest(module).ok_or_else(|| "That module is switched off.".to_string())?;
    if core.needs_approval(&m) {
        return Err(format!("“{}” needs your approval first.", m.name));
    }
    let entry = m
        .contributes
        .commands
        .iter()
        .find_map(|c| c.entry.clone())
        .or_else(|| m.contributes.pages.first().map(|p| p.entry.clone()))
        .ok_or_else(|| "This module has no page to wake.".to_string())?;
    spawn_headless(app, module, &entry, event, payload)
}

/// Reload a module's open pages (development builds: its files changed).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn reload_module_views(app: &AppHandle, module: &str) {
    let core = app.state::<Core>();
    let labels: Vec<String> = {
        let mut h = lock(&core.host);
        let now = Instant::now();
        h.views
            .iter_mut()
            .filter(|(_, v)| v.module == module && v.kind != Kind::Headless)
            .map(|(l, v)| {
                v.loaded = false;
                v.queue.clear();
                v.last_pong = now;
                v.flagged = false;
                l.clone()
            })
            .collect()
    };
    for l in labels {
        if let Some(wv) = app.get_webview(&l) {
            let _ = wv.eval("location.reload()");
        }
    }
}

// ---------------------------------------------------------------- pop-up window

fn monitor_for(app: &AppHandle) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

pub fn ensure_popup(app: &AppHandle) -> Result<(), String> {
    if app.get_window("popup").is_some() {
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("index.html?view=popup".into()))
        .title("OfficeKit Quick Search")
        .inner_size(680.0, 420.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
        .map_err(|e| format!("Couldn't create the pop-up: {e}"))?;
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            // Right after showing, Windows reports a spurious focus loss (focus moving to the child webview, or the
            // hotkey's modifier keys still being held); ignore it so the pop-up doesn't vanish immediately.
            if popup_shown_at().lock().map(|t| t.elapsed() < POPUP_BLUR_GRACE).unwrap_or(false) {
                return;
            }
            hide_popup(&handle);
        }
    });
    Ok(())
}

const POPUP_BLUR_GRACE: Duration = Duration::from_millis(600);

fn popup_shown_at() -> &'static std::sync::Mutex<Instant> {
    static T: std::sync::OnceLock<std::sync::Mutex<Instant>> = std::sync::OnceLock::new();
    T.get_or_init(|| std::sync::Mutex::new(Instant::now() - Duration::from_secs(60)))
}

fn mark_popup_shown() {
    if let Ok(mut t) = popup_shown_at().lock() {
        *t = Instant::now();
    }
}

fn place_popup(app: &AppHandle, w: f64, h: f64) {
    let Some(win) = app.get_window("popup") else { return };
    let _ = win.set_size(LogicalSize::new(w, h));
    if let Some(m) = monitor_for(app) {
        let s = m.scale_factor();
        let (pw, ph) = ((w * s) as i32, (h * s) as i32);
        let mp = m.position();
        let ms = m.size();
        let x = mp.x + (ms.width as i32 - pw) / 2;
        let y = mp.y + (ms.height as i32 - ph) / 3;
        let _ = win.set_position(PhysicalPosition::new(x, y));
        let _ = PhysicalSize::new(pw, ph);
    }
}

fn hide_popup_views(app: &AppHandle) {
    let core = app.state::<Core>();
    let labels: Vec<String> = {
        let mut h = lock(&core.host);
        let now = Instant::now();
        h.views
            .iter_mut()
            .filter(|(_, v)| v.kind == Kind::Popup)
            .map(|(l, v)| {
                if v.shown {
                    v.shown = false;
                    v.hidden_since = Some(now);
                }
                l.clone()
            })
            .collect()
    };
    for l in labels {
        if let Some(wv) = app.get_webview(&l) {
            let _ = wv.hide();
        }
    }
}

pub fn hide_popup(app: &AppHandle) {
    if let Some(w) = app.get_window("popup") {
        let _ = w.hide();
    }
    hide_popup_views(app);
}

/// Show Quick Search in the pop-up window.
pub fn show_search(app: &AppHandle) {
    if ensure_popup(app).is_err() {
        return;
    }
    hide_popup_views(app);
    lock(&app.state::<Core>().host).popup_mode = "search".into();
    place_popup(app, 680.0, 420.0);
    let _ = app.emit_to("popup", "popup-open", json!({ "mode": "search" }));
    mark_popup_shown();
    if let Some(w) = app.get_window("popup") {
        let _ = w.show();
        let _ = w.set_focus();
    }
    let core = app.state::<Core>();
    core.log(&format!("POPUP-SHOWN {:.1}", core.start.elapsed().as_secs_f64() * 1000.0));
}

/// Show a module's pop-up page in the pop-up window.
pub fn show_module_popup(app: &AppHandle, module: &str, popup: &str) -> Result<(), String> {
    let core = app.state::<Core>();
    let m = core.active_manifest(module).ok_or_else(|| "That module is switched off.".to_string())?;
    let pu = m.contributes.popups.iter().find(|p| p.id == popup).ok_or_else(|| "That pop-up doesn't exist.".to_string())?;
    ensure_popup(app)?;
    hide_popup_views(app);
    let label = popup_label(module, popup);
    let (w, h) = (pu.width as f64, pu.height as f64);
    place_popup(app, w, h);
    lock(&core.host).popup_mode = format!("module:{label}");
    let exists = lock(&core.host).views.contains_key(&label);
    if !exists {
        build_view(app, &label, module, &pu.entry, "popup", 0.0, 0.0, w, h)?;
        lock(&core.host).views.insert(label.clone(), new_view(module, Kind::Popup, "popup", true));
    }
    {
        let mut hs = lock(&core.host);
        if let Some(v) = hs.views.get_mut(&label) {
            v.shown = true;
            v.hidden_since = None;
        }
    }
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.set_bounds(Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: LogicalSize::new(w, h).into() });
        let _ = wv.show();
    }
    let _ = app.emit_to("popup", "popup-open", json!({ "mode": "module", "label": label }));
    mark_popup_shown();
    if let Some(win) = app.get_window("popup") {
        let _ = win.show();
        let _ = win.set_focus();
    }
    if let Some(wv) = app.get_webview(&label) {
        let _ = wv.set_focus();
    }
    Ok(())
}

// ---------------------------------------------------------------- background: watchdog + idle unload

pub fn start_background(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_ping_round = Instant::now() - Duration::from_secs(10);
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let core = app.state::<Core>();
            let now = Instant::now();
            let ping_round = now.duration_since(last_ping_round) >= Duration::from_secs(2);
            if ping_round {
                last_ping_round = now;
            }
            let idle = idle_limit(&core);
            let mut to_ping: Vec<String> = vec![];
            let mut flagged: Vec<(String, String)> = vec![];
            let mut to_destroy: Vec<String> = vec![];
            {
                let mut h = lock(&core.host);
                for (label, v) in h.views.iter_mut() {
                    if ping_round && v.created.elapsed() > Duration::from_millis(300) {
                        v.last_ping = Some(now);
                        to_ping.push(label.clone());
                    }
                    let silent = now.duration_since(v.last_pong);
                    if v.kind == Kind::Headless {
                        // hidden runs get a hard limit instead of the "not responding" question
                        if v.created.elapsed() > HEADLESS_LIMIT {
                            to_destroy.push(label.clone());
                        }
                        continue;
                    }
                    if silent > Duration::from_secs(5) && !v.flagged && v.wait_until.map_or(true, |w| now > w) {
                        v.flagged = true;
                        flagged.push((label.clone(), v.module.clone()));
                    }
                    if let Some(since) = v.hidden_since {
                        if !v.shown && now.duration_since(since) > idle && !v.flagged {
                            to_destroy.push(label.clone());
                        }
                    }
                }
            }
            for l in to_ping {
                if let Some(wv) = app.get_webview(&l) {
                    let _ = wv.eval("window.__ok&&window.__ok._ping&&window.__ok._ping()");
                }
            }
            for (label, module) in flagged {
                let name = core.module(&module).and_then(|r| r.manifest.map(|m| m.name)).unwrap_or(module.clone());
                core.log(&format!("WATCHDOG flagged {label} as not responding"));
                let _ = app.emit_to("main", "module-unresponsive", json!({ "label": label, "id": module, "name": name }));
            }
            for l in to_destroy {
                core.log(&format!("idle unload {l}"));
                destroy(&app, &l);
            }
        }
    });
}
