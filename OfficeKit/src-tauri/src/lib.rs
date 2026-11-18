mod files;
mod hotkeys;
mod sched;
mod state;
mod storage;
mod windows;

use std::collections::HashMap;

use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_main(app, None);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = storage::resolve_data_dir(&handle);
            let _ = std::fs::create_dir_all(&dir);
            app.manage(AppState::new(dir.clone()));
            storage::load_close_to_tray(&app.state::<AppState>());
            storage::daily_backup(&dir);

            let hidden = std::env::args().any(|a| a == "--hidden");
            windows::create_windows(&handle, !hidden)?;
            windows::create_tray(&handle)?;

            sched::load(&handle);
            sched::start_ticker(handle.clone());
            files::start_indexer(handle.clone());

            // Hotkeys: settings.json may hold custom bindings.
            let settings = storage::read_text(&dir.join("settings.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
            let wanted: HashMap<String, String> = settings
                .as_ref()
                .and_then(|v| v.get("hotkeys").cloned())
                .and_then(|h| serde_json::from_value(h).ok())
                .unwrap_or_default();
            let disabled: Vec<String> = settings
                .as_ref()
                .and_then(|v| v.get("disabledModules").cloned())
                .and_then(|h| serde_json::from_value(h).ok())
                .unwrap_or_default();
            let errors = hotkeys::apply(&handle, &wanted, &disabled);
            *state::lock(&app.state::<AppState>().hotkey_errors) = errors;

            // Hourly check so a PC left on for days still gets a backup each day.
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
                if let Some(s) = handle.try_state::<AppState>() {
                    storage::daily_backup(&s.dir());
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            storage::get_bootstrap,
            storage::complete_first_run,
            storage::set_data_dir,
            storage::data_read,
            storage::data_write,
            storage::notes_list,
            storage::note_write,
            storage::note_set_trashed,
            storage::note_append_today,
            storage::backup_now,
            storage::backups_list,
            storage::backup_restore,
            storage::read_file,
            storage::write_file,
            storage::unique_path,
            storage::path_exists,
            storage::open_path,
            storage::reveal_path,
            storage::open_mailto,
            storage::clipboard_text,
            storage::clipboard_html,
            storage::autostart_get,
            storage::autostart_set,
            sched::reminders_get,
            sched::reminder_save,
            sched::reminder_delete,
            sched::reminder_done,
            sched::reminder_snooze,
            sched::alerts_get,
            sched::timers_get,
            sched::timer_create,
            sched::timer_pause,
            sched::timer_resume,
            sched::timer_reset,
            sched::timer_add,
            sched::timer_dismiss,
            sched::timer_remove,
            files::files_reindex,
            files::files_status,
            files::files_search,
            files::files_recent,
            files::list_dir,
            files::expand_paths,
            files::is_dir,
            files::moves_apply,
            files::moves_undo,
            files::undo_peek,
            hotkeys::hotkeys_apply,
            hotkeys::hotkeys_status,
            windows::popup_show,
            windows::popup_hide,
            windows::main_show,
            windows::main_destroy,
            windows::alert_ready,
            windows::app_quit,
        ])
        .build(tauri::generate_context!())
        .expect("error while building OfficeKit")
        .run(|_app, event| {
            // Closing the last visible window must not quit: OfficeKit lives in the tray (the hidden pop-up keeps it alive).
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
