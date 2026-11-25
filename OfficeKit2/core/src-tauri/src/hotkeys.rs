//! Global hotkeys from manifests (plus Quick Search). A conflict or a failure to register is
//! reported in plain English and the shortcut is simply left unregistered; it never crashes anything.

use std::collections::HashMap;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::state::{lock, Core};

pub const SEARCH_KEY: &str = "core.search";
pub const SEARCH_DEFAULT: &str = "Ctrl+Alt+Space";

/// One hotkey somebody asked for: its stable key ("core.search" or "<module>:<hotkey id>"), a title and the shortcut.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub key: String,
    pub title: String,
    pub accel: String,
}

#[derive(Default)]
pub struct HotkeyState {
    /// shortcut id -> hotkey key
    pub active: HashMap<u32, String>,
    /// hotkey key -> problem text
    pub errors: HashMap<String, String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyRow {
    pub key: String,
    pub title: String,
    pub module: String,
    pub accel: String,
    pub default: String,
    pub error: Option<String>,
}

pub fn friendly(accel: &str, e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("already") || l.contains("register") {
        format!("Another program is already using {accel}. Pick a different shortcut.")
    } else {
        format!("“{accel}” isn't a shortcut Windows can use. Try something like Ctrl+Alt+K.")
    }
}

/// Work out which of the wanted shortcuts can be used. Pure (no OS calls), so it can be tested.
/// Earlier entries win a clash; the later one gets a plain-English message naming who has it.
pub fn plan(wanted: &[Wanted]) -> (Vec<(String, Shortcut)>, HashMap<String, String>) {
    let mut ok: Vec<(String, Shortcut)> = Vec::new();
    let mut taken: HashMap<u32, String> = HashMap::new(); // shortcut id -> title of the owner
    let mut errors = HashMap::new();
    for w in wanted {
        match w.accel.parse::<Shortcut>() {
            Err(e) => {
                errors.insert(w.key.clone(), friendly(&w.accel, &e.to_string()));
            }
            Ok(sc) => {
                if let Some(owner) = taken.get(&sc.id()) {
                    errors.insert(w.key.clone(), format!("{} is already used by “{owner}”. Pick a different shortcut.", w.accel));
                } else {
                    taken.insert(sc.id(), w.title.clone());
                    ok.push((w.key.clone(), sc));
                }
            }
        }
    }
    (ok, errors)
}

/// Everything that should be registered right now: Quick Search, then every hotkey of every switched-on module.
pub fn wanted_now(core: &Core) -> Vec<Wanted> {
    let overrides = lock(&core.settings).hotkeys.clone();
    let mut v = vec![Wanted {
        key: SEARCH_KEY.into(),
        title: "Quick Search".into(),
        accel: overrides.get(SEARCH_KEY).cloned().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| SEARCH_DEFAULT.into()),
    }];
    let ids: Vec<String> = lock(&core.mods).iter().map(|m| m.id.clone()).collect();
    for id in ids {
        let Some(m) = core.active_manifest(&id) else { continue };
        for h in &m.contributes.hotkeys {
            let key = format!("{id}:{}", h.id);
            let accel = overrides.get(&key).cloned().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| h.default.clone());
            v.push(Wanted { key, title: format!("{} - {}", m.name, h.title), accel });
        }
    }
    v
}

/// Register everything. Returns nothing; problems are stored in `HotkeyState.errors`.
pub fn apply(app: &AppHandle) {
    let core = app.state::<Core>();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let wanted = wanted_now(&core);
    let (ok, mut errors) = plan(&wanted);
    let mut active = HashMap::new();
    for (key, sc) in ok {
        match gs.register(sc) {
            Ok(_) => {
                active.insert(sc.id(), key);
            }
            Err(e) => {
                let accel = wanted.iter().find(|w| w.key == key).map(|w| w.accel.clone()).unwrap_or_default();
                errors.insert(key, friendly(&accel, &e.to_string()));
            }
        }
    }
    let mut hk = lock(&core.hk);
    hk.active = active;
    hk.errors = errors;
}

pub fn rows(core: &Core) -> Vec<HotkeyRow> {
    let overrides = lock(&core.settings).hotkeys.clone();
    let errors = lock(&core.hk).errors.clone();
    let mut rows = vec![HotkeyRow {
        key: SEARCH_KEY.into(),
        title: "Quick Search".into(),
        module: "OfficeKit".into(),
        accel: overrides.get(SEARCH_KEY).cloned().unwrap_or_else(|| SEARCH_DEFAULT.into()),
        default: SEARCH_DEFAULT.into(),
        error: errors.get(SEARCH_KEY).cloned(),
    }];
    let ids: Vec<String> = lock(&core.mods).iter().map(|m| m.id.clone()).collect();
    for id in ids {
        let Some(m) = core.active_manifest(&id) else { continue };
        for h in &m.contributes.hotkeys {
            let key = format!("{id}:{}", h.id);
            rows.push(HotkeyRow {
                accel: overrides.get(&key).cloned().unwrap_or_else(|| h.default.clone()),
                default: h.default.clone(),
                error: errors.get(&key).cloned(),
                key,
                title: h.title.clone(),
                module: m.name.clone(),
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(key: &str, title: &str, accel: &str) -> Wanted {
        Wanted { key: key.into(), title: title.into(), accel: accel.into() }
    }

    #[test]
    fn clash_between_modules_is_detected_and_named() {
        let (ok, err) = plan(&[w("core.search", "Quick Search", "Ctrl+Alt+Space"), w("a:one", "A - One", "Ctrl+Alt+K"), w("b:two", "B - Two", "ctrl+alt+k")]);
        assert_eq!(ok.len(), 2);
        assert!(err["b:two"].contains("already used by “A - One”"), "{}", err["b:two"]);
    }

    #[test]
    fn same_shortcut_in_different_spelling_still_clashes() {
        let (ok, err) = plan(&[w("a:one", "A", "Alt+Ctrl+K"), w("b:two", "B", "Control+Alt+K")]);
        assert_eq!(ok.len(), 1);
        assert!(err.contains_key("b:two"));
    }

    #[test]
    fn unparsable_shortcut_is_a_plain_message_not_a_crash() {
        let (ok, err) = plan(&[w("a:one", "A", "Banana"), w("a:two", "A2", ""), w("a:three", "A3", "Ctrl+Alt+J")]);
        assert_eq!(ok.len(), 1);
        assert!(err["a:one"].contains("isn't a shortcut Windows can use"));
        assert!(err.contains_key("a:two"));
    }

    #[test]
    fn friendly_messages() {
        assert!(friendly("Ctrl+Alt+N", "HotKey already registered").contains("already using"));
        assert!(friendly("Banana", "couldn't parse").contains("isn't a shortcut"));
    }
}
