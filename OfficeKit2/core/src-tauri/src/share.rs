//! Shared data between modules. A module can OFFER a data set in its manifest (`contributes.shares`) and another can
//! USE it (`"uses": ["contacts/people"]`). The user approves each "uses" like a permission.
//!
//! The provider publishes rows with `ok.share.publish`; the core keeps only the declared fields (text, length limited)
//! in the provider's own core area (`data/<provider>/.core/shares/<share>.json`), so they are there without opening the
//! provider. A consumer reads with `ok.share.get("module/share")` and gets an empty list when the provider isn't there.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::{
    manifest::{valid_share_ref, Manifest},
    state::Core,
    store::{self, cerr, CallRes},
};

pub const MAX_ROWS: usize = 20_000;
pub const MAX_VALUE_CHARS: usize = 300;

pub fn share_file(root: &Path, provider: &str, share: &str) -> PathBuf {
    root.join("data").join(provider).join(".core").join("shares").join(format!("{share}.json"))
}

fn clean_value(v: &Value) -> String {
    match v.as_str() {
        Some(s) => s.chars().filter(|c| !c.is_control() || *c == '\n').take(MAX_VALUE_CHARS).collect::<String>(),
        None => String::new(),
    }
}

/// Keep exactly the declared fields of every row (as text), drop everything else.
pub fn filter_rows(fields: &[String], rows: &Value) -> CallRes<Vec<Value>> {
    let arr = rows.as_array().ok_or_else(|| cerr("bad-args", "The rows must be a list."))?;
    if arr.len() > MAX_ROWS {
        return Err(cerr("too-big", format!("A shared data set can have at most {MAX_ROWS} rows.")));
    }
    Ok(arr
        .iter()
        .map(|r| {
            let mut m = Map::new();
            for f in fields {
                m.insert(f.clone(), Value::String(r.get(f).map(clean_value).unwrap_or_default()));
            }
            Value::Object(m)
        })
        .collect())
}

/// `ok.share.publish(share, rows)`: only a share this module declares.
pub fn publish(core: &Core, m: &Manifest, share: &str, rows: &Value) -> CallRes<usize> {
    let def = m
        .contributes
        .shares
        .iter()
        .find(|s| s.id == share)
        .ok_or_else(|| cerr("not-declared", format!("This module doesn't offer a shared data set called “{share}” in its module.json.")))?;
    let kept = filter_rows(&def.fields, rows)?;
    let bytes = serde_json::to_vec(&kept).map_err(|e| cerr("io", e.to_string()))?;
    store::atomic_write(&share_file(&core.root, &m.id, share), &bytes).map_err(|e| cerr("io", format!("Couldn't save the shared data: {e}")))?;
    Ok(kept.len())
}

/// `ok.share.get("module/share")`: the consumer must declare it in `uses` AND the user must have approved it.
pub fn get(core: &Core, consumer: &Manifest, name: &str) -> CallRes<Value> {
    if !valid_share_ref(name) {
        return Err(cerr("bad-args", "A shared data name looks like module-id/share-id."));
    }
    if !consumer.uses.iter().any(|u| u == name) {
        return Err(cerr("permission-denied", format!("This module didn't ask to read “{name}” (it isn't in its “uses” list).")));
    }
    if !core.permission_ok(consumer, &format!("uses:{name}")) {
        return Err(cerr("permission-denied", format!("You haven't approved reading “{name}” for this module yet.")));
    }
    let (provider, share) = name.split_once('/').unwrap_or((name, ""));
    // the provider must be installed, switched on and really offer it
    let offered = core.active_manifest(provider).is_some_and(|p| p.contributes.shares.iter().any(|s| s.id == share));
    if !offered {
        return Ok(json!([]));
    }
    let rows = store::read_text(&share_file(&core.root, provider, share)).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_else(|| json!([]));
    Ok(if rows.is_array() { rows } else { json!([]) })
}

