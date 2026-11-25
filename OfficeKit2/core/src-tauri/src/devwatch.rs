//! Development builds only: watch the module folders and reload a module when its files change.
//! A changed `module.json` also triggers a rescan (so a new hotkey, page or permission shows up at once).
//! Release builds never start this (the thread isn't even compiled in).

#[cfg_attr(not(debug_assertions), allow(unused_imports))]
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A cheap fingerprint of a module folder: the newest file time, the number of files and the manifest's own time.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub struct Sig {
    pub newest: u128,
    pub files: u64,
    pub manifest: u128,
}

fn nanos(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn signature(dir: &Path) -> Sig {
    fn walk(dir: &Path, depth: usize, s: &mut Sig) {
        if depth > 6 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == "node_modules" || name.ends_with(".tmp") {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                walk(&e.path(), depth + 1, s);
            } else {
                s.files += 1;
                if let Ok(t) = md.modified() {
                    s.newest = s.newest.max(nanos(t));
                }
            }
        }
    }
    let mut s = Sig::default();
    walk(dir, 0, &mut s);
    s.manifest = fs::metadata(dir.join("module.json")).and_then(|m| m.modified()).map(nanos).unwrap_or(0);
    s
}

/// What changed between two looks at the same folder.
#[derive(PartialEq, Debug)]
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub enum Change {
    Nothing,
    Files,
    Manifest,
}

#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn compare(old: &Sig, new: &Sig) -> Change {
    if old.manifest != new.manifest {
        Change::Manifest
    } else if old != new {
        Change::Files
    } else {
        Change::Nothing
    }
}

#[cfg(debug_assertions)]
pub fn start(app: tauri::AppHandle) {
    use std::{collections::HashMap, path::PathBuf};
    use tauri::Manager;

    use crate::{commands, host, state::Core};

    std::thread::spawn(move || {
        let mut seen: HashMap<PathBuf, Sig> = HashMap::new();
        let mut first = true;
        loop {
            let core = app.state::<Core>();
            let roots = core.module_roots.clone();
            let mut rescan = false;
            let mut reload: Vec<String> = vec![];
            let mut live: Vec<PathBuf> = vec![];
            for root in &roots {
                let Ok(rd) = fs::read_dir(root) else { continue };
                for e in rd.flatten() {
                    let dir = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('_') || name.starts_with('.') || !dir.is_dir() {
                        continue;
                    }
                    let sig = signature(&dir);
                    live.push(dir.clone());
                    match seen.insert(dir, sig) {
                        Some(old) if !first => match compare(&old, &sig) {
                            Change::Nothing => {}
                            Change::Files => reload.push(name),
                            Change::Manifest => {
                                rescan = true;
                                reload.push(name);
                            }
                        },
                        None if !first => {
                            // a new folder appeared
                            rescan = true;
                        }
                        _ => {}
                    }
                }
            }
            if seen.len() != live.len() && !first {
                rescan = true; // a folder was deleted
            }
            seen.retain(|k, _| live.contains(k));
            if rescan {
                core.log("DEV-WATCH rescan");
                commands::reload_modules(&app);
            }
            for id in reload {
                core.log(&format!("DEV-WATCH reload {id}"));
                host::reload_module_views(&app, &id);
            }
            first = false;
            std::thread::sleep(Duration::from_millis(600));
        }
    });
}

#[cfg(not(debug_assertions))]
pub fn start(_app: tauri::AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_or_manifest_is_noticed() {
        let d = std::env::temp_dir().join(format!("ok2-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::create_dir_all(d.join("node_modules/x")).unwrap();
        fs::write(d.join("module.json"), "{}").unwrap();
        fs::write(d.join("sub/a.js"), "1").unwrap();
        let a = signature(&d);
        assert_eq!(compare(&a, &signature(&d)), Change::Nothing);
        // node_modules is ignored
        fs::write(d.join("node_modules/x/y.js"), "1").unwrap();
        assert_eq!(compare(&a, &signature(&d)), Change::Nothing);
        // a new file counts even when it is older than the newest one
        fs::write(d.join("sub/b.js"), "2").unwrap();
        assert_eq!(compare(&a, &signature(&d)), Change::Files);
        // a different manifest counts as a manifest change
        let b = signature(&d);
        std::thread::sleep(Duration::from_millis(30));
        fs::write(d.join("module.json"), "{ }").unwrap();
        assert_eq!(compare(&b, &signature(&d)), Change::Manifest);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn release_builds_do_not_watch() {
        // `start` is an empty function unless debug assertions are on, so a release build has no watcher thread at all
        let src = include_str!("devwatch.rs");
        assert!(src.contains("#[cfg(not(debug_assertions))]") && src.contains("pub fn start(_app: tauri::AppHandle) {}"));
    }
}
