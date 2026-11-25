//! `officekit2-core.exe --check-module <folder>`: the same validator the core uses, plus a few
//! "will this actually run here?" checks that a module author wants to hear about early
//! (inline scripts and links to the internet are blocked at run time, so flag them at build time).

use std::{fs, path::Path};

use crate::manifest;

#[derive(Default, Debug)]
pub struct Report {
    pub problems: Vec<String>,
    pub warnings: Vec<String>,
}

fn is_external(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    v.starts_with("http://") || v.starts_with("https://") || v.starts_with("//") || v.starts_with("ftp:") || v.starts_with("ws:") || v.starts_with("wss:")
}

/// A tiny HTML tag scanner: yields (tag name, attributes as (name, value)) for each opening tag.
/// Good enough to find `<script>` without `src`, `on…=` handlers and external URLs; not a full parser.
fn tags(html: &str) -> Vec<(String, Vec<(String, String)>, bool)> {
    let b = html.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map(|p| i + p + 3).unwrap_or(b.len());
            continue;
        }
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'/' || b[j] == b'!') {
            i = j;
            continue;
        }
        let start = j;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-') {
            j += 1;
        }
        let name = html[start..j].to_ascii_lowercase();
        if name.is_empty() {
            i = j.max(i + 1);
            continue;
        }
        let mut attrs = vec![];
        loop {
            while j < b.len() && (b[j].is_ascii_whitespace() || b[j] == b'/') {
                j += 1;
            }
            if j >= b.len() || b[j] == b'>' {
                j += 1;
                break;
            }
            let a0 = j;
            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'=' && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            let an = html[a0..j].to_ascii_lowercase();
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut val = String::new();
            if j < b.len() && b[j] == b'=' {
                j += 1;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                    let q = b[j];
                    let v0 = j + 1;
                    j = v0;
                    while j < b.len() && b[j] != q {
                        j += 1;
                    }
                    val = html[v0..j.min(b.len())].to_string();
                    j += 1;
                } else {
                    let v0 = j;
                    while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                        j += 1;
                    }
                    val = html[v0..j].to_string();
                }
            }
            if !an.is_empty() {
                attrs.push((an, val));
            }
        }
        // does a closing </script> follow immediately with only whitespace between? (used for "empty inline script")
        let rest = &html[j.min(b.len())..];
        let body_empty = rest.trim_start().to_ascii_lowercase().starts_with("</script");
        out.push((name, attrs, body_empty));
        i = j.max(i + 1);
    }
    out
}

fn lint_html(rel: &str, html: &str, r: &mut Report) {
    for (name, attrs, empty) in tags(html) {
        if name == "script" {
            let src = attrs.iter().find(|(a, _)| a == "src");
            match src {
                None if !empty => r.problems.push(format!("{rel}: has an inline <script>. Inline scripts are blocked inside OfficeKit; move the code into a separate .js file.")),
                Some((_, v)) if is_external(v) => r.problems.push(format!("{rel}: loads a script from the internet ({v}). Modules have no internet; put the file inside the module folder.")),
                _ => {}
            }
        }
        for (a, v) in &attrs {
            if a.starts_with("on") && a.len() > 2 && a.bytes().all(|b| b.is_ascii_lowercase()) {
                r.problems.push(format!("{rel}: <{name}> has an inline “{a}” handler. Inline handlers are blocked; attach the event from a .js file."));
            }
            if matches!(a.as_str(), "src" | "href" | "action" | "poster" | "data") && is_external(v) && name != "a" {
                r.problems.push(format!("{rel}: <{name}> points at the internet ({v}). Modules have no internet; bundle the file into the module folder."));
            }
            if a == "href" && name == "a" && is_external(v) {
                r.warnings.push(format!("{rel}: a link to {v} won't open (modules can't navigate away)."));
            }
            if v.trim_start().to_ascii_lowercase().starts_with("javascript:") {
                r.problems.push(format!("{rel}: <{name}> uses a javascript: address, which is blocked."));
            }
        }
    }
}

