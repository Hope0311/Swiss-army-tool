//! Pinned-folder file index, quick find, directory listing and undoable moves/renames.
//! Nothing here ever deletes a user file.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use walkdir::WalkDir;

use crate::{
    state::{err, lock, AppState, Res},
    storage::atomic_write,
};

const MAX_FILES: usize = 300_000;
const SKIP_DIRS: [&str; 8] = [
    "node_modules", "$RECYCLE.BIN", "System Volume Information", "AppData", "Windows", "Program Files",
    "Program Files (x86)", "target",
];

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedFile {
    pub path: String,
    pub name: String,
    #[serde(skip)]
    pub lower: String,
    pub mtime: i64,
    pub folder: String,
}

fn mtime_of(md: &fs::Metadata) -> i64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

pub fn build_index(folders: &[String]) -> Vec<IndexedFile> {
    let mut out = Vec::new();
    for root in folders {
        let walker = WalkDir::new(root)
            .max_depth(12)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_dir() && skip_dir(&e.file_name().to_string_lossy())));
        for e in walker.flatten() {
            if !e.file_type().is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("~$") || name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
                continue;
            }
            let mtime = e.metadata().map(|m| mtime_of(&m)).unwrap_or(0);
            let folder = e.path().parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(IndexedFile {
                path: e.path().to_string_lossy().into_owned(),
                lower: name.to_lowercase(),
                name,
                mtime,
                folder,
            });
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out
}

fn pinned_folders(state: &AppState) -> Vec<String> {
    crate::storage::read_text(&state.dir().join("pins.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| {
            v.get("folders").and_then(|f| f.as_array()).map(|a| {
                a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()
            })
        })
        .unwrap_or_default()
}

/// Rebuild the index on a background thread (no-op if one is already running).
pub fn reindex(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.indexing.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let folders = pinned_folders(&state);
        let list = build_index(&folders);
        *lock(&state.index) = list;
        state.indexing.store(false, Ordering::SeqCst);
        let _ = app.emit("index-updated", ());
    });
}

pub fn start_indexer(app: AppHandle) {
    std::thread::spawn(move || loop {
        reindex(&app);
        std::thread::sleep(std::time::Duration::from_secs(300));
    });
}