/// Modules (switched on, with the right approval) that read this share.
pub fn consumers_of(core: &Core, provider: &str, share: &str) -> Vec<String> {
    let name = format!("{provider}/{share}");
    core.active_manifests().into_iter().filter(|m| m.uses.iter().any(|u| *u == name) && core.permission_ok(m, &format!("uses:{name}"))).map(|m| m.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Approval;

    fn manifests() -> (Manifest, Manifest) {
        let provider: Manifest = serde_json::from_str(
            r#"{"id":"contacts","name":"Contacts","version":"0.1.0","api":1,"contributes":{"shares":[{"id":"people","title":"names, companies and emails","fields":["name","company","email"]}]}}"#,
        )
        .unwrap();
        let consumer: Manifest = serde_json::from_str(r#"{"id":"templates","name":"Templates","version":"0.1.0","api":1,"uses":["contacts/people"]}"#).unwrap();
        (provider, consumer)
    }

    fn core_with(name: &str) -> Core {
        let root = std::env::temp_dir().join(format!("ok2-share-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Core::new(root, false, vec![])
    }

    #[test]
    fn only_declared_fields_are_kept_as_limited_text() {
        let f = vec!["name".to_string(), "email".to_string()];
        let rows = json!([{"name":"Ali","email":"a@b.my","phone":"123","secret":"x"},{"name":5},"nonsense",{"name":"x".repeat(900)}]);
        let out = filter_rows(&f, &rows).unwrap();
        assert_eq!(out[0], json!({"name":"Ali","email":"a@b.my"}));
        assert_eq!(out[1], json!({"name":"","email":""}), "a number is not text");
        assert_eq!(out[2], json!({"name":"","email":""}));
        assert_eq!(out[3]["name"].as_str().unwrap().len(), MAX_VALUE_CHARS);
        assert!(filter_rows(&f, &json!("rows")).is_err());
        let many = Value::Array(vec![json!({}); MAX_ROWS + 1]);
        assert!(filter_rows(&f, &many).is_err());
        assert_eq!(filter_rows(&f, &Value::Array(vec![json!({}); MAX_ROWS])).unwrap().len(), MAX_ROWS);
    }

    #[test]
    fn a_provider_can_only_publish_what_it_declares() {
        let (provider, _) = manifests();
        let core = core_with("pub");
        let rows = json!([{"name":"Ali","company":"Acme","email":"a@acme.my","phone":"nope"}]);
        assert!(publish(&core, &provider, "other", &rows).is_err());
        assert_eq!(publish(&core, &provider, "people", &rows).unwrap(), 1);
        let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(share_file(&core.root, "contacts", "people")).unwrap()).unwrap();
        assert_eq!(on_disk, json!([{"name":"Ali","company":"Acme","email":"a@acme.my"}]));
        let _ = std::fs::remove_dir_all(&core.root);
    }

    #[test]
    fn reading_needs_uses_and_approval_and_a_provider_that_is_on() {
        let (provider, consumer) = manifests();
        let core = core_with("get");
        publish(&core, &provider, "people", &json!([{"name":"Ali","company":"Acme","email":"a@acme.my"}])).unwrap();
        // not approved yet
        assert_eq!(get(&core, &consumer, "contacts/people").unwrap_err().code, "permission-denied");
        // a module that never listed it can't read it, approved or not
        let nosy: Manifest = serde_json::from_str(r#"{"id":"nosy","name":"N","version":"0.1.0","api":1}"#).unwrap();
        crate::state::lock(&core.settings).approvals.insert("nosy".into(), Approval { version: "0.1.0".into(), permissions: vec!["uses:contacts/people".into()] });
        assert_eq!(get(&core, &nosy, "contacts/people").unwrap_err().code, "permission-denied");
        // approved but the provider isn't installed: an empty list, not an error
        crate::state::lock(&core.settings).approvals.insert("templates".into(), Approval { version: "0.1.0".into(), permissions: vec!["uses:contacts/people".into()] });
        assert_eq!(get(&core, &consumer, "contacts/people").unwrap(), json!([]));
        // approval for a different share doesn't carry over
        crate::state::lock(&core.settings).approvals.insert("templates".into(), Approval { version: "0.1.0".into(), permissions: vec!["uses:contacts/other".into()] });
        assert_eq!(get(&core, &consumer, "contacts/people").unwrap_err().code, "permission-denied");
        assert!(get(&core, &consumer, "../x").is_err());
        let _ = std::fs::remove_dir_all(&core.root);
    }
}
