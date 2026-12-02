//! module.json: parsing, strict validation and the manifest cache.
//! A bad manifest never crashes the core: the module shows up as "Broken" with a plain-English reason.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const API_VERSION: u32 = 1;
pub const PERMISSIONS: [&str; 7] = ["clipboard", "search", "files:pick", "files:save", "notify", "schedule", "email"];
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

/// What a permission means, in words a non-technical person understands.
pub fn permission_text(p: &str) -> &'static str {
    match p {
        "clipboard" => "Read and copy text on your clipboard",
        "search" => "Add its own items to Quick Search",
        "files:pick" => "Ask you to choose files, then read the ones you choose",
        "files:save" => "Ask you where to save files (or which folder to save them in), then save them there",
        "notify" => "Show Windows notifications",
        "schedule" => "Show reminders and alerts at times it sets, even when OfficeKit is in the background",
        "email" => "Start an email in your email app",
        _ => "Unknown permission",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub entry: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub id: String,
    pub title: String,
    /// Typed command: "n" lets the user type "n buy toner" in Quick Search (1-3 lowercase letters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// The .html page a typed command runs in (hidden). Defaults to the module's first page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
}

pub fn valid_prefix(p: &str) -> bool {
    (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_lowercase())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hotkey {
    pub id: String,
    pub title: String,
    pub default: String,
    #[serde(default)]
    pub popup: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Popup {
    pub id: String,
    pub entry: String,
    #[serde(default = "d_w")]
    pub width: u32,
    #[serde(default = "d_h")]
    pub height: u32,
}
fn d_w() -> u32 {
    420
}
fn d_h() -> u32 {
    260
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub default: Value,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub options: Vec<String>,
}

/// Data a module offers to other modules (after the user approves each one that wants it).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Share {
    pub id: String,
    /// In words a person understands: "names, companies and emails".
    pub title: String,
    pub fields: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Contributes {
    #[serde(default)]
    pub shares: Vec<Share>,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub commands: Vec<Command>,
    #[serde(default)]
    pub hotkeys: Vec<Hotkey>,
    #[serde(default)]
    pub popups: Vec<Popup>,
    #[serde(default)]
    pub settings: Vec<Setting>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: u32,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    /// Optional heading the sidebar and Home file this tool under (for example "Capture"). Tools with no group are listed together.
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Data this module reads from another module, as "module/share" (each one is approved by the user like a permission).
    #[serde(default)]
    pub uses: Vec<String>,
    #[serde(default)]
    pub contributes: Contributes,
}

impl Manifest {
    /// Everything the user is asked to approve: the permissions, then `uses:<module>/<share>` for each shared-data read.
    pub fn grants(&self) -> Vec<String> {
        self.permissions.iter().cloned().chain(self.uses.iter().map(|u| format!("uses:{u}"))).collect()
    }
}

pub fn valid_share_ref(u: &str) -> bool {
    match u.split_once('/') {
        Some((m, s)) => valid_id(m) && valid_id(s),
        None => false,
    }
}

/// A module found on disk: either usable (`manifest` present) or broken (`error` present).
#[derive(Clone, Debug)]
pub struct ModuleRec {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Option<Manifest>,
    pub error: Option<String>,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A relative path inside a module folder: no `..`, no backslash, no drive letter, not absolute.
pub fn safe_rel(p: &str) -> bool {
    if p.is_empty() || p.len() > 200 || p.contains('\\') || p.contains(':') || p.contains('\0') || p.starts_with('/') {
        return false;
    }
    p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

fn semver_like(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() < 7 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Turn a serde error into something a person can read.
fn friendly_parse_error(e: &serde_json::Error) -> String {
    let m = e.to_string();
    if let Some(rest) = m.strip_prefix("unknown field `") {
        let name = rest.split('`').next().unwrap_or("?");
        return format!("module.json has a field OfficeKit doesn't know: “{name}”. Check the spelling.");
    }
    if let Some(rest) = m.strip_prefix("missing field `") {
        let name = rest.split('`').next().unwrap_or("?");
        return format!("module.json is missing the required field “{name}”.");
    }
    if e.is_syntax() || e.is_eof() {
        return format!("module.json isn't valid JSON (line {}, column {}).", e.line(), e.column());
    }
    format!("module.json has a wrong value: {m}")
}

/// Validate a parsed manifest against its folder. Returns the first problem in plain English.
pub fn validate(m: &Manifest, folder_name: &str, dir: &Path, check_files: bool) -> Result<(), String> {
    if !valid_id(&m.id) {
        return Err(format!("The id “{}” isn't allowed. Use lowercase letters, digits and “-” only.", m.id));
    }
    if m.id != folder_name {
        return Err(format!("The folder is called “{folder_name}” but module.json says the id is “{}”. They must match.", m.id));
    }
    if m.api != API_VERSION {
        return Err(if m.api > API_VERSION {
            format!("This module needs a newer OfficeKit (it uses module API {}; this OfficeKit supports API {API_VERSION}).", m.api)
        } else {
            format!("This module was made for an older, unsupported module API ({}).", m.api)
        });
    }
    if m.name.trim().is_empty() || m.name.len() > 60 {
        return Err("The module needs a name (1 to 60 characters).".into());
    }
    if !semver_like(&m.version) {
        return Err(format!("The version “{}” should look like 1.2.3.", m.version));
    }
    if m.author.len() > 80 || m.description.len() > 300 {
        return Err("The author (80 characters) or description (300 characters) is too long.".into());
    }
    if m.group.chars().count() > 30 || m.group.chars().any(|c| c.is_control()) {
        return Err("The group (up to 30 characters, plain text) is not valid.".into());
    }
    let mut seen = HashSet::new();
    for p in &m.permissions {
        if !PERMISSIONS.contains(&p.as_str()) {
            return Err(format!("It asks for a permission OfficeKit doesn't know: “{p}”."));
        }
        if !seen.insert(p) {
            return Err(format!("The permission “{p}” is listed twice."));
        }
    }
    if m.uses.len() > 8 {
        return Err("It asks to read from too many other modules (the limit is 8).".into());
    }
    let mut seen_uses = HashSet::new();
    for u in &m.uses {
        if !valid_share_ref(u) {
            return Err(format!("“{u}” in “uses” should look like module-id/share-id."));
        }
        if !seen_uses.insert(u) {
            return Err(format!("“{u}” is listed twice in “uses”."));
        }
    }
    if m.contributes.shares.len() > 8 {
        return Err("It offers too many shared data sets (the limit is 8).".into());
    }
    let mut share_ids = HashSet::new();
    for sh in &m.contributes.shares {
        if !valid_id(&sh.id) {
            return Err(format!("The shared data id “{}” isn't allowed. Use lowercase letters, digits and “-” only.", sh.id));
        }
        if !share_ids.insert(&sh.id) {
            return Err(format!("Two shared data sets share the id “{}”.", sh.id));
        }
        if sh.title.trim().is_empty() || sh.title.len() > 100 {
            return Err(format!("The shared data “{}” needs a title (up to 100 characters) that says what it contains.", sh.id));
        }
        if sh.fields.is_empty() || sh.fields.len() > 12 {
            return Err(format!("The shared data “{}” needs between 1 and 12 fields.", sh.id));
        }
        let mut fs = HashSet::new();
        for f in &sh.fields {
            if f.is_empty() || f.len() > 24 || !f.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') || !fs.insert(f) {
                return Err(format!("The field “{f}” of the shared data “{}” isn't allowed (lowercase letters, digits and “_”, no repeats).", sh.id));
            }
        }
    }
    if let Some(icon) = &m.icon {
        if !safe_rel(icon) {
            return Err(format!("The icon path “{icon}” isn't allowed."));
        }
    }
    let c = &m.contributes;
    let entry_ok = |what: &str, entry: &str| -> Result<(), String> {
        if !safe_rel(entry) {
            return Err(format!("The {what} entry “{entry}” isn't a safe path inside the module folder."));
        }
        if !(entry.ends_with(".html") || entry.ends_with(".htm")) {
            return Err(format!("The {what} entry “{entry}” must be an .html file."));
        }
        if check_files && !dir.join(entry).is_file() {
            return Err(format!("The {what} entry “{entry}” doesn't exist in the module folder."));
        }
        Ok(())
    };
    let ident = |what: &str, id: &str| -> Result<(), String> {
        if valid_id(id) {
            Ok(())
        } else {
            Err(format!("The {what} id “{id}” isn't allowed. Use lowercase letters, digits and “-” only."))
        }
    };
    let mut ids = HashSet::new();
    for p in &c.pages {
        ident("page", &p.id)?;
        if !ids.insert(&p.id) {
            return Err(format!("Two pages share the id “{}”.", p.id));
        }
        if p.title.trim().is_empty() {
            return Err(format!("The page “{}” needs a title.", p.id));
        }
        entry_ok("page", &p.entry)?;
    }
    let mut ids = HashSet::new();
    for p in &c.popups {
        ident("pop-up", &p.id)?;
        if !ids.insert(&p.id) {
            return Err(format!("Two pop-ups share the id “{}”.", p.id));
        }
        if !(120..=2000).contains(&p.width) || !(80..=2000).contains(&p.height) {
            return Err(format!("The pop-up “{}” has a size that is too small or too large.", p.id));
        }
        entry_ok("pop-up", &p.entry)?;
    }
    let mut ids = HashSet::new();
    let mut prefixes: HashSet<String> = HashSet::new();
    for cmd in &c.commands {
        ident("command", &cmd.id)?;
        if !ids.insert(&cmd.id) {
            return Err(format!("Two commands share the id “{}”.", cmd.id));
        }
        if cmd.title.trim().is_empty() {
            return Err(format!("The command “{}” needs a title.", cmd.id));
        }
        if let Some(p) = &cmd.prefix {
            if !valid_prefix(p) {
                return Err(format!("The prefix “{p}” of the command “{}” must be 1 to 3 lowercase letters (like “n”).", cmd.id));
            }
            if !prefixes.insert(p.clone()) {
                return Err(format!("Two commands of this module use the prefix “{p}”."));
            }
        }
        if let Some(e) = &cmd.entry {
            if cmd.prefix.is_none() {
                return Err(format!("The command “{}” has an entry but no prefix (only typed commands run in a hidden page).", cmd.id));
            }
            entry_ok("command", e)?;
        }
    }
    let mut ids = HashSet::new();
    for h in &c.hotkeys {
        ident("hotkey", &h.id)?;
        if !ids.insert(&h.id) {
            return Err(format!("Two hotkeys share the id “{}”.", h.id));
        }
        if h.title.trim().is_empty() || h.default.trim().is_empty() {
            return Err(format!("The hotkey “{}” needs a title and a default shortcut.", h.id));
        }
        if let Some(pu) = &h.popup {
            if !c.popups.iter().any(|p| &p.id == pu) {
                return Err(format!("The hotkey “{}” opens the pop-up “{pu}”, which the module doesn't have.", h.id));
            }
        }
    }
    let mut keys = HashSet::new();
    for s in &c.settings {
        if s.key.is_empty() || s.key.len() > 40 || !s.key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Err(format!("The setting key “{}” isn't allowed.", s.key));
        }
        if !keys.insert(&s.key) {
            return Err(format!("Two settings share the key “{}”.", s.key));
        }
        let bad = |why: &str| Err(format!("The setting “{}” {why}.", s.key));
        match s.kind.as_str() {
            "text" => {
                if !(s.default.is_string() || s.default.is_null()) {
                    return bad("needs a text default");
                }
            }
            "number" => {
                if !(s.default.is_number() || s.default.is_null()) {
                    return bad("needs a number default");
                }
                if let (Some(lo), Some(hi)) = (s.min, s.max) {
                    if lo > hi {
                        return bad("has a minimum above its maximum");
                    }
                }
                if let Some(d) = s.default.as_f64() {
                    if s.min.is_some_and(|lo| d < lo) || s.max.is_some_and(|hi| d > hi) {
                        return bad("has a default outside its minimum and maximum");
                    }
                }
            }
            "toggle" => {
                if !(s.default.is_boolean() || s.default.is_null()) {
                    return bad("needs a true/false default");
                }
            }
            "choice" => {
                if s.options.is_empty() {
                    return bad("needs a list of options");
                }
                if let Some(d) = s.default.as_str() {
                    if !s.options.iter().any(|o| o == d) {
                        return bad("has a default that isn't one of its options");
                    }
                } else if !s.default.is_null() {
                    return bad("needs a text default");
                }
            }
            other => return Err(format!("The setting “{}” has an unknown type “{other}”.", s.key)),
        }
    }
    Ok(())
}

/// The default value of a setting when the user hasn't changed it.
pub fn setting_default(s: &Setting) -> Value {
    if !s.default.is_null() {
        return s.default.clone();
    }
    match s.kind.as_str() {
        "text" => Value::String(String::new()),
        "number" => serde_json::json!(s.min.unwrap_or(0.0)),
        "toggle" => Value::Bool(false),
        _ => s.options.first().map(|o| Value::String(o.clone())).unwrap_or(Value::Null),
    }
}

/// Check a user-supplied value against a setting's definition.
pub fn check_setting_value(s: &Setting, v: &Value) -> Result<Value, String> {
    match s.kind.as_str() {
        "text" => v
            .as_str()
            .map(|t| Value::String(t.chars().take(2000).collect()))
            .ok_or_else(|| "That setting takes text.".to_string()),
        "number" => {
            let n = v.as_f64().ok_or("That setting takes a number.")?;
            if s.min.is_some_and(|lo| n < lo) || s.max.is_some_and(|hi| n > hi) {
                return Err("That number is outside the allowed range.".into());
            }
            Ok(v.clone())
        }
        "toggle" => v.as_bool().map(Value::Bool).ok_or_else(|| "That setting takes on or off.".to_string()),
        "choice" => {
            let t = v.as_str().ok_or("That setting takes one of its options.")?;
            if s.options.iter().any(|o| o == t) {
                Ok(v.clone())
            } else {
                Err("That isn't one of the options.".into())
            }
        }
        _ => Err("Unknown setting type.".into()),
    }
}

/// Read and validate one module folder. Never panics; a failure becomes a Broken record.
pub fn load_one(dir: &Path) -> ModuleRec {
    let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let broken = |why: String| ModuleRec { id: folder.clone(), dir: dir.to_path_buf(), manifest: None, error: Some(why) };
    let mp = dir.join("module.json");
    let meta = match fs::metadata(&mp) {
        Ok(m) => m,
        Err(_) => return broken("There is no module.json in this folder.".into()),
    };
    if meta.len() > MAX_MANIFEST_BYTES {
        return broken("module.json is far too big.".into());
    }
    let text = match fs::read_to_string(&mp) {
        Ok(t) => t.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(t),
        Err(e) => return broken(format!("module.json can't be read: {e}")),
    };
    let m: Manifest = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => return broken(friendly_parse_error(&e)),
    };
    match validate(&m, &folder, dir, true) {
        Ok(()) => ModuleRec { id: m.id.clone(), dir: dir.to_path_buf(), manifest: Some(m), error: None },
        Err(why) => broken(why),
    }
}

fn mtime(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

type Stamp = (Option<SystemTime>, Option<SystemTime>);

/// Remembers parsed manifests; a folder is re-read only when its module.json or folder time changed.
#[derive(Default)]
pub struct ManifestCache {
    map: HashMap<PathBuf, (Stamp, ModuleRec)>,
    pub rescans: usize,
}

impl ManifestCache {
    pub fn scan(&mut self, roots: &[PathBuf]) -> Vec<ModuleRec> {
        let mut out: Vec<ModuleRec> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut live: HashSet<PathBuf> = HashSet::new();
        for root in roots {
            let Ok(rd) = fs::read_dir(root) else { continue };
            for e in rd.flatten() {
                let dir = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('_') || name.starts_with('.') || !dir.is_dir() {
                    continue;
                }
                live.insert(dir.clone());
                let stamp: Stamp = (mtime(&dir.join("module.json")), mtime(&dir));
                let rec = match self.map.get(&dir) {
                    Some((s, rec)) if *s == stamp => rec.clone(),
                    _ => {
                        self.rescans += 1;
                        let rec = load_one(&dir);
                        self.map.insert(dir.clone(), (stamp, rec.clone()));
                        rec
                    }
                };
                if !seen_ids.insert(rec.id.clone()) {
                    continue; // the same id in an earlier folder wins
                }
                out.push(rec);
            }
        }
        self.map.retain(|k, _| live.contains(k));
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Manifest {
        serde_json::from_str(r#"{"id":"demo","name":"Demo","version":"0.1.0","api":1,"permissions":["clipboard"]}"#).unwrap()
    }
    fn check(m: &Manifest) -> Result<(), String> {
        validate(m, "demo", Path::new("."), false)
    }

    #[test]
    fn good_manifest_passes() {
        assert!(check(&base()).is_ok());
    }

    #[test]
    fn full_sample_manifest_parses() {
        let t = r#"{"id":"sample","name":"Sample","version":"0.1.0","api":1,"author":"Ivan","description":"x","icon":"icon.svg",
          "permissions":["clipboard","search"],"contributes":{"pages":[{"id":"main","title":"Sample","entry":"index.html"}],
          "commands":[{"id":"say-hi","title":"Sample: say hi"}],
          "hotkeys":[{"id":"quick","title":"Open","default":"Ctrl+Alt+S","popup":"quick"}],
          "popups":[{"id":"quick","entry":"popup.html","width":420,"height":260}],
          "settings":[{"key":"greeting","label":"G","type":"text","default":"Hello"},
          {"key":"count","label":"C","type":"number","min":1,"max":10,"default":3},
          {"key":"loud","label":"L","type":"toggle","default":false},
          {"key":"style","label":"S","type":"choice","options":["plain","fancy"],"default":"plain"}]}}"#;
        let m: Manifest = serde_json::from_str(t).unwrap();
        assert!(validate(&m, "sample", Path::new("."), false).is_ok());
    }

    #[test]
    fn group_is_optional_and_checked() {
        let mut m = base();
        assert_eq!(m.group, "");
        m.group = "Capture".into();
        assert!(check(&m).is_ok());
        m.group = "x".repeat(31);
        assert!(check(&m).unwrap_err().contains("group"));
        m.group = "bad
name".into();
        assert!(check(&m).is_err());
        let parsed: Manifest = serde_json::from_str(r#"{"id":"demo","name":"D","version":"1.0.0","api":1,"group":"Files"}"#).unwrap();
        assert_eq!(parsed.group, "Files");
    }

    #[test]
    fn bad_id_and_folder_mismatch() {
        let mut m = base();
        m.id = "Demo!".into();
        assert!(validate(&m, "Demo!", Path::new("."), false).unwrap_err().contains("isn't allowed"));
        let m = base();
        assert!(validate(&m, "other", Path::new("."), false).unwrap_err().contains("must match"));
    }

    #[test]
    fn api_version_is_checked() {
        let mut m = base();
        m.api = 2;
        assert!(check(&m).unwrap_err().contains("newer OfficeKit"));
        m.api = 0;
        assert!(check(&m).unwrap_err().contains("older"));
    }

    #[test]
    fn unknown_permission_rejected() {
        let mut m = base();
        m.permissions.push("network".into());
        assert!(check(&m).unwrap_err().contains("network"));
        let mut m = base();
        m.permissions.push("clipboard".into());
        assert!(check(&m).unwrap_err().contains("twice"));
    }

    #[test]
    fn unknown_top_level_field_rejected_in_plain_english() {
        let e = serde_json::from_str::<Manifest>(r#"{"id":"a","name":"A","version":"0.1.0","api":1,"nope":1}"#).unwrap_err();
        assert!(friendly_parse_error(&e).contains("nope"));
        let e = serde_json::from_str::<Manifest>(r#"{"id":"a"}"#).unwrap_err();
        assert!(friendly_parse_error(&e).contains("missing"));
        let e = serde_json::from_str::<Manifest>("{oops").unwrap_err();
        assert!(friendly_parse_error(&e).contains("valid JSON"));
    }

    #[test]
    fn bad_version_and_paths() {
        let mut m = base();
        m.version = "1.0".into();
        assert!(check(&m).is_err());
        let mut m = base();
        m.contributes.pages.push(Page { id: "main".into(), title: "T".into(), entry: "../x.html".into() });
        assert!(check(&m).unwrap_err().contains("safe path"));
        let mut m = base();
        m.contributes.pages.push(Page { id: "main".into(), title: "T".into(), entry: "C:/x.html".into() });
        assert!(check(&m).is_err());
    }

    #[test]
    fn hotkey_must_point_at_a_real_popup() {
        let mut m = base();
        m.contributes.hotkeys.push(Hotkey { id: "k".into(), title: "K".into(), default: "Ctrl+Alt+K".into(), popup: Some("nope".into()) });
        assert!(check(&m).unwrap_err().contains("pop-up"));
    }

    fn setting(kind: &str, default: Value, min: Option<f64>, max: Option<f64>, options: &[&str]) -> Setting {
        Setting { key: "k".into(), label: "K".into(), kind: kind.into(), default, min, max, options: options.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn settings_are_validated() {
        let mut m = base();
        m.contributes.settings.push(setting("number", serde_json::json!(50), Some(1.0), Some(10.0), &[]));
        assert!(check(&m).unwrap_err().contains("outside"));
        let mut m = base();
        m.contributes.settings.push(setting("choice", serde_json::json!("zzz"), None, None, &["a"]));
        assert!(check(&m).unwrap_err().contains("options"));
        let mut m = base();
        m.contributes.settings.push(setting("colour", Value::Null, None, None, &[]));
        assert!(check(&m).unwrap_err().contains("unknown type"));
    }

    #[test]
    fn setting_values_are_checked() {
        let s = setting("number", serde_json::json!(3), Some(1.0), Some(10.0), &[]);
        assert!(check_setting_value(&s, &serde_json::json!(5)).is_ok());
        assert!(check_setting_value(&s, &serde_json::json!(50)).is_err());
        assert!(check_setting_value(&s, &serde_json::json!("x")).is_err());
    }

    #[test]
    fn typed_command_prefixes_are_validated() {
        let cmd = |id: &str, prefix: Option<&str>, entry: Option<&str>| Command { id: id.into(), title: "T".into(), prefix: prefix.map(String::from), entry: entry.map(String::from) };
        for bad in ["", "N", "abcd", "n1", "n ", "é", "n-"] {
            let mut m = base();
            m.contributes.commands.push(cmd("c", Some(bad), None));
            assert!(check(&m).unwrap_err().contains("prefix"), "should reject prefix {bad:?}");
        }
        for ok in ["n", "ab", "abc"] {
            let mut m = base();
            m.contributes.commands.push(cmd("c", Some(ok), None));
            assert!(check(&m).is_ok(), "should accept prefix {ok:?}");
        }
        let mut m = base();
        m.contributes.commands.push(cmd("a", Some("n"), None));
        m.contributes.commands.push(cmd("b", Some("n"), None));
        assert!(check(&m).unwrap_err().contains("same") || check(&m).unwrap_err().contains("prefix"));
        let mut m = base();
        m.contributes.commands.push(cmd("a", None, Some("h.html")));
        assert!(check(&m).unwrap_err().contains("no prefix"));
        let mut m = base();
        m.contributes.commands.push(cmd("a", Some("n"), Some("../h.html")));
        assert!(check(&m).unwrap_err().contains("safe path"));
        // the manifest field is spelled "prefix"
        let m: Manifest = serde_json::from_str(r#"{"id":"demo","name":"D","version":"0.1.0","api":1,"contributes":{"commands":[{"id":"q","title":"Q","prefix":"n"}]}}"#).unwrap();
        assert_eq!(m.contributes.commands[0].prefix.as_deref(), Some("n"));
    }

    #[test]
    fn safe_rel_paths() {
        for ok in ["a.html", "dir/a.html", "a-b/c_d.js"] {
            assert!(safe_rel(ok), "{ok}");
        }
        for bad in ["", "../a", "a/../b", "a\\b", "C:/a", "/a", "a//b", "./a", "a:b"] {
            assert!(!safe_rel(bad), "{bad}");
        }
    }

    #[test]
    fn broken_folders_never_panic_and_cache_works() {
        let tmp = std::env::temp_dir().join(format!("ok2-man-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("good")).unwrap();
        fs::create_dir_all(tmp.join("bad")).unwrap();
        fs::create_dir_all(tmp.join("empty")).unwrap();
        fs::write(tmp.join("good/module.json"), r#"{"id":"good","name":"G","version":"0.1.0","api":1}"#).unwrap();
        fs::write(tmp.join("bad/module.json"), "{ not json").unwrap();
        let mut c = ManifestCache::default();
        let recs = c.scan(&[tmp.clone()]);
        assert_eq!(recs.len(), 3);
        assert!(recs.iter().find(|r| r.id == "good").unwrap().error.is_none());
        assert!(recs.iter().find(|r| r.id == "bad").unwrap().error.as_ref().unwrap().contains("valid JSON"));
        assert!(recs.iter().find(|r| r.id == "empty").unwrap().error.as_ref().unwrap().contains("no module.json"));
        assert_eq!(c.rescans, 3);
        c.scan(&[tmp.clone()]);
        assert_eq!(c.rescans, 3, "unchanged folders are not re-read");
        let _ = fs::remove_dir_all(&tmp);
    }

    fn with(extra: &str) -> Manifest {
        serde_json::from_str(&format!(r#"{{"id":"demo","name":"Demo","version":"0.1.0","api":1,{extra}}}"#)).unwrap()
    }

    #[test]
    fn the_new_permissions_and_uses_are_known_and_worded_for_a_person() {
        assert!(check(&with(r#""permissions":["schedule","email","clipboard"]"#)).is_ok());
        assert!(permission_text("schedule").contains("even when OfficeKit is in the background"));
        assert_eq!(permission_text("email"), "Start an email in your email app");
        let m = with(r#""permissions":["schedule"],"uses":["contacts/people"]"#);
        assert_eq!(m.grants(), vec!["schedule".to_string(), "uses:contacts/people".to_string()]);
        assert!(check(&m).is_ok());
    }

    #[test]
    fn bad_uses_and_shares_are_refused_in_plain_english() {
        for bad in [r#""uses":["people"]"#, r#""uses":["../x/y"]"#, r#""uses":["a/b/c"]"#, r#""uses":["Contacts/People"]"#, r#""uses":["a/b","a/b"]"#, r#""uses":["a/b","c/d","e/f","g/h","i/j","k/l","m/n","o/p","q/r"]"#] {
            assert!(check(&with(bad)).is_err(), "{bad}");
        }
        let share = |fields: &str, title: &str| with(&format!(r#""contributes":{{"shares":[{{"id":"people","title":"{title}","fields":{fields}}}]}}"#));
        assert!(check(&share(r#"["name","company","email"]"#, "names, companies and emails")).is_ok());
        for (f, t) in [("[]", "x"), (r#"["Name"]"#, "x"), (r#"["name","name"]"#, "x"), (r#"["na me"]"#, "x"), (r#"["name"]"#, "  ")] {
            assert!(check(&share(f, t)).is_err(), "{f} {t}");
        }
        let long: Vec<String> = (0..13).map(|i| format!("\"f{i}\"")).collect();
        assert!(check(&share(&format!("[{}]", long.join(",")), "x")).is_err(), "more than 12 fields");
    }
}
