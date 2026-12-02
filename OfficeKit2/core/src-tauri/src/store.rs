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

/// Where the "I moved my data folder" choice is remembered. It lives OUTSIDE the data folder (a pointer to it).
pub fn location_file() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("OfficeKit2").join("location.json"))
}

pub fn read_location(file: &Path) -> Option<PathBuf> {
    let v: Value = serde_json::from_str(&read_text(file)?).ok()?;
    let p = PathBuf::from(v.get("dataDir")?.as_str()?);
    (p.is_absolute() && p.is_dir()).then_some(p)
}

pub fn write_location(file: &Path, dir: &Path) -> Res<()> {
    let body = serde_json::to_vec_pretty(&serde_json::json!({ "dataDir": dir.to_string_lossy() })).map_err(|e| e.to_string())?;
    atomic_write(file, &body)
}

/// Portable mode wins; then a folder the user chose in Settings; then Documents\OfficeKit2.
pub fn resolve_root() -> (PathBuf, bool) {
    if let Some(p) = portable_dir() {
        return (p, true);
    }
    if let Some(p) = location_file().and_then(|f| read_location(&f)) {
        return (p, false);
    }
    (documents_dir().join("OfficeKit2"), false)
}

/// Copy settings, tool data and installed modules to a new data folder. Never overwrites a file that is already
/// there and leaves the backups behind. Returns how many files were copied.
pub fn copy_data(from: &Path, to: &Path) -> std::io::Result<usize> {
    fn walk(from: &Path, to: &Path, n: &mut usize) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            let ft = e.file_type()?;
            let dest = to.join(e.file_name());
            if ft.is_symlink() || e.file_name().to_string_lossy().ends_with(".tmp") {
                continue;
            }
            if ft.is_dir() {
                walk(&e.path(), &dest, n)?;
            } else if !dest.exists() {
                fs::copy(e.path(), &dest)?;
                *n += 1;
            }
        }
        Ok(())
    }
    let mut n = 0;
    fs::create_dir_all(to)?;
    if from.join("core.json").is_file() && !to.join("core.json").exists() {
        fs::copy(from.join("core.json"), to.join("core.json"))?;
        n += 1;
    }
    for sub in ["data", "modules"] {
        if from.join(sub).is_dir() {
            walk(&from.join(sub), &to.join(sub), &mut n)?;
        }
    }
    Ok(n)
}

