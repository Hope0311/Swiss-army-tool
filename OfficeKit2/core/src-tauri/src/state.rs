//! Shared core state: settings, the module registry and the permission rules.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::Instant,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    hotkeys::HotkeyState,
    host::Host,
    manifest::{self, Manifest, ManifestCache, ModuleRec},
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
            autotest: std::env::var("OK_AUTOTEST").is_ok(),
            cache: Mutex::new(ManifestCache::default()),
            mods: Mutex::new(Vec::new()),
            settings: Mutex::new(settings),
            stores: Mutex::new(HashMap::new()),
            search: Mutex::new(SearchIndex::default()),
            host: Mutex::new(Host::default()),
            hk: Mutex::new(HotkeyState::default()),
            picks: Mutex::new(HashMap::new()),
        }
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
            Some(a) => m.permissions.iter().any(|p| !a.permissions.contains(p)),
        }
    }

    /// The permission rule: it must be declared in the manifest AND approved by the user.
    pub fn permission_ok(&self, m: &Manifest, perm: &str) -> bool {
        if !m.permissions.iter().any(|p| p == perm) {
            return false;
        }
        lock(&self.settings).approvals.get(&m.id).is_some_and(|a| a.permissions.iter().any(|p| p == perm))
    }

    pub fn setting_value(&self, m: &Manifest, key: &str) -> Option<Value> {
        let def = m.contributes.settings.iter().find(|s| s.key == key)?;
        let s = lock(&self.settings);
        Some(s.module_settings.get(&m.id).and_then(|v| v.get(key)).cloned().unwrap_or_else(|| manifest::setting_default(def)))
    }

    pub fn module_infos(&self) -> Vec<ModuleInfo> {
        let mods = lock(&self.mods).clone();
        mods.iter().map(|r| self.info_for(r)).collect()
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
                    status: if on { "on" } else { "off" }.into(),
                    reason: None,
                    needs_approval: m.permissions.iter().any(|p| !appr.is_some_and(|a| a.permissions.contains(p))) || appr.is_none(),
                    permissions: m
                        .permissions
                        .iter()
                        .map(|p| PermInfo { id: p.clone(), text: manifest::permission_text(p).to_string(), granted: appr.is_some_and(|a| a.permissions.contains(p)) })
                        .collect(),
                    manifest: Some(m.clone()),
                    settings_values: values,
                }
            }
        }
    }
}
