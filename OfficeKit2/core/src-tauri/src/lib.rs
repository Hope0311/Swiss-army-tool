//! OfficeKit 2.0 core: a small app that every tool (module) plugs into.

// the in-app test harness only exists in test builds (cargo build --features autotest); see scripts/measure.ps1
#[cfg(feature = "autotest")]
mod autotest;
#[cfg(feature = "autotest")]
mod autotest3;
#[cfg(feature = "autotest")]
mod autotest4;
mod calls;
mod check;
mod commands;
mod devwatch;
mod extras;
mod host;
mod hotkeys;
mod manifest;
mod scheme;
mod search;
mod share;
mod sched;
mod state;
mod store;
mod windows;

use std::{path::PathBuf, time::Duration};

use serde_json::json;
use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::ShortcutState;

use state::{lock, Core};

/// Where modules are looked for: the data folder's `modules`, plus the repo's `OfficeKit2/modules` in dev builds.
fn module_roots(root: &std::path::Path) -> Vec<PathBuf> {
    let mut v = vec![root.join("modules")];
    if cfg!(debug_assertions) {
        v.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("modules"));
    }
    if let Ok(extra) = std::env::var("OK_MODULES_DIR") {
        v.push(PathBuf::from(extra));
    }
    v
}

fn on_hotkey(app: &tauri::AppHandle, key: String) {
    let app = app.clone();
    // creating windows from the hotkey callback would block the event loop, so hop to a thread
    std::thread::spawn(move || {
        let core = app.state::<Core>();
        core.log(&format!("HOTKEY {key} {:.1}", core.start.elapsed().as_secs_f64() * 1000.0));
        if key == hotkeys::SEARCH_KEY {
            host::show_search(&app);
            return;
        }
        let Some((module, hk)) = key.split_once(':') else { return };
        let Some(m) = core.active_manifest(module) else { return };
        let Some(h) = m.contributes.hotkeys.iter().find(|h| h.id == hk) else { return };
        let res = match &h.popup {
            Some(pu) => host::show_module_popup(&app, module, pu),
            None => host::run_command(&app, module, json!({ "commandId": hk, "source": "hotkey" })),
        };
        if let Err(e) = res {
            core.log(&format!("hotkey {key} failed: {e}"));
        }
    });
}