fn lint_css(rel: &str, css: &str, r: &mut Report) {
    let l = css.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = l[from..].find("url(") {
        let at = from + p + 4;
        let inner = l[at..].trim_start().trim_start_matches(['"', '\'']);
        if is_external(inner) {
            r.problems.push(format!("{rel}: the style sheet loads something from the internet. Bundle fonts and images into the module folder."));
            break;
        }
        from = at;
    }
    if l.contains("@import") {
        let after = l.split("@import").nth(1).unwrap_or("").trim_start().trim_start_matches(['u', 'r', 'l', '(', '"', '\'']);
        if is_external(after) {
            r.problems.push(format!("{rel}: the style sheet imports something from the internet. Bundle it into the module folder."));
        }
    }
}

fn walk(dir: &Path, base: &Path, files: &mut Vec<(String, std::path::PathBuf)>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name == "node_modules" || name.starts_with('.') {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(&p, base, files, depth + 1);
        } else if let Ok(rel) = p.strip_prefix(base) {
            files.push((rel.to_string_lossy().replace('\\', "/"), p));
        }
    }
}

/// Everything wrong (or suspicious) with a module folder, in plain English.
pub fn check_folder(dir: &Path) -> Report {
    let mut r = Report::default();
    if !dir.is_dir() {
        r.problems.push(format!("“{}” isn't a folder.", dir.display()));
        return r;
    }
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    // `load_one` uses the folder name as the id; a canonical path on Windows keeps that name
    let rec = manifest::load_one(&dir);
    if let Some(e) = &rec.error {
        r.problems.push(e.clone());
    }
    let mut files = vec![];
    walk(&dir, &dir, &mut files, 0);
    let mut total: u64 = 0;
    for (rel, p) in &files {
        total += fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let ext = rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "html" | "htm" => match fs::read_to_string(p) {
                Ok(t) => lint_html(rel, &t, &mut r),
                Err(_) => r.warnings.push(format!("{rel}: couldn't be read as text.")),
            },
            "css" => {
                if let Ok(t) = fs::read_to_string(p) {
                    lint_css(rel, &t, &mut r);
                }
            }
            "map" => r.warnings.push(format!("{rel}: a source map isn't needed in a finished module (it makes the folder bigger).")),
            _ => {}
        }
    }
    if let Some(m) = &rec.manifest {
        if let Some(icon) = &m.icon {
            let ext = icon.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if !["svg", "png", "jpg", "jpeg", "webp", "ico"].contains(&ext.as_str()) {
                r.problems.push(format!("The icon “{icon}” must be an svg, png, jpg, webp or ico file."));
            }
        }
    }
    if total > 50 * 1024 * 1024 {
        r.warnings.push(format!("The module folder is {} MB. That is large for a module.", total / 1024 / 1024));
    }
    r
}

