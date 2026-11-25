//! Data folder, atomic saving, daily backups, per-module storage and the own-folder file service.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{Map, Value};

use crate::manifest::safe_rel;

pub type Res<T> = Result<T, String>;

/// A plain-English error that travels to the module as `{code, message}`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CallError {
    pub code: &'static str,
    pub message: String,
}
pub type CallRes<T> = Result<T, CallError>;

pub fn cerr(code: &'static str, message: impl Into<String>) -> CallError {
    CallError { code, message: message.into() }
}

/// Write to a temp file, flush, then rename over the target so a crash never leaves a half-written file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Res<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Read a text file, ignoring a UTF-8 byte-order mark (Notepad adds one).
pub fn read_text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

/// Portable mode: a folder named OfficeKit2-data next to the exe becomes the data root.
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("OfficeKit2-data");
    p.is_dir().then_some(p)
}

pub fn documents_dir() -> PathBuf {
    if let Ok(up) = std::env::var("USERPROFILE") {
        let docs = PathBuf::from(&up).join("Documents");
        if docs.is_dir() {
            return docs;
        }
        return PathBuf::from(up);
    }
    PathBuf::from(".")
}

pub fn resolve_root() -> (PathBuf, bool) {
    if let Some(p) = portable_dir() {
        return (p, true);
    }
    (documents_dir().join("OfficeKit2"), false)
}

// ---------------------------------------------------------------- daily backups

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn today_string() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else if e.file_name().to_string_lossy().ends_with(".tmp") {
            continue;
        } else {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Copy core.json and every module's data into Backups/<date>, once per day; keep the newest 7.
pub fn daily_backup(root: &Path) {
    let dest = root.join("Backups").join(today_string());
    if dest.exists() || !root.join("core.json").exists() && !root.join("data").exists() {
        return;
    }
    let _ = fs::create_dir_all(&dest);
    let _ = fs::copy(root.join("core.json"), dest.join("core.json"));
    if root.join("data").is_dir() {
        let _ = copy_dir(&root.join("data"), &dest.join("data"));
    }
    if let Ok(rd) = fs::read_dir(root.join("Backups")) {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        while names.len() > 7 {
            let old = names.remove(0);
            let _ = fs::remove_dir_all(root.join("Backups").join(old));
        }
    }
}

// ---------------------------------------------------------------- per-module key/value storage

pub struct StoreState {
    pub map: Map<String, Value>,
    pub dirty: bool,
    pub last_change: Instant,
}

pub fn store_file(root: &Path, id: &str) -> PathBuf {
    root.join("data").join(id).join("store.json")
}

pub fn load_store(root: &Path, id: &str) -> StoreState {
    let map = fs::read_to_string(store_file(root, id))
        .ok()
        .and_then(|s| serde_json::from_str::<Map<String, Value>>(s.strip_prefix('\u{feff}').unwrap_or(&s)).ok())
        .unwrap_or_default();
    StoreState { map, dirty: false, last_change: Instant::now() }
}

pub fn flush_store(root: &Path, id: &str, st: &mut StoreState) {
    if !st.dirty {
        return;
    }
    if let Ok(s) = serde_json::to_vec(&st.map) {
        if atomic_write(&store_file(root, id), &s).is_ok() {
            st.dirty = false;
        }
    }
}

pub const MAX_STORE_BYTES: usize = 20 * 1024 * 1024;

// ---------------------------------------------------------------- the module's own file folder

const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6",
    "lpt7", "lpt8", "lpt9",
];

pub fn files_dir(root: &Path, id: &str) -> PathBuf {
    root.join("data").join(id).join("files")
}