#[tauri::command]
pub fn files_reindex(app: AppHandle) {
    reindex(&app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    count: usize,
    indexing: bool,
}

#[tauri::command]
pub fn files_status(state: State<AppState>) -> IndexStatus {
    IndexStatus { count: lock(&state.index).len(), indexing: state.indexing.load(Ordering::SeqCst) }
}

fn score(f: &IndexedFile, tokens: &[String]) -> Option<(u8, usize, i64)> {
    if !tokens.iter().all(|t| f.lower.contains(t.as_str())) {
        return None;
    }
    let first = &tokens[0];
    let rank = if f.lower.starts_with(first.as_str()) {
        0
    } else if f.lower.contains(&format!(" {first}")) || f.lower.contains(&format!("_{first}")) || f.lower.contains(&format!("-{first}")) {
        1
    } else {
        2
    };
    Some((rank, f.lower.len(), -f.mtime))
}

#[tauri::command]
pub fn files_search(state: State<AppState>, query: String, limit: usize) -> Vec<IndexedFile> {
    let tokens: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    if tokens.is_empty() {
        return vec![];
    }
    let idx = lock(&state.index);
    let mut hits: Vec<_> = idx.iter().filter_map(|f| score(f, &tokens).map(|s| (s, f))).collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().take(limit.min(200)).map(|(_, f)| f.clone()).collect()
}

#[tauri::command]
pub fn files_recent(state: State<AppState>, limit: usize) -> Vec<IndexedFile> {
    let idx = lock(&state.index);
    let mut v: Vec<&IndexedFile> = idx.iter().collect();
    v.sort_by_key(|f| std::cmp::Reverse(f.mtime));
    v.into_iter().take(limit.min(500)).cloned().collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntryInfo {
    name: String,
    is_dir: bool,
    size: u64,
    mtime: i64,
}

#[tauri::command]
pub async fn list_dir(path: String) -> Res<Vec<DirEntryInfo>> {
    let rd = fs::read_dir(&path).map_err(|e| format!("Can't open that folder: {e}"))?;
    let mut out: Vec<DirEntryInfo> = rd
        .flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            Some(DirEntryInfo {
                name: e.file_name().to_string_lossy().into_owned(),
                is_dir: md.is_dir(),
                size: md.len(),
                mtime: mtime_of(&md),
            })
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    Ok(out)
}

/// Expand dropped files/folders into a flat list of files with one of `exts` (lower-case, no dot).
#[tauri::command]
pub async fn expand_paths(paths: Vec<String>, exts: Vec<String>) -> Vec<String> {
    let ok = |p: &Path| {
        exts.is_empty()
            || p.extension()
                .and_then(|e| e.to_str())
                .map(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
                .unwrap_or(false)
    };
    let mut out = Vec::new();
    for p in paths {
        let pb = PathBuf::from(&p);
        if pb.is_dir() {
            let mut found: Vec<String> = WalkDir::new(&pb)
                .max_depth(6)
                .follow_links(false)
                .into_iter()
                .flatten()
                .filter(|e| e.file_type().is_file() && ok(e.path()))
                .map(|e| e.path().to_string_lossy().into_owned())
                .take(5000)
                .collect();
            found.sort();
            out.extend(found);
        } else if pb.is_file() && ok(&pb) {
            out.push(p);
        }
    }
    out
}

#[tauri::command]
pub fn is_dir(path: String) -> bool {
    Path::new(&path).is_dir()
}

// ---------------------------------------------------------------- undoable moves

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Move {
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct UndoBatch {
    label: String,
    moves: Vec<Move>,
}

fn move_one(m: &Move) -> Res<()> {
    let from = PathBuf::from(&m.from);
    let to = PathBuf::from(&m.to);
    if !from.exists() {
        return Err(format!("'{}' no longer exists.", from.file_name().and_then(|n| n.to_str()).unwrap_or("A file")));
    }
    let case_only = m.from.to_lowercase() == m.to.to_lowercase();
    if to.exists() && !case_only {
        return Err(format!("'{}' already exists.", to.file_name().and_then(|n| n.to_str()).unwrap_or("The target")));
    }
    if let Some(p) = to.parent() {
        fs::create_dir_all(p).map_err(err)?;
    }
    if case_only {
        let tmp = PathBuf::from(format!("{}.officekit-tmp", m.from));
        fs::rename(&from, &tmp).map_err(err)?;
        fs::rename(&tmp, &to).map_err(err)
    } else {
        fs::rename(&from, &to).map_err(|e| format!("Couldn't move '{}': {e}", m.from))
    }
}

/// All-or-nothing: if any move fails, the ones already done are reversed.
pub fn apply_moves(moves: &[Move]) -> Res<()> {
    let mut done: Vec<&Move> = Vec::new();
    for m in moves {
        match move_one(m) {
            Ok(()) => done.push(m),
            Err(e) => {
                for d in done.iter().rev() {
                    let _ = move_one(&Move { from: d.to.clone(), to: d.from.clone() });
                }
                return Err(e);
            }
        }
    }
    Ok(())
}

/// Reverse a batch; returns how many could not be put back.
pub fn undo_moves(moves: &[Move]) -> usize {
    let mut skipped = 0;
    for m in moves.iter().rev() {
        let back = Move { from: m.to.clone(), to: m.from.clone() };
        if move_one(&back).is_err() {
            skipped += 1;
        } else if let Some(parent) = Path::new(&m.to).parent() {
            let _ = fs::remove_dir(parent); // only succeeds when empty
        }
    }
    skipped
}

fn load_undo(state: &AppState) -> Vec<UndoBatch> {
    crate::storage::read_text(&state.dir().join("undo.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_undo(state: &AppState, list: &[UndoBatch]) {
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = atomic_write(&state.dir().join("undo.json"), s.as_bytes());
    }
}

#[tauri::command]
pub async fn moves_apply(state: State<'_, AppState>, label: String, moves: Vec<Move>) -> Res<usize> {
    apply_moves(&moves)?;
    let mut list = load_undo(&state);
    list.push(UndoBatch { label, moves: moves.clone() });
    let keep = list.len().saturating_sub(10);
    save_undo(&state, &list[keep..]);
    Ok(moves.len())
}

#[tauri::command]
pub fn undo_peek(state: State<AppState>) -> Option<String> {
    load_undo(&state).last().map(|b| b.label.clone())
}

#[tauri::command]
pub async fn moves_undo(state: State<'_, AppState>) -> Res<String> {
    let mut list = load_undo(&state);
    let Some(batch) = list.pop() else { return Err("Nothing to undo.".into()) };
    let skipped = undo_moves(&batch.moves);
    save_undo(&state, &list);
    if skipped > 0 {
        Ok(format!("Undid “{}”, but {skipped} file(s) had already been moved or renamed and were left alone.", batch.label))
    } else {
        Ok(format!("Undid “{}”.", batch.label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("officekit-files-{name}"));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn move_and_undo_round_trip() {
        let d = tmp("roundtrip");
        fs::write(d.join("a.pdf"), "x").unwrap();
        let m = vec![Move { from: d.join("a.pdf").to_string_lossy().into(), to: d.join("PDFs").join("a.pdf").to_string_lossy().into() }];
        apply_moves(&m).unwrap();
        assert!(d.join("PDFs").join("a.pdf").exists() && !d.join("a.pdf").exists());
        assert_eq!(undo_moves(&m), 0);
        assert!(d.join("a.pdf").exists());
        assert!(!d.join("PDFs").exists(), "empty folder created by tidy is cleaned up");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failure_rolls_back_and_never_overwrites() {
        let d = tmp("rollback");
        fs::write(d.join("a.txt"), "a").unwrap();
        fs::write(d.join("b.txt"), "b").unwrap();
        fs::write(d.join("c.txt"), "c").unwrap();
        let p = |n: &str| d.join(n).to_string_lossy().into_owned();
        let m = vec![
            Move { from: p("a.txt"), to: p("a2.txt") },
            Move { from: p("b.txt"), to: p("c.txt") }, // clashes
        ];
        assert!(apply_moves(&m).is_err());
        assert!(d.join("a.txt").exists() && !d.join("a2.txt").exists());
        assert_eq!(fs::read_to_string(d.join("c.txt")).unwrap(), "c");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn case_only_rename() {
        let d = tmp("case");
        fs::write(d.join("report.txt"), "x").unwrap();
        let p = |n: &str| d.join(n).to_string_lossy().into_owned();
        apply_moves(&[Move { from: p("report.txt"), to: p("Report.txt") }]).unwrap();
        let names: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["Report.txt".to_string()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn index_skips_junk_and_search_ranks() {
        let d = tmp("index");
        fs::create_dir_all(d.join("node_modules")).unwrap();
        fs::create_dir_all(d.join("docs")).unwrap();
        fs::write(d.join("node_modules").join("x.txt"), "").unwrap();
        fs::write(d.join("~$temp.docx"), "").unwrap();
        fs::write(d.join("docs").join("budget 2026.xlsx"), "").unwrap();
        fs::write(d.join("my budget.txt"), "").unwrap();
        let idx = build_index(&[d.to_string_lossy().into_owned()]);
        let names: Vec<&str> = idx.iter().map(|f| f.name.as_str()).collect();
        assert!(!names.contains(&"x.txt") && !names.contains(&"~$temp.docx"));
        let tokens = vec!["budget".to_string()];
        let a = idx.iter().find(|f| f.name == "budget 2026.xlsx").unwrap();
        let b = idx.iter().find(|f| f.name == "my budget.txt").unwrap();
        assert!(score(a, &tokens).unwrap() < score(b, &tokens).unwrap());
        let _ = fs::remove_dir_all(&d);
    }
}
