//! Shared core state: settings, the module registry and the permission rules.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Instant, SystemTime},
};

use base64::{engine::general_purpose::STANDARD as B64, Engine};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    hotkeys::HotkeyState,
    host::Host,
    manifest::{self, Manifest, ManifestCache, ModuleRec},
    sched::Sched,
    search::SearchIndex,
    store::{self, StoreState},
};

/// Lock a mutex, recovering the data if another thread panicked while holding it.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Approval {
    pub version: String,
    pub permissions: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct CoreSettings {
    pub theme: String,
    pub idle_minutes: u32,
    pub approvals: HashMap<String, Approval>,
    pub enabled: HashMap<String, bool>,
    pub hotkeys: HashMap<String, String>,
    pub module_settings: HashMap<String, Map<String, Value>>,
}

impl Default for CoreSettings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            idle_minutes: 10,
            approvals: HashMap::new(),
            enabled: HashMap::new(),
            hotkeys: HashMap::new(),
            module_settings: HashMap::new(),
        }
    }
}

/// Everything the user sees about one module.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub icon: Option<String>,
    /// The icon file as a `data:` address the shell can draw (None when there is no usable icon).
    pub icon_data: Option<String>,
    /// Plain-English notes for Settings → Modules (for example a typed-command prefix that was ignored).
    pub notices: Vec<String>,
    /// "on" | "off" | "broken"
    pub status: String,
    pub reason: Option<String>,
    pub needs_approval: bool,
    pub permissions: Vec<PermInfo>,
    pub manifest: Option<Manifest>,
    pub settings_values: Map<String, Value>,
}

#[derive(Serialize, Clone, Debug)]
pub struct PermInfo {
    pub id: String,
    pub text: String,
    pub granted: bool,
}

pub struct Core {
    pub root: PathBuf,
    pub portable: bool,
    pub module_roots: Vec<PathBuf>,
    pub start: Instant,
    pub autotest: bool,
    pub cache: Mutex<ManifestCache>,
    pub mods: Mutex<Vec<ModuleRec>>,
    pub settings: Mutex<CoreSettings>,
    pub stores: Mutex<HashMap<String, StoreState>>,
    pub search: Mutex<SearchIndex>,
    pub host: Mutex<Host>,
    pub hk: Mutex<HotkeyState>,
    /// opaque file handle -> (module id, path the user picked)
    pub picks: Mutex<HashMap<String, (String, PathBuf)>>,
    /// icon file -> (its modified time, the data: address)
    pub icons: Mutex<HashMap<PathBuf, (SystemTime, Option<String>)>>,
    /// The scheduler: every module's jobs and the alerts being shown. `sched_cv` wakes the ticker when it changes.
    pub sched: Mutex<Sched>,
    pub sched_cv: std::sync::Condvar,
    /// `ok.ui.badge`: module id -> number shown next to its sidebar entry.
    pub badges: Mutex<HashMap<String, u32>>,
}

fn m_name(m: Option<&Manifest>) -> String {
    m.map(|m| m.name.clone()).unwrap_or_default()
}

/// A command a user can run by typing its prefix in Quick Search ("n buy toner").
#[derive(Clone, Debug, PartialEq)]
pub struct TypedCmd {
    pub module: String,
    pub module_name: String,
    pub command_id: String,
    pub title: String,
}

/// Work out who owns each typed-command prefix. Manifests are taken in order (the core passes them sorted by id), so the
/// first module to ask keeps the prefix; a later module that asks for the same one is told in plain English.
pub fn build_prefix_table(manifests: &[Manifest]) -> (HashMap<String, TypedCmd>, Vec<(String, String)>) {
    let mut table: HashMap<String, TypedCmd> = HashMap::new();
    let mut notices = vec![];
    for m in manifests {
        for c in &m.contributes.commands {
            let Some(p) = &c.prefix else { continue };
            if let Some(owner) = table.get(p) {
                notices.push((m.id.clone(), format!("The typed-command prefix “{p}” (for “{}”) is ignored because “{}” already uses it.", c.title, owner.module_name)));
            } else {
                table.insert(p.clone(), TypedCmd { module: m.id.clone(), module_name: m.name.clone(), command_id: c.id.clone(), title: c.title.clone() });
            }
        }
    }
    (table, notices)
}

impl Core {
    pub fn new(root: PathBuf, portable: bool, module_roots: Vec<PathBuf>) -> Core {
        let settings = store::read_text(&root.join("core.json"))
            .and_then(|s| serde_json::from_str::<CoreSettings>(&s).ok())
            .unwrap_or_default();
        Core {
            root,
            portable,
            module_roots,
            start: Instant::now(),
            autotest: cfg!(feature = "autotest") && std::env::var("OK_AUTOTEST").is_ok(),
            cache: Mutex::new(ManifestCache::default()),
            mods: Mutex::new(Vec::new()),
            settings: Mutex::new(settings),
            stores: Mutex::new(HashMap::new()),
            search: Mutex::new(SearchIndex::default()),
            host: Mutex::new(Host::default()),
            hk: Mutex::new(HotkeyState::default()),
            picks: Mutex::new(HashMap::new()),
            icons: Mutex::new(HashMap::new()),
            sched: Mutex::new(Sched::default()),
            sched_cv: std::sync::Condvar::new(),
            badges: Mutex::new(HashMap::new()),
        }
    }