/// The command-line mode. Returns the exit code.
pub fn run_cli(folder: &str) -> i32 {
    let r = check_folder(Path::new(folder));
    for p in &r.problems {
        println!("problem: {p}");
    }
    for w in &r.warnings {
        println!("warning: {w}");
    }
    if r.problems.is_empty() {
        println!("ok: this module folder is fine{}", if r.warnings.is_empty() { "." } else { " (see the warnings above)." });
        0
    } else {
        println!("{} problem(s) found.", r.problems.len());
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("ok2-check-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn module(root: &Path, id: &str, html: &str, manifest_extra: &str) -> std::path::PathBuf {
        let d = root.join(id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("module.json"), format!(r#"{{"id":"{id}","name":"T","version":"0.1.0","api":1{manifest_extra},"contributes":{{"pages":[{{"id":"main","title":"T","entry":"index.html"}}]}}}}"#)).unwrap();
        fs::write(d.join("index.html"), html).unwrap();
        d
    }

    #[test]
    fn a_good_module_passes() {
        let root = tmp("good");
        let d = module(&root, "good", r#"<!doctype html><link rel="stylesheet" href="/_sdk/ok.css"><script src="/_sdk/ok.js"></script><script type="module" src="a.js"></script><script></script>"#, "");
        let r = check_folder(&d);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn inline_scripts_handlers_and_internet_links_are_flagged() {
        let root = tmp("bad");
        let d = module(&root, "bad", r#"<script>alert(1)</script><button onclick="x()">x</button><script src="https://cdn.example.com/a.js"></script><img src="//x.com/a.png"><a href="javascript:void(0)">x</a>"#, "");
        fs::write(d.join("a.css"), "@import url(https://fonts.example.com/x.css); body{background:url(http://x.com/a.png)}").unwrap();
        let r = check_folder(&d);
        let all = r.problems.join("\n");
        assert!(all.contains("inline <script>"), "{all}");
        assert!(all.contains("“onclick” handler"), "{all}");
        assert!(all.contains("loads a script from the internet"), "{all}");
        assert!(all.contains("points at the internet"), "{all}");
        assert!(all.contains("javascript:"), "{all}");
        assert!(all.contains("style sheet"), "{all}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_problems_use_the_core_validator() {
        let root = tmp("man");
        let d = module(&root, "man", "<p>x</p>", r#","permissions":["network"]"#);
        let r = check_folder(&d);
        assert!(r.problems.iter().any(|p| p.contains("network")), "{:?}", r.problems);
        // missing folder and missing manifest
        assert!(!check_folder(&root.join("nope")).problems.is_empty());
        fs::create_dir_all(root.join("empty")).unwrap();
        assert!(check_folder(&root.join("empty")).problems[0].contains("module.json"));
        // the id must equal the folder name
        fs::rename(&d, root.join("other")).unwrap();
        assert!(check_folder(&root.join("other")).problems[0].contains("must match"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn exit_codes() {
        let root = tmp("exit");
        let d = module(&root, "exit", "<p>fine</p>", "");
        assert_eq!(run_cli(&d.to_string_lossy()), 0);
        fs::write(d.join("index.html"), "<script>x</script>").unwrap();
        assert_eq!(run_cli(&d.to_string_lossy()), 1);
        let _ = fs::remove_dir_all(&root);
    }
}

/// Entry point for `--check-module`. The program is a windows-subsystem exe, so when it is started from a
/// terminal it has no console of its own: borrow the parent's so the messages show up.
pub fn check_module_cli(folder: Option<&str>) -> i32 {
    attach_parent_console();
    match folder {
        Some(f) => run_cli(f),
        None => {
            println!("Usage: officekit2-core --check-module <module folder>");
            2
        }
    }
}

#[cfg(windows)]
fn attach_parent_console() {
    use std::ffi::c_void;
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut c_void;
        fn AttachConsole(pid: u32) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *mut c_void, disp: u32, flags: u32, tmpl: *mut c_void) -> *mut c_void;
        fn SetStdHandle(n: u32, h: *mut c_void) -> i32;
    }
    const STD_OUTPUT: u32 = -11i32 as u32;
    const STD_ERROR: u32 = -12i32 as u32;
    unsafe {
        let cur = GetStdHandle(STD_OUTPUT);
        // already redirected to a pipe or file (for example by okpack)? keep it
        if !cur.is_null() && cur as isize != -1 {
            return;
        }
        if AttachConsole(u32::MAX) == 0 {
            return;
        }
        let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
        // GENERIC_READ|GENERIC_WRITE, FILE_SHARE_READ|WRITE, OPEN_EXISTING
        let h = CreateFileW(name.as_ptr(), 0xC000_0000, 3, std::ptr::null_mut(), 3, 0, std::ptr::null_mut());
        if !h.is_null() && h as isize != -1 {
            SetStdHandle(STD_OUTPUT, h);
            SetStdHandle(STD_ERROR, h);
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}
