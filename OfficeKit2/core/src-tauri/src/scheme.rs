//! The `okmod` file server: serves module files (only from the module's own folder) and the SDK.

use std::{fs, path::Path};

use tauri::http::{header, Response, StatusCode};

use crate::manifest::valid_id;

pub const SDK_JS: &[u8] = include_bytes!("../sdk/ok.js");
pub const SDK_CSS: &[u8] = include_bytes!("../sdk/ok.css");

/// What a module page is allowed to do. No network: only its own files, and the one IPC door.
pub const MODULE_CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
font-src 'self' data:; media-src 'self' blob: data:; connect-src 'self' data: blob:; worker-src 'self' blob:; \
frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; sandbox allow-scripts";

fn pct_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "wasm" => "application/wasm",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Resolve `/<module id>/<relative path>` to a real file inside that module's folder.
pub fn resolve(module_dir: &Path, rel: &str) -> Result<std::path::PathBuf, StatusCode> {
    if rel.contains('\\') || rel.contains(':') || rel.contains('\0') {
        return Err(StatusCode::FORBIDDEN);
    }
    let segs: Vec<&str> = rel.split('/').collect();
    if segs.iter().any(|s| s.is_empty() || *s == "." || *s == "..") {
        return Err(StatusCode::FORBIDDEN);
    }
    let base = fs::canonicalize(module_dir).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut p = base.clone();
    for s in &segs {
        p.push(s);
    }
    let real = fs::canonicalize(&p).map_err(|_| StatusCode::NOT_FOUND)?;
    // stays inside the module's own folder (this also catches symlinks and junctions)
    if !real.starts_with(&base) || !real.is_file() {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(real)
}

/// `lookup` turns a module id into its folder (only for modules that are switched on).
/// `theme` is the core's theme setting (system, light or dark). It is put in front of the SDK so the page has the right
/// colours from its very first paint, with no flash of the wrong theme.
pub fn respond(uri_path: &str, theme: &str, lookup: impl Fn(&str) -> Option<std::path::PathBuf>) -> Response<Vec<u8>> {
    let fail = |code: StatusCode| Response::builder().status(code).header("Content-Security-Policy", MODULE_CSP).body(Vec::new()).unwrap();
    let Some(decoded) = pct_decode(uri_path.trim_start_matches('/')) else { return fail(StatusCode::BAD_REQUEST) };
    let (bytes, ct) = if decoded == "_sdk/ok.js" {
        let theme = if ["system", "light", "dark"].contains(&theme) { theme } else { "system" };
        let mut b = format!("window.__okTheme=\"{theme}\";").into_bytes();
        b.extend_from_slice(SDK_JS);
        (b, "text/javascript; charset=utf-8")
    } else if decoded == "_sdk/ok.css" {
        (SDK_CSS.to_vec(), "text/css; charset=utf-8")
    } else {
        let Some((id, rel)) = decoded.split_once('/') else { return fail(StatusCode::FORBIDDEN) };
        if !valid_id(id) {
            return fail(StatusCode::FORBIDDEN);
        }
        let Some(dir) = lookup(id) else { return fail(StatusCode::FORBIDDEN) };
        match resolve(&dir, rel) {
            Ok(real) => match fs::read(&real) {
                Ok(b) => (b, mime(&real)),
                Err(_) => return fail(StatusCode::NOT_FOUND),
            },
            Err(c) => return fail(c),
        }
    };
    Response::builder()
        .status(200)
        .header(header::CONTENT_TYPE, ct)
        .header("Content-Security-Policy", MODULE_CSP)
        .header("Access-Control-Allow-Origin", "*")
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store")
        .body(bytes)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("ok2-scheme-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn serves_files_inside_the_module_only() {
        let d = tmp("serve");
        let m = d.join("demo");
        fs::create_dir_all(m.join("sub")).unwrap();
        fs::write(m.join("index.html"), "hi").unwrap();
        fs::write(m.join("sub/a.js"), "1").unwrap();
        fs::write(d.join("secret.txt"), "no").unwrap();
        assert!(resolve(&m, "index.html").is_ok());
        assert!(resolve(&m, "sub/a.js").is_ok());
        for bad in ["../secret.txt", "sub/../../secret.txt", "..\\secret.txt", "C:/Windows/win.ini", "sub", "", "a//b", "index.html:stream"] {
            assert!(resolve(&m, bad).is_err(), "should refuse {bad:?}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn respond_checks_ids_and_serves_the_sdk() {
        let d = tmp("respond");
        fs::create_dir_all(d.join("demo")).unwrap();
        fs::write(d.join("demo/index.html"), "ok").unwrap();
        let dd = d.clone();
        let lookup = move |id: &str| (id == "demo").then(|| dd.join("demo"));
        assert_eq!(respond("/demo/index.html", "system", &lookup).status(), 200);
        assert_eq!(respond("/other/index.html", "system", &lookup).status(), 403);
        assert_eq!(respond("/demo/%2e%2e/x", "system", &lookup).status(), 403);
        assert_eq!(respond("/demo/..%5Cx", "system", &lookup).status(), 403);
        assert_eq!(respond("/Demo/index.html", "system", &lookup).status(), 403);
        assert_eq!(respond("/_sdk/ok.js", "system", &lookup).status(), 200);
        assert_eq!(respond("/_sdk/other.js", "system", &lookup).status(), 403);
        assert_eq!(respond("/_sdk/ok.css", "system", &lookup).status(), 200);
        // the theme is put in front of the SDK, and only a known value is accepted
        let js = |t: &str| String::from_utf8(respond("/_sdk/ok.js", t, &lookup).into_body()).unwrap();
        assert!(js("dark").starts_with("window.__okTheme=\"dark\";"));
        assert!(js("x\";alert(1);//").starts_with("window.__okTheme=\"system\";"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn junction_inside_a_module_cannot_leak_files() {
        let d = tmp("junction");
        let m = d.join("demo");
        let outside = d.join("outside");
        fs::create_dir_all(&m).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "no").unwrap();
        let link = m.join("evil");
        let made = std::os::windows::fs::symlink_dir(&outside, &link).is_ok()
            || std::process::Command::new("cmd").args(["/C", "mklink", "/J", &link.to_string_lossy(), &outside.to_string_lossy()]).output().map(|o| o.status.success()).unwrap_or(false);
        assert!(made);
        assert!(resolve(&m, "evil/secret.txt").is_err());
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&d);
    }
}
