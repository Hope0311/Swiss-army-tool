//! Data folder, atomic saving, notes, daily backups and raw file helpers.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, State};

use crate::state::{err, lock, AppState, Res};

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Config {
    data_dir: Option<String>,
    first_run_done: bool,
}

fn config_path() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into()))
        .join("OfficeKit")
        .join("config.json")
}

fn load_config() -> Config {
    read_text(&config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(c: &Config) -> Res<()> {
    let s = serde_json::to_string_pretty(c).map_err(err)?;
    atomic_write(&config_path(), s.as_bytes())
}

pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("OfficeKit-data");
    p.is_dir().then_some(p)
}

pub fn default_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .document_dir()
        .unwrap_or_else(|_| PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into())))
        .join("OfficeKit")
}

pub fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    if let Some(p) = portable_dir() {
        return p;
    }
    if let Some(d) = load_config().data_dir.filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    default_dir(app)
}

/// Read a text file, ignoring a UTF-8 byte-order mark (Notepad and Excel add one).
pub fn read_text(path: &Path) -> std::io::Result<String> {
    fs::read_to_string(path).map(|s| s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

/// Write to a temp file, flush, then rename over the target so a crash never leaves a half-written file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Res<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(err)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp).map_err(err)?;
        f.write_all(bytes).map_err(err)?;
        f.sync_all().map_err(err)?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        err(e)
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    data_dir: String,
    default_dir: String,
    first_run: bool,
    portable: bool,
}

#[tauri::command]
pub fn get_bootstrap(app: AppHandle, state: State<AppState>) -> Bootstrap {
    Bootstrap {
        data_dir: state.dir().to_string_lossy().into_owned(),
        default_dir: default_dir(&app).to_string_lossy().into_owned(),
        first_run: !load_config().first_run_done,
        portable: portable_dir().is_some(),
    }
}

#[tauri::command]
pub fn complete_first_run() -> Res<()> {
    let mut c = load_config();
    c.first_run_done = true;
    save_config(&c)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            if e.file_name() != "Backups" {
                copy_dir(&e.path(), &dest)?;
            }
        } else if !dest.exists() {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Switch the data folder. Existing data is copied across (never overwriting files already there).
#[tauri::command]
pub fn set_data_dir(app: AppHandle, state: State<AppState>, path: String) -> Res<String> {
    if portable_dir().is_some() {
        return Err("Portable mode is on (an 'OfficeKit-data' folder sits next to the program), so the data folder can't be changed.".into());
    }
    let new = PathBuf::from(&path);
    fs::create_dir_all(&new).map_err(|e| format!("Can't use that folder: {e}"))?;
    let old = state.dir();
    if old != new && old.is_dir() {
        copy_dir(&old, &new).map_err(|e| format!("Couldn't copy your data: {e}"))?;
    }
    let mut c = load_config();
    c.data_dir = Some(path.clone());
    save_config(&c)?;
    *lock(&state.data_dir) = new;
    crate::sched::load(&app);
    let _ = app.emit("data-changed", "all");
    Ok(path)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() < 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[tauri::command]
pub fn data_read(state: State<AppState>, name: String) -> Res<Option<String>> {
    if !valid_name(&name) {
        return Err("Invalid data name".into());
    }
    let p = state.dir().join(format!("{name}.json"));
    match read_text(&p) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Couldn't read {name}: {e}")),
    }
}

#[tauri::command]
pub fn data_write(app: AppHandle, state: State<AppState>, name: String, content: String) -> Res<()> {
    if !valid_name(&name) {
        return Err("Invalid data name".into());
    }
    if serde_json::from_str::<serde_json::Value>(&content).is_err() {
        return Err("Refusing to save invalid data".into());
    }
    if name == "settings" {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&content) {
            let ct = v.get("closeToTray").and_then(|b| b.as_bool()).unwrap_or(true);
            state.close_to_tray.store(ct, Ordering::Relaxed);
        }
    }
    atomic_write(&state.dir().join(format!("{name}.json")), content.as_bytes())?;
    let _ = app.emit("data-changed", name);
    Ok(())
}

pub fn load_close_to_tray(state: &AppState) {
    if let Ok(s) = read_text(&state.dir().join("settings.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
            let ct = v.get("closeToTray").and_then(|b| b.as_bool()).unwrap_or(true);
            state.close_to_tray.store(ct, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------- notes

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteFile {
    file: String,
    mtime: i64,
    content: String,
    trashed: bool,
}

fn mtime_ms(p: &Path) -> i64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn read_notes(dir: &Path, trashed: bool, out: &mut Vec<NoteFile>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("md") {
            continue;
        }
        if let (Some(name), Ok(content)) = (p.file_name().and_then(|n| n.to_str()), fs::read_to_string(&p)) {
            out.push(NoteFile { file: name.to_string(), mtime: mtime_ms(&p), content, trashed });
        }
    }
}

#[tauri::command]
pub fn notes_list(state: State<AppState>) -> Vec<NoteFile> {
    let base = state.dir().join("Notes");
    let mut out = Vec::new();
    read_notes(&base, false, &mut out);
    read_notes(&base.join(".trash"), true, &mut out);
    out.sort_by_key(|n| std::cmp::Reverse(n.mtime));
    out
}

fn slug(content: &str) -> String {
    let first = content.lines().find(|l| !l.trim().is_empty()).unwrap_or("note");
    let cleaned: String = first
        .trim_start_matches('#')
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().take(6).collect();
    let mut s = words.join(" ");
    s.truncate(s.char_indices().nth(40).map(|(i, _)| i).unwrap_or(s.len()));
    if s.is_empty() { "note".into() } else { s }
}

fn safe_note_name(file: &str) -> Res<&str> {
    if file.is_empty() || file.contains(['/', '\\']) || file.contains("..") || !file.ends_with(".md") {
        return Err("Invalid note name".into());
    }
    Ok(file)
}

/// Create (file = None) or update a note. Returns the file name, or "" if nothing was created.
#[tauri::command]
pub fn note_write(app: AppHandle, state: State<AppState>, file: Option<String>, content: String) -> Res<String> {
    let dir = state.dir().join("Notes");
    let name = match file {
        Some(f) => safe_note_name(&f)?.to_string(),
        None => {
            if content.trim().is_empty() {
                return Ok(String::new());
            }
            let ts = Local::now().format("%Y-%m-%d_%H%M%S");
            let mut n = format!("{ts} {}.md", slug(&content));
            let mut i = 2;
            while dir.join(&n).exists() {
                n = format!("{ts} {} ({i}).md", slug(&content));
                i += 1;
            }
            n
        }
    };
    atomic_write(&dir.join(&name), content.as_bytes())?;
    let _ = app.emit("data-changed", "notes");
    Ok(name)
}

#[tauri::command]
pub fn note_set_trashed(app: AppHandle, state: State<AppState>, file: String, trashed: bool) -> Res<()> {
    safe_note_name(&file)?;
    let base = state.dir().join("Notes");
    let trash = base.join(".trash");
    let (from, to_dir) = if trashed { (base.join(&file), trash) } else { (trash.join(&file), base) };
    fs::create_dir_all(&to_dir).map_err(err)?;
    fs::rename(from, to_dir.join(&file)).map_err(err)?;
    let _ = app.emit("data-changed", "notes");
    Ok(())
}

/// Append a timestamped line to today's running-log note.
#[tauri::command]
pub fn note_append_today(app: AppHandle, state: State<AppState>, text: String) -> Res<String> {
    let now = Local::now();
    let name = format!("{} daily log.md", now.format("%Y-%m-%d"));
    let path = state.dir().join("Notes").join(&name);
    let mut cur = fs::read_to_string(&path).unwrap_or_else(|_| format!("# Daily log {}\n\n", now.format("%Y-%m-%d")));
    if !cur.ends_with('\n') {
        cur.push('\n');
    }
    cur.push_str(&format!("- {} {}\n", now.format("%H:%M"), text.trim().replace('\n', "\n  ")));
    atomic_write(&path, cur.as_bytes())?;
    let _ = app.emit("data-changed", "notes");
    Ok(name)
}

// ---------------------------------------------------------------- backups

fn is_date_dir(n: &str) -> bool {
    n.len() == 10 && n.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}

fn copy_jsons(from: &Path, to: &Path) -> Res<usize> {
    fs::create_dir_all(to).map_err(err)?;
    let mut n = 0;
    for e in fs::read_dir(from).map_err(err)?.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) == Some("json") {
            if let Some(name) = p.file_name() {
                let bytes = fs::read(&p).map_err(err)?;
                atomic_write(&to.join(name), &bytes)?;
                n += 1;
            }
        }
    }
    Ok(n)
}

fn prune(backups: &Path) {
    let mut dirs: Vec<String> = fs::read_dir(backups)
        .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| is_date_dir(n)).collect())
        .unwrap_or_default();
    dirs.sort();
    while dirs.len() > 7 {
        let old = dirs.remove(0);
        let _ = fs::remove_dir_all(backups.join(old));
    }
}

