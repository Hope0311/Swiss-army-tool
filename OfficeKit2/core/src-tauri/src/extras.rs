//! Two small additions to the module API: formatted text on the clipboard (`ok.clipboard.writeHtml`) and starting an
//! email (`ok.os.email`). Both are checked here before anything touches Windows.

pub const MAX_HTML_BYTES: usize = 1024 * 1024;

// ---------------------------------------------------------------- HTML for the clipboard

const DROP_WITH_CONTENT: [&str; 8] = ["script", "style", "iframe", "object", "embed", "noscript", "template", "applet"];
const DROP_TAG: [&str; 9] = ["link", "meta", "base", "form", "input", "button", "textarea", "select", "frame"];

/// Decode the few HTML entities that are used to hide "javascript:" ("&#106;avascript:", "java&Tab;script:").
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "Tab" => Some('\t'),
            "NewLine" => Some('\n'),
            "colon" => Some(':'),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn unsafe_url(v: &str, attr: &str) -> bool {
    let norm: String = decode_entities(v).chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    if norm.starts_with("javascript:") || norm.starts_with("vbscript:") || norm.starts_with("livescript:") {
        return true;
    }
    // a data: address may carry a picture, never a page or a script
    norm.starts_with("data:") && !(attr == "src" && norm.starts_with("data:image/") && !norm.starts_with("data:image/svg"))
}

fn unsafe_style(v: &str) -> bool {
    let n = decode_entities(v).to_ascii_lowercase();
    ["expression", "javascript:", "vbscript:", "behavior", "-moz-binding", "@import"].iter().any(|b| n.contains(b))
}

fn esc_attr(v: &str) -> String {
    v.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// End of the tag that starts at `start` (the index of `<`), respecting quotes. None when it never closes.
fn tag_end(s: &str, start: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = start + 1;
    let mut q: Option<u8> = None;
    while i < b.len() {
        match (q, b[i]) {
            (Some(c), x) if x == c => q = None,
            (None, b'"') | (None, b'\'') => q = Some(b[i]),
            (None, b'>') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn clean_attrs(raw: &str) -> String {
    let b: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut out = String::new();
    while i < b.len() {
        while i < b.len() && (b[i].is_whitespace() || b[i] == '/') {
            i += 1;
        }
        let ns = i;
        while i < b.len() && !b[i].is_whitespace() && b[i] != '=' && b[i] != '/' {
            i += 1;
        }
        let name: String = b[ns..i].iter().collect::<String>().to_ascii_lowercase();
        if name.is_empty() {
            i += 1;
            continue;
        }
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        let mut val: Option<String> = None;
        if i < b.len() && b[i] == '=' {
            i += 1;
            while i < b.len() && b[i].is_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == '"' || b[i] == '\'') {
                let q = b[i];
                i += 1;
                let vs = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                val = Some(b[vs..i.min(b.len())].iter().collect());
                i += 1;
            } else {
                let vs = i;
                while i < b.len() && !b[i].is_whitespace() {
                    i += 1;
                }
                val = Some(b[vs..i].iter().collect());
            }
        }
        let valid_name = name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b':');
        if !valid_name || name.starts_with("on") || ["srcdoc", "formaction", "ping", "xlink:href"].contains(&name.as_str()) {
            continue;
        }
        if let Some(v) = &val {
            if ["href", "src", "action", "data", "background", "poster"].contains(&name.as_str()) && unsafe_url(v, &name) {
                continue;
            }
            if name == "style" && unsafe_style(v) {
                continue;
            }
        }
        out.push(' ');
        out.push_str(&name);
        if let Some(v) = val {
            out.push_str(&format!("=\"{}\"", esc_attr(&v)));
        }
    }
    out
}

/// Remove everything that could run or load something from HTML that is about to go on the clipboard: script-like
/// elements and their content, event-handler attributes (`onclick=…`), `javascript:` addresses, `<form>`-ish elements.
/// Formatting (bold, lists, tables, links, colours) is kept. The result is rebuilt tag by tag, with quoted attributes.
pub fn sanitize_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let Some(rel) = input[i..].find('<') else {
            out.push_str(&input[i..]);
            break;
        };
        out.push_str(&input[i..i + rel]);
        let start = i + rel;
        if input[start..].starts_with("<!--") {
            i = input[start..].find("-->").map(|e| start + e + 3).unwrap_or(input.len());
            continue;
        }
        // a "<" that doesn't start a tag ("1 < 2") is just text
        if !matches!(input[start + 1..].chars().next(), Some(c) if c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?') {
            out.push_str("&lt;");
            i = start + 1;
            continue;
        }
        let Some(end) = tag_end(input, start) else {
            out.push_str("&lt;");
            i = start + 1;
            continue;
        };
        let inner = &input[start + 1..end];
        let closing = inner.starts_with('/');
        let body = inner.trim_start_matches('/');
        let name_len = body.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(body.len());
        let name = body[..name_len].to_ascii_lowercase();
        i = end + 1;
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b':') {
            // "<!DOCTYPE>", "<?xml?>", "< b" and the like: not kept
            continue;
        }
        if DROP_WITH_CONTENT.contains(&name.as_str()) {
            if !closing && !inner.ends_with('/') {
                let lower = input[i..].to_ascii_lowercase();
                i = match lower.find(&format!("</{name}")) {
                    Some(p) => input[i + p..].find('>').map(|e| i + p + e + 1).unwrap_or(input.len()),
                    None => input.len(),
                };
            }
            continue;
        }
        if DROP_TAG.contains(&name.as_str()) {
            continue;
        }
        if closing {
            out.push_str(&format!("</{name}>"));
        } else {
            let attrs = clean_attrs(&body[name_len..]);
            let selfclose = inner.trim_end().ends_with('/');
            out.push_str(&format!("<{name}{attrs}{}>", if selfclose { " /" } else { "" }));
        }
    }
    out
}