/// True when one folder is the other or sits inside it (moving the data there would loop).
pub fn nested(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    let (x, y) = (norm(a), norm(b));
    x == y || x.starts_with(&format!("{y}\\")) || y.starts_with(&format!("{x}\\"))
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
/// A folder name OfficeKit gives its own backups: `YYYY-MM-DD`.
fn is_backup_name(n: &str) -> bool {
    n.len() == 10 && n.char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}

pub fn daily_backup(root: &Path) {
    let dest = root.join("Backups").join(today_string());
    if dest.exists() || !root.join("core.json").exists() && !root.join("data").exists() {
        return;
    }
    // copy into a work folder and rename it only when everything copied, so a failed copy is never mistaken for the day's backup
    let partial = root.join("Backups").join(format!("{}.partial", today_string()));
    let _ = fs::remove_dir_all(&partial);
    if fs::create_dir_all(&partial).is_err() {
        return;
    }
    let mut complete = true;
    if root.join("core.json").exists() && fs::copy(root.join("core.json"), partial.join("core.json")).is_err() {
        complete = false;
    }
    if root.join("data").is_dir() && copy_dir(&root.join("data"), &partial.join("data")).is_err() {
        complete = false;
    }
    if !complete || fs::rename(&partial, &dest).is_err() {
        let _ = fs::remove_dir_all(&partial);
        return;
    }
    if let Ok(rd) = fs::read_dir(root.join("Backups")) {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| is_backup_name(n)).collect();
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

/// Move or rename inside the module's own folder only. Both ends go through the same path checks as every other file call.
/// It never replaces something that is already there, and the rename is atomic (same folder tree, same disk).
pub fn move_in_files(base: &Path, from: &str, to: &str) -> CallRes<()> {
    let src = resolve_in_files(base, from)?;
    let dst = resolve_in_files(base, to)?;
    if fs::symlink_metadata(&src).is_err() {
        return Err(cerr("not-found", "There is nothing at the place you are moving from."));
    }
    if fs::symlink_metadata(&dst).is_ok() {
        return Err(cerr("exists", "There is already a file at the place you are moving to."));
    }
    if dst.starts_with(&src) {
        return Err(cerr("bad-path", "A folder can't be moved into itself."));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| cerr("io", format!("Couldn't prepare the folder: {e}")))?;
    }
    fs::rename(&src, &dst).map_err(|e| cerr("io", format!("Couldn't move the file: {e}")))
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
    fn move_works_inside_the_folder_and_refuses_escapes() {
        let d = tmp("move");
        let base = d.join("a").join("files");
        let other = d.join("b").join("files");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&other).unwrap();
        fs::write(base.join("one.md"), "1").unwrap();
        fs::write(other.join("secret.md"), "s").unwrap();
        // a normal move, into a new sub folder and back
        move_in_files(&base, "one.md", ".trash/one.md").unwrap();
        assert!(!base.join("one.md").exists() && base.join(".trash/one.md").is_file());
        move_in_files(&base, ".trash/one.md", "one.md").unwrap();
        assert!(base.join("one.md").is_file());
        // never replaces
        fs::write(base.join("two.md"), "2").unwrap();
        assert_eq!(move_in_files(&base, "one.md", "two.md").unwrap_err().code, "exists");
        assert_eq!(fs::read_to_string(base.join("two.md")).unwrap(), "2");
        assert_eq!(move_in_files(&base, "nope.md", "x.md").unwrap_err().code, "not-found");
        // escapes at either end: parent folders, another module's folder, drive letters, absolute paths, backslashes, devices
        let sneaky = ["../../b/files/stolen.md", "../x.md", "..\\x.md", "C:/x.md", "C:x.md", "/x.md", "a\\b.md", "nul", "con.md", "x.", "a:b.md", ""];
        for bad in sneaky {
            assert!(move_in_files(&base, "one.md", bad).is_err(), "moving to {bad:?} should be refused");
            assert!(base.join("one.md").is_file(), "the file must stay put after refusing {bad:?}");
            assert!(move_in_files(&base, bad, "y.md").is_err(), "moving from {bad:?} should be refused");
        }
        assert!(move_in_files(&base, "../../b/files/secret.md", "got.md").is_err());
        assert!(other.join("secret.md").is_file() && !base.join("got.md").exists());
        // a folder can't go inside itself
        fs::create_dir_all(base.join("dir")).unwrap();
        assert!(move_in_files(&base, "dir", "dir/inner").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_cannot_follow_a_junction_out() {
        let d = tmp("movelink");
        let base = d.join("files");
        let outside = d.join("outside");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "s").unwrap();
        fs::write(base.join("mine.txt"), "m").unwrap();
        let link = base.join("evil");
        let made = std::os::windows::fs::symlink_dir(&outside, &link).is_ok()
            || std::process::Command::new("cmd").args(["/C", "mklink", "/J", &link.to_string_lossy(), &outside.to_string_lossy()]).output().map(|o| o.status.success()).unwrap_or(false);
        assert!(made);
        assert!(move_in_files(&base, "mine.txt", "evil/mine.txt").is_err());
        assert!(move_in_files(&base, "evil/secret.txt", "got.txt").is_err());
        assert!(outside.join("secret.txt").is_file() && !outside.join("mine.txt").exists());
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn data_folder_can_move_without_overwriting() {
        let d = tmp("datamove");
        let (a, b) = (d.join("old"), d.join("new"));
        fs::create_dir_all(a.join("data/notes/files")).unwrap();
        fs::create_dir_all(a.join("modules/x")).unwrap();
        fs::create_dir_all(a.join("Backups/2000-01-01")).unwrap();
        fs::write(a.join("core.json"), "{}").unwrap();
        fs::write(a.join("data/notes/files/n.md"), "note").unwrap();
        fs::write(a.join("modules/x/module.json"), "{}").unwrap();
        fs::write(a.join("Backups/2000-01-01/core.json"), "{}").unwrap();
        fs::create_dir_all(b.join("data/notes/files")).unwrap();
        fs::write(b.join("data/notes/files/n.md"), "NEWER").unwrap();
        let n = copy_data(&a, &b).unwrap();
        assert_eq!(n, 2, "core.json and the module file are new; the clashing note is left alone");
        assert_eq!(fs::read_to_string(b.join("data/notes/files/n.md")).unwrap(), "NEWER");
        assert!(b.join("modules/x/module.json").is_file() && b.join("core.json").is_file());
        assert!(!b.join("Backups").exists(), "backups stay behind");
        assert!(a.join("data/notes/files/n.md").is_file(), "the old copy is kept");
        // pointer file round trip
        let loc = d.join("loc/location.json");
        write_location(&loc, &b).unwrap();
        assert_eq!(read_location(&loc), Some(b.clone()));
        fs::write(&loc, "{oops").unwrap();
        assert_eq!(read_location(&loc), None);
        write_location(&loc, &d.join("gone")).unwrap();
        assert_eq!(read_location(&loc), None, "a folder that no longer exists is ignored");
        // nesting
        assert!(nested(&a, &a) && nested(&a, &a.join("sub")) && nested(&a.join("sub"), &a));
        assert!(!nested(&a, &b));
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

    // quality/ regression tests (Quality Playbook): BUG-001 and BUG-002

    #[test]
    fn backup_pruning_keeps_folders_that_are_not_dated_backups() {
        let d = tmp("backup-keep");
        fs::write(d.join("core.json"), "{}").unwrap();
        fs::create_dir_all(d.join("Backups/0-before-upgrade")).unwrap();
        fs::write(d.join("Backups/0-before-upgrade/notes.txt"), "mine").unwrap();
        for i in 0..8 {
            fs::create_dir_all(d.join(format!("Backups/2000-01-0{}", i + 1))).unwrap();
        }
        daily_backup(&d);
        assert!(d.join("Backups/0-before-upgrade/notes.txt").exists(), "rotation deleted a folder OfficeKit did not create");
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_backup_is_retried_and_not_left_looking_complete() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tmp("backup-partial");
        fs::write(d.join("core.json"), "{}").unwrap();
        fs::create_dir_all(d.join("data/a")).unwrap();
        fs::write(d.join("data/a/store.json"), "{}").unwrap();
        fs::create_dir_all(d.join("data/b")).unwrap();
        fs::write(d.join("data/b/locked.json"), "{}").unwrap();
        // another program has the file open exclusively, so copying it fails
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(d.join("data/b/locked.json")).unwrap();
        daily_backup(&d);
        let today = d.join("Backups").join(today_string());
        let looks_done = today.exists();
        drop(lock);
        // the lock is gone: the next call must produce the complete backup
        daily_backup(&d);
        assert!(today.join("data/b/locked.json").exists(), "after a failed copy the day's backup stayed incomplete (folder existed: {looks_done})");
        let _ = fs::remove_dir_all(&d);
    }
}