pub fn backup(data_dir: &Path, name: &str) -> Res<String> {
    let dest = data_dir.join("Backups").join(name);
    copy_jsons(data_dir, &dest)?;
    prune(&data_dir.join("Backups"));
    Ok(name.to_string())
}

fn has_json(dir: &Path) -> bool {
    fs::read_dir(dir).map(|rd| rd.flatten().any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("json"))).unwrap_or(false)
}

/// Called at start-up and hourly: makes today's backup once there is something to back up and it isn't there yet.
pub fn daily_backup(data_dir: &Path) {
    let today = format!("{:04}-{:02}-{:02}", Local::now().year(), Local::now().month(), Local::now().day());
    let target = data_dir.join("Backups").join(&today);
    let done = has_json(&target);
    if !done && has_json(data_dir) {
        let _ = backup(data_dir, &today);
    }
}

#[tauri::command]
pub fn backup_now(state: State<AppState>) -> Res<String> {
    let name = Local::now().format("%Y-%m-%d").to_string();
    backup(&state.dir(), &name)
}

#[tauri::command]
pub fn backups_list(state: State<AppState>) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(state.dir().join("Backups"))
        .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

#[tauri::command]
pub fn backup_restore(app: AppHandle, state: State<AppState>, name: String) -> Res<usize> {
    if name.contains(['/', '\\']) || name.contains("..") {
        return Err("Invalid backup name".into());
    }
    let dir = state.dir();
    let from = dir.join("Backups").join(&name);
    if !from.is_dir() {
        return Err("That backup no longer exists.".into());
    }
    // Keep what's there now, just in case.
    let stamp = Local::now().format("before-restore-%Y%m%d-%H%M%S").to_string();
    backup(&dir, &stamp)?;
    let n = copy_jsons(&from, &dir)?;
    crate::sched::load(&app);
    load_close_to_tray(&state);
    let _ = app.emit("data-changed", "all");
    Ok(n)
}

