//! Global hotkeys. A failure to register one is reported, never fatal.

use std::collections::HashMap;

use tauri::{AppHandle, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::{
    state::{lock, AppState},
    windows,
};

pub const DEFAULTS: [(&str, &str); 4] = [
    ("palette", "Ctrl+Alt+Space"),
    ("quicknote", "Ctrl+Alt+N"),
    ("templates", "Ctrl+Alt+T"),
    ("qreminder", "Ctrl+Alt+R"),
];

/// The module a shortcut belongs to; switching that module off in Settings frees the shortcut for other programs.
fn module_of(action: &str) -> Option<&'static str> {
    match action {
        "quicknote" => Some("notes"),
        "templates" => Some("templates"),
        "qreminder" => Some("reminders"),
        _ => None,
    }
}

fn friendly(accel: &str, e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("already") || l.contains("register") {
        format!("Another program is already using {accel}. Pick a different shortcut.")
    } else {
        format!("“{accel}” isn't a shortcut Windows can use. Try something like Ctrl+Alt+K.")
    }
}

/// Register the wanted shortcuts (action -> accelerator). Returns action -> problem for those that failed.
pub fn apply(app: &AppHandle, wanted: &HashMap<String, String>, disabled: &[String]) -> HashMap<String, String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut errors = HashMap::new();
    for (action, default) in DEFAULTS {
        if module_of(action).is_some_and(|m| disabled.iter().any(|d| d == m)) {
            continue;
        }
        let accel = wanted.get(action).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or(default).to_string();
        let handle = app.clone();
        let mode = action.to_string();
        let res = gs.on_shortcut(accel.as_str(), move |_app, _sc, ev| {
            if ev.state() == ShortcutState::Pressed {
                windows::show_popup(&handle, &mode);
            }
        });
        if let Err(e) = res {
            errors.insert(action.to_string(), friendly(&accel, &e.to_string()));
        }
    }
    errors
}

#[tauri::command]
pub fn hotkeys_apply(app: AppHandle, state: State<AppState>, map: HashMap<String, String>, disabled: Vec<String>) -> HashMap<String, String> {
    let errors = apply(&app, &map, &disabled);
    *lock(&state.hotkey_errors) = errors.clone();
    errors
}

#[tauri::command]
pub fn hotkeys_status(state: State<AppState>) -> HashMap<String, String> {
    lock(&state.hotkey_errors).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_follow_their_module() {
        assert_eq!(module_of("quicknote"), Some("notes"));
        assert_eq!(module_of("qreminder"), Some("reminders"));
        assert_eq!(module_of("palette"), None);
    }

    #[test]
    fn messages_are_plain_english() {
        assert!(friendly("Ctrl+Alt+N", "HotKey already registered").contains("already using"));
        assert!(friendly("Banana", "couldn't parse").contains("isn't a shortcut"));
    }
}
