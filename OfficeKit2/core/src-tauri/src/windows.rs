//! The main window and the tray. The main window is created hidden and shown by the shell once it has
//! drawn (no white flash); closing it frees it (and every module webview in it), like OfficeKit 1.0.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

use crate::{host, state::{lock, Core}};

pub fn create_main(app: &AppHandle) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("OfficeKit")
        .inner_size(1120.0, 740.0)
        .min_inner_size(860.0, 540.0)
        .center()
        .visible(false)
        .build()?;
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { api, .. } = e {
            api.prevent_close();
            let h = handle.clone();
            // free the window and every module in it; do it off the UI thread
            std::thread::spawn(move || {
                host::destroy_parent(&h, "main");
                if let Some(w) = h.get_window("main") {
                    let _ = w.destroy();
                }
            });
        }
    });
    Ok(())
}

/// Make sure the main window exists (it may have been closed to the tray). Returns true when it had to be created;
/// a freshly created window shows itself once the shell has drawn.
pub fn ensure_main(app: &AppHandle) -> Result<bool, String> {
    lock(&app.state::<Core>().host).show_on_ready = true;
    if app.get_window("main").is_some() {
        return Ok(false);
    }
    create_main(app).map_err(|e| format!("Couldn't open the OfficeKit window: {e}"))?;
    Ok(true)
}

/// Show the main window, creating it if it was closed to the tray.
pub fn show_main(app: &AppHandle) {
    let core = app.state::<Core>();
    lock(&core.host).show_on_ready = true;
    if let Some(w) = app.get_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if app.get_window("main").is_some() {
            return;
        }
        if let Err(e) = create_main(&app) {
            eprintln!("couldn't open the main window: {e}");
        }
    });
}

pub fn navigate_settings(app: &AppHandle) {
    show_main(app);
    let _ = app.emit_to("main", "navigate", serde_json::json!({ "kind": "settings" }));
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open OfficeKit", true, None::<&str>)?;
    let search = MenuItem::with_id(app, "search", "Quick Search", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &search, &settings, &sep, &quit])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("OfficeKit")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => show_main(app),
            "search" => {
                let a = app.clone();
                std::thread::spawn(move || host::show_search(&a));
            }
            "settings" => navigate_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}