pub use check::check_module_cli;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (root, portable) = store::resolve_root();
    let _ = std::fs::create_dir_all(root.join("modules"));
    let roots = module_roots(&root);
    let hidden = std::env::args().any(|a| a == "--hidden");
    let core = Core::new(root.clone(), portable, roots);
    lock(&core.host).show_on_ready = !hidden;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| windows::show_main(app)))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let key = app.state::<Core>().hk.lock().ok().and_then(|h| h.active.get(&shortcut.id()).cloned());
                    if let Some(k) = key {
                        on_hotkey(app, k);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .register_uri_scheme_protocol("okmod", |ctx, req| {
            let core = ctx.app_handle().state::<Core>();
            let theme = lock(&core.settings).theme.clone();
            scheme::respond(req.uri().path(), &theme, |id| core.active_manifest(id).and_then(|_| core.module(id)).map(|r| r.dir))
        })
        .manage(core)
        .setup(move |app| {
            let handle = app.handle().clone();
            let core = app.state::<Core>();
            core.log("setup start");
            core.log(&format!("ROOT {} portable={}", core.root.display(), core.portable));
            let ms = core.rescan();
            core.log(&format!("startup scan: {} modules in {ms:.3} ms", lock(&core.mods).len()));
            // the daily backup copies all module data: keep it off the start-up path
            let r0 = root.clone();
            std::thread::spawn(move || store::daily_backup(&r0));
            windows::create_main(&handle)?;
            windows::create_tray(&handle)?;
            hotkeys::apply(&handle);
            // A shortcut another program already owns (for example Ctrl+Alt+Space) is skipped: say so, instead of failing silently.
            if !core.autotest {
                let problems: Vec<String> = lock(&core.hk).errors.values().cloned().collect();
                if !problems.is_empty() {
                    use tauri_plugin_notification::NotificationExt;
                    let _ = handle
                        .notification()
                        .builder()
                        .title("OfficeKit: a shortcut isn't working")
                        .body(format!("{} Change it in Settings > Hotkeys.", problems.join(" ")))
                        .show();
                }
            }
            sched::load_all(&core);
            sched::start(handle.clone());
            host::start_background(handle.clone());
            calls::start_store_flusher(handle.clone());
            devwatch::start(handle.clone());

            // The pop-up window is created lazily: about 3 seconds after start, or on first use.
            if std::env::var("OK_NOPOPUP").is_err() {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(3));
                    let _ = host::ensure_popup(&h);
                });
            }
            // a PC left on for days still gets a backup each day
            let r2 = root.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(3600));
                store::daily_backup(&r2);
            });
            #[cfg(feature = "autotest")]
            if core.autotest {
                autotest::start(handle.clone());
            }
            core.log("setup done");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            calls::module_call,
            commands::core_state,
            commands::modules_reload,
            commands::module_enable,
            commands::module_disable,
            commands::module_open,
            commands::module_hide_all,
            commands::module_set_rect,
            commands::modules_modal,
            commands::module_close,
            commands::module_wait,
            commands::module_setting_set,
            commands::settings_set,
            commands::hotkey_set,
            commands::search_query,
            commands::search_run,
            commands::popup_hide,
            commands::popup_state,
            commands::app_ready,
            commands::app_quit,
            commands::open_modules_folder,
            commands::open_data_folder,
            commands::autostart_get,
            commands::autostart_set,
            commands::log_line,
            commands::data_dir_pick,
            commands::data_dir_set,
            commands::alert_state,
            commands::alert_answer,
            commands::alert_resize,
            commands::alert_ready,
        ])
        .build(tauri::generate_context!())
        .expect("error while building OfficeKit");

    app.run(|app, event| match event {
        // closing the main window to the tray must not quit the app
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        RunEvent::Exit => commands::flush_everything(app),
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    /// build.rs lists the commands for the access rules; lib.rs registers the handlers.
    /// If they ever drift apart a command silently stops working (or worse, isn't gated), so keep them equal.
    #[test]
    fn build_rs_command_list_matches_the_registered_handlers() {
        let build = include_str!("../build.rs");
        let lib = include_str!("lib.rs");
        let listed: std::collections::BTreeSet<String> =
            build[build.find("&[").unwrap()..build.find("];").unwrap()].split('"').enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, s)| s.to_string()).filter(|s| !s.is_empty()).collect();
        let start = lib.find("generate_handler![").unwrap() + "generate_handler![".len();
        let end = start + lib[start..].find(']').unwrap();
        let registered: std::collections::BTreeSet<String> =
            lib[start..end].split(',').map(|s| s.trim().rsplit("::").next().unwrap_or("").to_string()).filter(|s| !s.is_empty()).collect();
        assert_eq!(listed, registered);
    }

    /// The capability files must grant module_call to module webviews and nothing else.
    #[test]
    fn capabilities_grant_module_webviews_only_the_one_door() {
        let module: serde_json::Value = serde_json::from_str(include_str!("../capabilities/module.json")).unwrap();
        assert_eq!(module["permissions"], serde_json::json!(["allow-module-call"]));
        assert_eq!(module["webviews"], serde_json::json!(["mod-*"]));
        assert!(module.get("windows").is_none(), "windows would also cover child webviews of that window");
        let shell: serde_json::Value = serde_json::from_str(include_str!("../capabilities/shell.json")).unwrap();
        assert!(shell.get("windows").is_none(), "a window grant would leak to module webviews inside it");
        let wv: Vec<&str> = shell["webviews"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
        assert_eq!(wv, vec!["main", "popup"]);
        let perms = shell["permissions"].to_string();
        assert!(!perms.contains("allow-module-call"));
        assert!(!perms.contains("alert"), "the shell windows don't get the alert window's commands");
        // the alert window (drawn by the core) gets only its own four commands and events, nothing that approves or opens modules
        let alert: serde_json::Value = serde_json::from_str(include_str!("../capabilities/alert.json")).unwrap();
        assert_eq!(alert["webviews"], serde_json::json!(["alert"]));
        assert!(alert.get("windows").is_none());
        assert_eq!(alert["permissions"], serde_json::json!(["core:event:default", "allow-alert-state", "allow-alert-answer", "allow-alert-resize", "allow-alert-ready"]));
    }
}