// ---------------------------------------------------------------- raw files

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tauri::command]
pub async fn read_file(path: String) -> Res<Response> {
    let bytes = fs::read(&path).map_err(|e| format!("Couldn't open '{path}': {e}"))?;
    Ok(Response::new(bytes))
}

/// Raw-body command: the target path travels (percent-encoded) in the `x-path` header.
#[tauri::command]
pub async fn write_file(request: tauri::ipc::Request<'_>) -> Res<String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("No data received".into());
    };
    let raw = request
        .headers()
        .get("x-path")
        .and_then(|h| h.to_str().ok())
        .ok_or("Missing output path")?;
    let path = PathBuf::from(percent_decode(raw));
    atomic_write(&path, bytes)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Returns `path` if free, otherwise "name (2).ext" etc. so nothing is ever overwritten.
#[tauri::command]
pub fn unique_path(path: String) -> String {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return path;
    }
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut i = 2;
    loop {
        let c = dir.join(format!("{stem} ({i}){ext}"));
        if !c.exists() {
            return c.to_string_lossy().into_owned();
        }
        i += 1;
    }
}

#[tauri::command]
pub fn path_exists(path: String) -> bool {
    Path::new(&path).exists()
}

#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(path, None::<&str>).map_err(err)
}

#[tauri::command]
pub fn reveal_path(app: AppHandle, path: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().reveal_item_in_dir(path).map_err(err)
}

#[tauri::command]
pub fn open_mailto(app: AppHandle, email: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    if email.contains(['\r', '\n', ' ']) {
        return Err("That email address looks wrong.".into());
    }
    app.opener().open_url(format!("mailto:{email}"), None::<&str>).map_err(err)
}

#[tauri::command]
pub fn clipboard_text(app: AppHandle, text: String) -> Res<()> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(err)
}

#[tauri::command]
pub fn clipboard_html(app: AppHandle, html: String, text: String) -> Res<()> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_html(html, Some(text)).map_err(err)
}

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, on: bool) -> Res<()> {
    use tauri_plugin_autostart::ManagerExt;
    let m = app.autolaunch();
    if on { m.enable() } else { m.disable() }.map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("C%3A%5CUsers%5Ca%20b%C3%A9.pdf"), "C:\\Users\\a bé.pdf");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn bom_is_ignored() {
        let d = std::env::temp_dir().join("officekit-test-bom");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let f = d.join("c.json");
        fs::write(&f, [0xEF, 0xBB, 0xBF, b'[', b'1', b']']).unwrap();
        assert_eq!(read_text(&f).unwrap(), "[1]");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn daily_backup_waits_for_data_then_runs_once() {
        let d = std::env::temp_dir().join("officekit-test-daily");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        daily_backup(&d); // nothing to back up yet
        assert!(!d.join("Backups").exists());
        fs::write(d.join("contacts.json"), "[]").unwrap();
        daily_backup(&d);
        let today = Local::now().format("%Y-%m-%d").to_string();
        assert!(d.join("Backups").join(&today).join("contacts.json").exists());
        fs::write(d.join("contacts.json"), "[1]").unwrap();
        daily_backup(&d); // already done today: the morning copy is kept
        assert_eq!(fs::read_to_string(d.join("Backups").join(&today).join("contacts.json")).unwrap(), "[]");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("# Hello, world: this is a long first line of text"), "Hello world this is a long");
        assert_eq!(slug(""), "note");
        assert_eq!(slug("///"), "note");
    }

    #[test]
    fn names() {
        assert!(valid_name("contacts"));
        assert!(!valid_name("../x"));
        assert!(safe_note_name("a.md").is_ok());
        assert!(safe_note_name("../a.md").is_err());
        assert!(is_date_dir("2026-11-16"));
        assert!(!is_date_dir("before-restore-1"));
    }

    #[test]
    fn atomic_write_replaces() {
        let d = std::env::temp_dir().join("officekit-test-atomic");
        let _ = fs::remove_dir_all(&d);
        let f = d.join("a.json");
        atomic_write(&f, b"1").unwrap();
        atomic_write(&f, b"22").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "22");
        assert!(!d.join("a.json.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }
}