/// Resolve a module-supplied relative path inside its own `files` folder.
/// Rejects `..`, backslashes, drive letters / streams (`:`), absolute paths, Windows device names and symlink escapes.
pub fn resolve_in_files(base: &Path, rel: &str) -> CallRes<PathBuf> {
    let bad = || cerr("bad-path", "That file path isn't allowed. Use a simple name like “notes/today.txt”.");
    if !safe_rel(rel) {
        return Err(bad());
    }
    for seg in rel.split('/') {
        let stem = seg.split('.').next().unwrap_or("").to_ascii_lowercase();
        if RESERVED.contains(&stem.as_str()) || seg.ends_with('.') || seg.ends_with(' ') {
            return Err(bad());
        }
    }
    fs::create_dir_all(base).map_err(|e| cerr("io", format!("Couldn't prepare the module's folder: {e}")))?;
    let canon_base = fs::canonicalize(base).map_err(|e| cerr("io", e.to_string()))?;
    let mut full = canon_base.clone();
    for seg in rel.split('/') {
        full.push(seg);
    }
    // The deepest part that already exists must really live inside the folder (this catches symlinks and junctions).
    let mut probe = full.clone();
    loop {
        if probe.exists() || fs::symlink_metadata(&probe).is_ok() {
            let canon = fs::canonicalize(&probe).map_err(|_| bad())?;
            if !canon.starts_with(&canon_base) {
                return Err(bad());
            }
            break;
        }
        if !probe.pop() || !probe.starts_with(&canon_base) {
            break;
        }
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ok2-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp() {
        let d = tmp("atomic");
        let f = d.join("sub/a.json");
        atomic_write(&f, b"one").unwrap();
        atomic_write(&f, b"two").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "two");
        assert!(!d.join("sub/a.json.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn path_escapes_are_rejected() {
        let d = tmp("paths");
        let base = d.join("files");
        for bad in ["../x", "a/../../x", "..\\x", "a\\b", "C:/x", "C:x", "/etc/x", "a:stream", "", "a//b", "con", "nul.txt", "COM1", "x.", "x "] {
            assert!(resolve_in_files(&base, bad).is_err(), "should reject {bad:?}");
        }
        for ok in ["a.txt", "dir/a.txt", "dir/sub/b.json", "my file.txt"] {
            assert!(resolve_in_files(&base, ok).is_ok(), "should accept {ok:?}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn symlinks_and_junctions_cannot_escape() {
        let d = tmp("links");
        let base = d.join("files");
        let outside = d.join("outside");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "secret").unwrap();
        let link = base.join("evil");
        // A real symlink needs a privilege on Windows; fall back to a junction, which needs none.
        let made = std::os::windows::fs::symlink_dir(&outside, &link).is_ok()
            || std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J", &link.to_string_lossy(), &outside.to_string_lossy()])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
        assert!(made, "couldn't create a symlink or junction for the test");
        assert!(resolve_in_files(&base, "evil/secret.txt").is_err());
        assert!(resolve_in_files(&base, "evil/new.txt").is_err());
        assert!(resolve_in_files(&base, "evil").is_err());
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn store_roundtrip_and_debounce_flag() {
        let d = tmp("store");
        let mut s = load_store(&d, "demo");
        s.map.insert("k".into(), serde_json::json!({"a": 1}));
        s.dirty = true;
        flush_store(&d, "demo", &mut s);
        assert!(!s.dirty);
        let s2 = load_store(&d, "demo");
        assert_eq!(s2.map["k"]["a"], 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn dates_are_formatted() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(today_string().len(), 10);
    }

    #[test]
    fn daily_backup_copies_once_and_prunes() {
        let d = tmp("backup");
        fs::write(d.join("core.json"), "{}").unwrap();
        fs::create_dir_all(d.join("data/a")).unwrap();
        fs::write(d.join("data/a/store.json"), "{}").unwrap();
        for i in 0..9 {
            fs::create_dir_all(d.join(format!("Backups/2000-01-0{}", i + 1))).unwrap();
        }
        daily_backup(&d);
        assert!(d.join("Backups").join(today_string()).join("data/a/store.json").exists());
        assert!(fs::read_dir(d.join("Backups")).unwrap().count() <= 7);
        let _ = fs::remove_dir_all(&d);
    }
}
