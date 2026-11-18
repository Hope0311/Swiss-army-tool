//! Windows, tray and pop-ups.
//!
//! The shared pop-up (quick note, search, templates, quick reminder) is created once at start-up, hidden, so it
//! appears instantly. The main window and the reminder pop-up are created on demand, and the main window is
//! destroyed when it is closed to the tray, so an idle OfficeKit keeps as little memory as possible.

use std::{sync::atomic::Ordering, time::Duration};

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::state::{err, AppState, Res};

/// Every webview must use identical browser args or WebView2 refuses to start the second one.
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

fn popup_size(mode: &str) -> (f64, f64) {
    match mode {
        "palette" => (680.0, 460.0),
        "templates" => (640.0, 440.0),
        "qreminder" => (560.0, 250.0),
        _ => (560.0, 270.0), // quicknote
    }
}

fn base<'a>(app: &'a AppHandle, label: &'a str, url: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into())).additional_browser_args(BROWSER_ARGS)
}

pub fn create_windows(app: &AppHandle, show_main: bool) -> tauri::Result<()> {
    let popup = base(app, "popup", "index.html")
        .title("OfficeKit")
        .inner_size(560.0, 270.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()?;
    let p = popup.clone();
    popup.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            let _ = p.hide();
        }
    });
    if show_main {
        create_main(app, None)?;
    }
    Ok(())
}

pub fn create_main(app: &AppHandle, route: Option<&str>) -> tauri::Result<WebviewWindow> {
    let url = match route {
        Some(r) => format!("index.html?route={}", r.replace('#', "%23")),
        None => "index.html".to_string(),
    };
    let main = base(app, "main", &url)
        .title("OfficeKit")
        .inner_size(1120.0, 740.0)
        .min_inner_size(860.0, 540.0)
        .center()
        .build()?;
    let handle = app.clone();
    main.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { api, .. } = e {
            api.prevent_close();
            if handle.state::<AppState>().close_to_tray.load(Ordering::Relaxed) {
                // Let the page save anything pending, then free the window (and its memory).
                let _ = handle.emit_to("main", "before-close", ());
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(1500));
                    destroy_main(&h);
                });
            } else {
                handle.exit(0);
            }
        }
    });
    Ok(main)
}

pub fn destroy_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.destroy();
    }
}

fn create_alert(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    base(app, "alert", "index.html")
        .title("OfficeKit reminder")
        .inner_size(400.0, 280.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .build()
}

fn monitor_for(w: &WebviewWindow, app: &AppHandle) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|p| w.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| w.primary_monitor().ok().flatten())
}

/// Show the shared pop-up in the given mode ("quicknote", "palette", "templates", "qreminder").
pub fn show_popup(app: &AppHandle, mode: &str) {
    let Some(w) = app.get_webview_window("popup") else { return };
    let (lw, lh) = popup_size(mode);
    let _ = app.emit_to("popup", "popup-mode", mode);
    if let Some(m) = monitor_for(&w, app) {
        let s = m.scale_factor();
        let (pw, ph) = ((lw * s) as u32, (lh * s) as u32);
        let mp = m.position();
        let ms = m.size();
        let x = mp.x + (ms.width as i32 - pw as i32) / 2;
        let y = mp.y + (ms.height as i32 - ph as i32) / 3;
        let _ = w.set_size(PhysicalSize::new(pw, ph));
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
    let _ = w.set_focus();
}

/// Bottom-right of the screen, without taking keyboard focus. The window is created the first time it's
/// needed; once its page has loaded it asks to be shown (see `alert_ready`).
pub fn show_alert(app: &AppHandle) {
    let Some(w) = app.get_webview_window("alert") else {
        if let Err(e) = create_alert(app) {
            eprintln!("couldn't create the reminder pop-up: {e}");
        }
        return;
    };
    if let Some(m) = w.primary_monitor().ok().flatten() {
        let s = m.scale_factor();
        let (pw, ph) = ((400.0 * s) as i32, (280.0 * s) as i32);
        let wa = m.work_area();
        let margin = (16.0 * s) as i32;
        let x = wa.position.x + wa.size.width as i32 - pw - margin;
        let y = wa.position.y + wa.size.height as i32 - ph - margin;
        let _ = w.set_size(PhysicalSize::new(pw as u32, ph as u32));
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
}

pub fn hide_popup(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.hide();
    }
}

pub fn show_main(app: &AppHandle, route: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        if let Some(r) = route {
            let _ = app.emit_to("main", "navigate", r);
        }
        return;
    }
    let app = app.clone();
    let route = route.map(String::from);
    std::thread::spawn(move || {
        if app.get_webview_window("main").is_some() {
            return;
        }
        match create_main(&app, route.as_deref()) {
            Ok(w) => {
                let _ = w.set_focus();
            }
            Err(e) => eprintln!("couldn't open the main window: {e}"),
        }
    });
}

#[tauri::command]
pub fn popup_show(app: AppHandle, mode: String) {
    show_popup(&app, &mode);
}

#[tauri::command]
pub fn popup_hide(app: AppHandle, label: Option<String>) {
    hide_popup(&app, label.as_deref().unwrap_or("popup"));
}

#[tauri::command]
pub fn main_show(app: AppHandle, route: Option<String>) {
    show_main(&app, route.as_deref());
}

/// Called by the main window once it has saved its pending work after a close request.
#[tauri::command]
pub fn main_destroy(app: AppHandle) {
    destroy_main(&app);
}

/// Called by the reminder pop-up when its page is ready and something is waiting.
#[tauri::command]
pub fn alert_ready(app: AppHandle) {
    show_alert(&app);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}

pub fn create_tray(app: &AppHandle) -> Res<()> {
    let open = MenuItem::with_id(app, "open", "Open OfficeKit", true, None::<&str>).map_err(err)?;
    let note = MenuItem::with_id(app, "note", "Quick note", true, None::<&str>).map_err(err)?;
    let rem = MenuItem::with_id(app, "reminder", "New reminder", true, None::<&str>).map_err(err)?;
    let timers = MenuItem::with_id(app, "timers", "Timers", true, None::<&str>).map_err(err)?;
    let sep = PredefinedMenuItem::separator(app).map_err(err)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>).map_err(err)?;
    let menu = Menu::with_items(app, &[&open, &note, &rem, &timers, &sep, &quit]).map_err(err)?;

    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("OfficeKit")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show_main(app, None),
            "note" => show_popup(app, "quicknote"),
            "reminder" => show_popup(app, "qreminder"),
            "timers" => show_main(app, Some("reminders")),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show_main(tray.app_handle(), None);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app).map_err(err)?;
    Ok(())
}