// ---------------------------------------------------------------- starting an email

/// One plain email address and nothing else: no names, lists, comments, quotes, `%`, `?`, spaces or line breaks.
pub fn email_ok(a: &str) -> bool {
    if a.len() > 254 || a.matches('@').count() != 1 {
        return false;
    }
    let (local, domain) = a.split_once('@').unwrap_or(("", ""));
    if local.is_empty() || local.len() > 64 || local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b)) {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let tld = labels[labels.len() - 1];
    labels.iter().all(|l| (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        && tld.len() >= 2
        && tld.bytes().all(|b| b.is_ascii_alphabetic())
}

fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// The `mailto:` link for an address and an optional subject (cut to 200 characters, line breaks removed, fully encoded).
pub fn mailto_url(address: &str, subject: Option<&str>) -> Result<String, String> {
    if !email_ok(address) {
        return Err("That isn't a single, plain email address.".into());
    }
    let mut url = format!("mailto:{address}");
    if let Some(s) = subject {
        let s = crate::sched::clean_text(s, 200, false);
        if !s.is_empty() {
            url.push_str(&format!("?subject={}", pct(&s)));
        }
    }
    Ok(url)
}

/// Hand a `mailto:` link to Windows (no shell is involved; the link only contains characters checked above).
pub fn open_mailto(url: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !url.starts_with("mailto:") || url.bytes().any(|b| b < 0x21 || b > 0x7e || b == b'"' || b == b'<' || b == b'>' || b == b'^' || b == b'&' || b == b'|') {
        return Err("That email link isn't allowed.".into());
    }
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't open your email app: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_handlers_and_javascript_links_are_removed_formatting_stays() {
        let html = r#"<div style="font-family:Calibri"><b>Hello</b> <a href="https://x.my/a?b=1&c=2" onclick="steal()">link</a><script>alert(1)</script><img src=x onerror=alert(2)><a href="javascript:alert(3)">x</a></div>"#;
        let out = sanitize_html(html);
        assert!(!out.contains("script") && !out.contains("alert") && !out.contains("onclick") && !out.contains("onerror") && !out.contains("javascript"), "{out}");
        assert!(out.contains("<b>Hello</b>") && out.contains(r#"href="https://x.my/a?b=1&amp;c=2""#) && out.contains(r#"style="font-family:Calibri""#), "{out}");
    }

    #[test]
    fn disguised_javascript_addresses_are_caught() {
        for bad in [
            r#"<a href="  JaVaScRiPt:alert(1)">x</a>"#,
            r#"<a href="java&#115;cript:alert(1)">x</a>"#,
            r#"<a href="java&Tab;script&colon;alert(1)">x</a>"#,
            r#"<a href="&#x6A;avascript:alert(1)">x</a>"#,
            "<a href=\"java\nscript:alert(1)\">x</a>",
            r#"<a href='vbscript:msgbox(1)'>x</a>"#,
            r#"<a href=javascript:alert(1)>x</a>"#,
            r#"<img src="data:text/html;base64,PHNjcmlwdD4=">"#,
            r#"<img src="data:image/svg+xml,<svg onload=alert(1)>">"#,
            r#"<p style="background:url(x);behavior:url(x.htc)">x</p>"#,
        ] {
            let out = sanitize_html(bad).to_ascii_lowercase();
            assert!(!out.contains("javascript") && !out.contains("vbscript") && !out.contains("data:") && !out.contains("behavior") && !out.contains("script:"), "{bad} -> {out}");
        }
        assert!(sanitize_html(r#"<img src="data:image/png;base64,AAAA">"#).contains("data:image/png"));
    }

    #[test]
    fn dangerous_elements_go_with_their_content_and_odd_markup_is_safe() {
        assert_eq!(sanitize_html("a<script>x</script>b<style>p{}</style>c<iframe src=x>inside</iframe>d"), "abcd");
        assert_eq!(sanitize_html("a<SCRIPT>never closed"), "a");
        assert_eq!(sanitize_html("1 < 2 and 3 > 2"), "1 &lt; 2 and 3 > 2");
        assert_eq!(sanitize_html("x<!-- <script> -->y"), "xy");
        assert_eq!(sanitize_html("<form action=x><input name=a>text</form>"), "text");
        assert_eq!(sanitize_html("<p onclick=\"a\" onmouseover='b' class=c>t</p>"), "<p class=\"c\">t</p>");
        assert_eq!(sanitize_html("plain text only"), "plain text only");
        // quotes inside values can't break out of the attribute
        let out = sanitize_html(r#"<a title='x" onclick="y'>t</a>"#);
        assert!(!out.contains("onclick=\"y"), "{out}");
    }

    #[test]
    fn email_addresses() {
        for ok in ["ivan@example.com", "a.b+c@sub.domain.my", "x_y-z@a-b.co"] {
            assert!(email_ok(ok), "{ok}");
        }
        for bad in [
            "",
            "plain",
            "a@b",
            "a@b.c",
            "two@a.com,three@b.com",
            "a@b.com;c@d.com",
            "a@b.com\nBcc: x@y.com",
            "a@b.com\r\n",
            "a@b.com?bcc=x@y.com",
            "javascript:alert(1)",
            "mailto:a@b.com",
            "Name <a@b.com>",
            "a b@c.com",
            "a@@b.com",
            "a@b.com%0ABcc:x@y.com",
            ".a@b.com",
            "a..b@c.com",
            "a@-b.com",
            "a@b.com/",
            "\"a\"@b.com",
        ] {
            assert!(!email_ok(bad), "{bad:?}");
        }
        assert!(!email_ok(&format!("{}@b.com", "a".repeat(65))));
    }

    #[test]
    fn mailto_links_are_encoded() {
        assert_eq!(mailto_url("a@b.com", None).unwrap(), "mailto:a@b.com");
        assert_eq!(mailto_url("a@b.com", Some("Hi there & bye")).unwrap(), "mailto:a@b.com?subject=Hi%20there%20%26%20bye");
        let u = mailto_url("a@b.com", Some("x\r\nBcc: evil@x.com&body=hello")).unwrap();
        assert!(!u.contains('\n') && !u.contains('\r') && !u.contains("&body") && u.matches('?').count() == 1, "{u}");
        assert_eq!(mailto_url("a@b.com", Some("   ")).unwrap(), "mailto:a@b.com");
        assert!(mailto_url("a@b.com\nBcc:x@y.com", None).is_err());
        let long = mailto_url("a@b.com", Some(&"é".repeat(500))).unwrap();
        assert!(long.len() < 2000);
        assert!(open_mailto("https://evil.example").is_err());
        assert!(open_mailto("mailto:a@b.com&calc").is_err());
    }
}
