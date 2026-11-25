//! Quick Search: items published by modules plus core and manifest commands, with a fuzzy match.
//! The matching runs in Rust so it stays fast with 20,000 items.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const MAX_ITEMS_PER_MODULE: usize = 5000;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublishedItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub keywords: Option<Vec<String>>,
    /// Open this module pop-up (instead of its main page) when the item is chosen.
    #[serde(default)]
    pub popup: Option<String>,
}

/// One searchable entry, with its text already lower-cased.
#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: &'static str, // "item" for published items; "core" / "command" are built per query
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub hay: String,
    pub popup: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub kind: String,
    pub module: Option<String>,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    /// For a typed command: the text after the prefix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Default)]
pub struct SearchIndex {
    pub published: HashMap<String, Vec<Entry>>,
}

impl SearchIndex {
    pub fn publish(&mut self, module: &str, items: Vec<PublishedItem>) -> Result<usize, String> {
        if items.len() > MAX_ITEMS_PER_MODULE {
            return Err(format!("A module can publish at most {MAX_ITEMS_PER_MODULE} Quick Search items (this one sent {}).", items.len()));
        }
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            if it.id.is_empty() || it.id.len() > 200 || it.title.is_empty() {
                return Err("Every Quick Search item needs an id and a title.".into());
            }
            let title: String = it.title.chars().take(200).collect();
            let subtitle: String = it.subtitle.unwrap_or_default().chars().take(300).collect();
            let mut hay = title.to_lowercase();
            if let Some(k) = &it.keywords {
                for w in k.iter().take(20) {
                    hay.push(' ');
                    hay.push_str(&w.to_lowercase());
                }
            }
            let popup = it.popup.filter(|p| crate::manifest::valid_id(p));
            out.push(Entry { kind: "item", id: it.id, title, subtitle, hay, popup });
        }
        let n = out.len();
        self.published.insert(module.to_string(), out);
        Ok(n)
    }

    pub fn remove(&mut self, module: &str) {
        self.published.remove(module);
    }
}

/// "n buy toner" -> ("n", "buy toner"). A prefix is 1-3 lowercase letters, then a space, then some text.
pub fn parse_typed(q: &str) -> Option<(&str, &str)> {
    let q = q.trim_start();
    let (p, rest) = q.split_once(' ')?;
    let text = rest.trim();
    (crate::manifest::valid_prefix(p) && !text.is_empty()).then_some((p, text))
}

/// Score `hay` against the (lower-case) query; None when it doesn't match. Higher is better.
pub fn score(hay: &str, q: &str) -> Option<i32> {
    if q.is_empty() {
        return Some(0);
    }
    if let Some(pos) = hay.find(q) {
        let word_start = pos == 0 || hay.as_bytes()[pos - 1] == b' ';
        return Some(1000 - pos as i32 + if pos == 0 { 200 } else if word_start { 100 } else { 0 });
    }
    // all words present (in any order)
    if q.contains(' ') && q.split_whitespace().all(|w| hay.contains(w)) {
        return Some(600);
    }
    // subsequence with a penalty for gaps
    let hb = hay.as_bytes();
    let mut i = 0usize;
    let mut s = 300i32;
    let mut last: Option<usize> = None;
    for c in q.bytes() {
        let mut found = None;
        while i < hb.len() {
            if hb[i] == c {
                found = Some(i);
                i += 1;
                break;
            }
            i += 1;
        }
        let at = found?;
        if let Some(l) = last {
            s -= (at - l - 1).min(10) as i32;
        } else {
            s -= at.min(20) as i32;
        }
        last = Some(at);
    }
    Some(s)
}

/// Rank candidate entries and return the best `limit`.
pub fn rank<'a>(entries: impl Iterator<Item = (&'a Entry, Option<&'a str>)>, query: &str, limit: usize) -> Vec<(i32, &'a Entry, Option<&'a str>)> {
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(i32, &Entry, Option<&str>)> = entries.filter_map(|(e, m)| score(&e.hay, &q).map(|s| (s, e, m))).collect();
    if scored.len() > limit {
        scored.select_nth_unstable_by(limit, |a, b| b.0.cmp(&a.0));
        scored.truncate(limit);
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    scored
}

pub fn make_entry(kind: &'static str, id: &str, title: &str, subtitle: &str) -> Entry {
    Entry { kind, id: id.to_string(), title: title.to_string(), subtitle: subtitle.to_string(), hay: title.to_lowercase(), popup: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_matching_orders_sensibly() {
        assert!(score("sample: say hi", "sam").unwrap() > score("an example sample", "sam").unwrap());
        assert!(score("open settings", "stg").is_some());
        assert!(score("open settings", "xyz").is_none());
        assert!(score("open settings", "settings open").is_some());
        assert_eq!(score("anything", ""), Some(0));
    }

    #[test]
    fn typed_commands_are_recognised() {
        assert_eq!(parse_typed("n buy toner"), Some(("n", "buy toner")));
        assert_eq!(parse_typed("  n   buy  toner  "), Some(("n", "buy  toner")));
        assert_eq!(parse_typed("abc x"), Some(("abc", "x")));
        for no in ["n", "n ", "n   ", "N buy", "abcd x", "n1 x", "buy", "", " "] {
            assert_eq!(parse_typed(no), None, "{no:?}");
        }
    }

    #[test]
    fn publish_limits_and_lowercases() {
        let mut idx = SearchIndex::default();
        let items: Vec<PublishedItem> = (0..5001).map(|i| PublishedItem { id: i.to_string(), title: format!("T{i}"), subtitle: None, keywords: None, popup: None }).collect();
        assert!(idx.publish("m", items).is_err());
        let ok = vec![PublishedItem { id: "1".into(), title: "Hello World".into(), subtitle: None, keywords: Some(vec!["Greeting".into()]), popup: None }];
        assert_eq!(idx.publish("m", ok).unwrap(), 1);
        assert_eq!(idx.published["m"][0].hay, "hello world greeting");
        assert!(idx.publish("m", vec![PublishedItem { id: "".into(), title: "x".into(), subtitle: None, keywords: None, popup: None }]).is_err());
    }

    #[test]
    fn twenty_thousand_items_are_fast() {
        let mut idx = SearchIndex::default();
        for m in 0..4 {
            let items: Vec<PublishedItem> = (0..5000)
                .map(|i| PublishedItem { id: i.to_string(), title: format!("Invoice {i} for customer {m}-{}", i * 7), subtitle: Some("x".into()), keywords: Some(vec!["acme".into()]), popup: None })
                .collect();
            idx.publish(&format!("m{m}"), items).unwrap();
        }
        let all = || idx.published.iter().flat_map(|(m, v)| v.iter().map(move |e| (e, Some(m.as_str()))));
        let t = std::time::Instant::now();
        let mut hits = 0;
        for q in ["inv", "invoice 4", "cust 3", "iv99", "zzzz"] {
            hits += rank(all(), q, 30).len();
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 5.0;
        eprintln!("avg {ms:.2} ms per query over 20,000 items ({hits} hits)");
        assert!(hits > 0);
        assert!(ms < 30.0, "too slow: {ms} ms (debug build)");
    }
}