    /// Every switched-on module's manifest, sorted by id.
    pub fn active_manifests(&self) -> Vec<Manifest> {
        let ids: Vec<String> = lock(&self.mods).iter().map(|m| m.id.clone()).collect();
        ids.iter().filter_map(|id| self.active_manifest(id)).collect()
    }

    pub fn prefix_table(&self) -> (HashMap<String, TypedCmd>, Vec<(String, String)>) {
        build_prefix_table(&self.active_manifests())
    }

    /// The module's icon as a `data:` address (svg, png, jpg, webp or ico, up to 200 KB), cached by modified time.
    pub fn icon_data(&self, dir: &Path, icon: &str) -> Option<String> {
        let p = dir.join(icon);
        let real = std::fs::canonicalize(&p).ok()?;
        if !real.starts_with(std::fs::canonicalize(dir).ok()?) {
            return None;
        }
        let meta = std::fs::metadata(&real).ok()?;
        if !meta.is_file() || meta.len() > 200_000 {
            return None;
        }
        let mt = meta.modified().ok()?;
        if let Some((t, v)) = lock(&self.icons).get(&real) {
            if *t == mt {
                return v.clone();
            }
        }
        let mime = match real.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "ico" => "image/x-icon",
            _ => return None,
        };
        let data = std::fs::read(&real).ok().map(|b| format!("data:{mime};base64,{}", B64.encode(b)));
        lock(&self.icons).insert(real, (mt, data.clone()));
        data
    }

    pub fn log(&self, msg: &str) {
        if !self.autotest {
            return;
        }
        use std::io::Write;
        let line = format!("[{:>9.1}ms] {}\n", self.start.elapsed().as_secs_f64() * 1000.0, msg);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join("core-log.txt")) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    pub fn rescan(&self) -> f64 {
        let t = Instant::now();
        let recs = lock(&self.cache).scan(&self.module_roots);
        *lock(&self.mods) = recs;
        t.elapsed().as_secs_f64() * 1000.0
    }

    pub fn save_settings(&self) -> Result<(), String> {
        let s = lock(&self.settings).clone();
        let json = serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?;
        store::atomic_write(&self.root.join("core.json"), &json)
    }

    pub fn module(&self, id: &str) -> Option<ModuleRec> {
        lock(&self.mods).iter().find(|m| m.id == id).cloned()
    }

    /// The module's manifest, but only while the module is switched on (and valid).
    pub fn active_manifest(&self, id: &str) -> Option<Manifest> {
        let m = self.module(id)?.manifest?;
        let s = lock(&self.settings);
        (s.enabled.get(id).copied().unwrap_or(false) && s.approvals.contains_key(id)).then_some(m)
    }

    /// True when the module asks for something the user hasn't approved yet.
    pub fn needs_approval(&self, m: &Manifest) -> bool {
        let s = lock(&self.settings);
        match s.approvals.get(&m.id) {
            None => true,
            Some(a) => m.grants().iter().any(|p| !a.permissions.contains(p)),
        }
    }

    /// The permission rule: it must be declared in the manifest AND approved by the user.
    pub fn permission_ok(&self, m: &Manifest, perm: &str) -> bool {
        if !m.grants().iter().any(|p| p == perm) {
            return false;
        }
        lock(&self.settings).approvals.get(&m.id).is_some_and(|a| a.permissions.iter().any(|p| p == perm))
    }

    /// The words shown for one thing the user is asked to approve (a permission, or `uses:module/share`).
    pub fn grant_text(&self, grant: &str) -> String {
        let Some(r) = grant.strip_prefix("uses:") else { return manifest::permission_text(grant).to_string() };
        let (module, share) = r.split_once('/').unwrap_or((r, ""));
        let provider = self.module(module).and_then(|r| r.manifest);
        match provider.as_ref().and_then(|m| m.contributes.shares.iter().find(|s| s.id == share).map(|s| (m_name(provider.as_ref()), s.title.clone()))) {
            Some((name, title)) => format!("Read {title} from {name}"),
            None => format!("Read shared data from the module “{module}” (it isn't installed, so this does nothing yet)"),
        }
    }

    pub fn setting_value(&self, m: &Manifest, key: &str) -> Option<Value> {
        let def = m.contributes.settings.iter().find(|s| s.key == key)?;
        let s = lock(&self.settings);
        Some(s.module_settings.get(&m.id).and_then(|v| v.get(key)).cloned().unwrap_or_else(|| manifest::setting_default(def)))
    }

    pub fn module_infos(&self) -> Vec<ModuleInfo> {
        let mods = lock(&self.mods).clone();
        let (_, notices) = self.prefix_table();
        mods.iter()
            .map(|r| {
                let mut i = self.info_for(r);
                i.notices = notices.iter().filter(|(id, _)| *id == i.id).map(|(_, t)| t.clone()).collect();
                i
            })
            .collect()
    }

    pub fn info_for(&self, r: &ModuleRec) -> ModuleInfo {
        let s = lock(&self.settings).clone();
        match &r.manifest {
            None => ModuleInfo {
                id: r.id.clone(),
                name: r.id.clone(),
                version: String::new(),
                author: String::new(),
                description: String::new(),
                icon: None,
                icon_data: None,
                notices: vec![],
                status: "broken".into(),
                reason: r.error.clone(),
                needs_approval: false,
                permissions: vec![],
                manifest: None,
                settings_values: Map::new(),
            },
            Some(m) => {
                let appr = s.approvals.get(&m.id);
                let on = s.enabled.get(&m.id).copied().unwrap_or(false) && appr.is_some();
                let mut values = Map::new();
                for def in &m.contributes.settings {
                    let v = s.module_settings.get(&m.id).and_then(|v| v.get(&def.key)).cloned().unwrap_or_else(|| manifest::setting_default(def));
                    values.insert(def.key.clone(), v);
                }
                ModuleInfo {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    version: m.version.clone(),
                    author: m.author.clone(),
                    description: m.description.clone(),
                    icon: m.icon.clone(),
                    icon_data: m.icon.as_ref().and_then(|i| self.icon_data(&r.dir, i)),
                    notices: vec![],
                    status: if on { "on" } else { "off" }.into(),
                    reason: None,
                    needs_approval: m.grants().iter().any(|p| !appr.is_some_and(|a| a.permissions.contains(p))) || appr.is_none(),
                    permissions: m
                        .grants()
                        .iter()
                        .map(|p| PermInfo { id: p.clone(), text: self.grant_text(p), granted: appr.is_some_and(|a| a.permissions.contains(p)) })
                        .collect(),
                    manifest: Some(m.clone()),
                    settings_values: values,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn man(id: &str, name: &str, prefix: Option<&str>) -> Manifest {
        let c = match prefix {
            Some(p) => format!(r#","contributes":{{"commands":[{{"id":"q","title":"{name}: quick","prefix":"{p}"}}]}}"#),
            None => String::new(),
        };
        serde_json::from_str(&format!(r#"{{"id":"{id}","name":"{name}","version":"0.1.0","api":1{c}}}"#)).unwrap()
    }

    #[test]
    fn the_first_module_keeps_a_prefix_and_the_later_one_is_told() {
        let (t, notes) = build_prefix_table(&[man("a-notes", "Notes", Some("n")), man("b-other", "Other", Some("n")), man("c-third", "Third", Some("t")), man("d-none", "None", None)]);
        assert_eq!(t["n"].module, "a-notes");
        assert_eq!(t["t"].module, "c-third");
        assert_eq!(t.len(), 2);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "b-other");
        assert!(notes[0].1.contains("“n”") && notes[0].1.contains("Notes"), "{}", notes[0].1);
    }

    #[test]
    fn only_switched_on_modules_hold_prefixes() {
        let core = Core::new(std::env::temp_dir().join("ok2-prefix-test"), false, vec![]);
        assert!(core.prefix_table().0.is_empty());
    }

    #[test]
    fn a_uses_entry_is_approved_like_a_permission_and_worded_with_the_providers_title() {
        let root = std::env::temp_dir().join(format!("ok2-uses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("modules/contacts")).unwrap();
        std::fs::write(
            root.join("modules/contacts/module.json"),
            r#"{"id":"contacts","name":"Contacts","version":"0.1.0","api":1,"contributes":{"shares":[{"id":"people","title":"names, companies and emails","fields":["name","company","email"]}]}}"#,
        )
        .unwrap();
        let core = Core::new(root.clone(), false, vec![root.join("modules")]);
        core.rescan();
        assert_eq!(core.grant_text("uses:contacts/people"), "Read names, companies and emails from Contacts");
        assert!(core.grant_text("uses:nobody/people").contains("isn't installed"));
        assert_eq!(core.grant_text("clipboard"), "Read and copy text on your clipboard");
        let consumer: Manifest = serde_json::from_str(r#"{"id":"templates","name":"T","version":"0.1.0","api":1,"permissions":["clipboard"],"uses":["contacts/people"]}"#).unwrap();
        assert!(core.needs_approval(&consumer), "nothing approved yet");
        lock(&core.settings).approvals.insert("templates".into(), Approval { version: "0.1.0".into(), permissions: vec!["clipboard".into()] });
        assert!(core.needs_approval(&consumer), "the permission alone isn't enough: the shared data was never approved");
        assert!(!core.permission_ok(&consumer, "uses:contacts/people"));
        lock(&core.settings).approvals.insert("templates".into(), Approval { version: "0.1.0".into(), permissions: consumer.grants() });
        assert!(!core.needs_approval(&consumer));
        assert!(core.permission_ok(&consumer, "uses:contacts/people"));
        assert!(!core.permission_ok(&consumer, "uses:contacts/other"), "approval is for exactly that share");
        let _ = std::fs::remove_dir_all(&root);
    }
}
