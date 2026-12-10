//! Vorbild: markdown-it 14.3.2 lib/common/utils.mjs, lib/common/html_re.mjs, lib/common/html_blocks.mjs
//! (Abhaengigkeit von src/modules/renderer.js). Hilfsfunktionen des Parsers.
//!
//! Positionen sind Byte-Offsets in UTF-8. Wo JS `charCodeAt` mit ASCII-Zeichen vergleicht,
//! ist das gleichwertig; wo JS ein ganzes Zeichen betrachtet, wird hier dekodiert.

use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// `charCodeAt` fuer ASCII-Vergleiche: Byte an `pos`, ausserhalb `u32::MAX` (JS: NaN).
#[inline]
pub fn byte_at(s: &str, pos: usize) -> u32 {
    s.as_bytes().get(pos).map_or(u32::MAX, |b| u32::from(*b))
}

/// Zeichen ab Byte-Position `pos` (falls dort ein Zeichen beginnt).
pub fn char_at(s: &str, pos: usize) -> Option<char> {
    s.get(pos..).and_then(|t| t.chars().next())
}

/// Laenge des Zeichens ab `pos` in Bytes (mindestens 1).
pub fn char_len_at(s: &str, pos: usize) -> usize {
    char_at(s, pos).map_or(1, char::len_utf8)
}

/// Zeichen direkt vor Byte-Position `pos`.
pub fn char_before(s: &str, pos: usize) -> Option<char> {
    s.get(..pos).and_then(|t| t.chars().next_back())
}

/// Sicheres Teilstueck (Grenzen werden auf die Laenge begrenzt, wie JS `slice`).
pub fn slice(s: &str, start: usize, end: usize) -> &str {
    let end = end.min(s.len());
    let start = start.min(end);
    s.get(start..end).unwrap_or("")
}

/// JS-Whitespace (`\s`)
pub use crate::stats::is_js_space;
/// JS `String.prototype.trim`
pub use crate::stats::js_trim;

/// `isSpace`: Tab oder Leerzeichen
#[inline]
pub fn is_space(code: u32) -> bool {
    code == 0x09 || code == 0x20
}

/// `isWhiteSpace` (Unicode-Zeichen)
pub fn is_white_space(code: u32) -> bool {
    if (0x2000..=0x200A).contains(&code) {
        return true;
    }
    matches!(code, 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20 | 0xA0 | 0x1680 | 0x202F | 0x205F | 0x3000)
}

/// `isPunctChar`/`isPunctCharCode`: Unicode-Kategorie P oder S (uc.micro P, S)
pub fn is_punct_char(c: char) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[\p{P}\p{S}]$").expect("regex"));
    let mut buf = [0u8; 4];
    re.is_match(c.encode_utf8(&mut buf))
}

/// `isMdAsciiPunct`
pub fn is_md_ascii_punct(ch: u32) -> bool {
    matches!(ch, 0x21..=0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E)
}

/// `isValidEntityCode`
pub fn is_valid_entity_code(c: u32) -> bool {
    if (0xD800..=0xDFFF).contains(&c) {
        return false;
    }
    if (0xFDD0..=0xFDEF).contains(&c) {
        return false;
    }
    if (c & 0xFFFF) == 0xFFFF || (c & 0xFFFF) == 0xFFFE {
        return false;
    }
    if c <= 0x08 {
        return false;
    }
    if c == 0x0B {
        return false;
    }
    if (0x0E..=0x1F).contains(&c) {
        return false;
    }
    if (0x7F..=0x9F).contains(&c) {
        return false;
    }
    if c > 0x10FFFF {
        return false;
    }
    true
}

/// `fromCodePoint`
pub fn from_code_point(c: u32) -> String {
    char::from_u32(c).map_or_else(|| "\u{FFFD}".to_string(), |ch| ch.to_string())
}

// ---------------------------------------------------------------- Entities

fn entity_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| entities::ENTITIES.iter().map(|e| (e.entity, e.characters)).collect())
}

/// entities `decodeHTMLStrict` fuer genau ein `&name;` (sonst unveraendert).
pub fn decode_html_strict(entity: &str) -> String {
    if entity.ends_with(';') {
        if let Some(c) = entity_map().get(entity) {
            return (*c).to_string();
        }
    }
    entity.to_string()
}

/// entities `decodeHTML` (Legacy-Modus) fuer eine Zeichenfolge der Form `&name;`:
/// ein bekannter Name mit `;`, sonst das laengste Legacy-Praefix ohne `;`.
pub fn decode_html_legacy(entity: &str) -> String {
    if let Some(c) = entity_map().get(entity) {
        return (*c).to_string();
    }
    // Legacy-Entitaeten ohne Semikolon (z. B. "&amp" in "&ampx;")
    let body = &entity[1..];
    let mut best: Option<(usize, &str)> = None;
    for end in 1..=body.len() {
        if !body.is_char_boundary(end) {
            continue;
        }
        let cand = &entity[..end + 1];
        if let Some(c) = entity_map().get(cand) {
            best = Some((end + 1, c));
        }
    }
    if let Some((n, c)) = best {
        return format!("{c}{}", &entity[n..]);
    }
    entity.to_string()
}

fn is_unescapable(c: u8) -> bool {
    // !"#$%&'()*+,\-./:;<=>?@[\\\]^_`{|}~
    matches!(c, b'!'..=b'/' | b':'..=b'@' | b'['..=b'`' | b'{'..=b'~')
}

/// `replaceEntityPattern(match, name)`
fn replace_entity_pattern(m: &str, name: &str) -> String {
    let nb = name.as_bytes();
    if nb.first() == Some(&b'#') {
        // ^#((?:x[a-f0-9]{1,8}|[0-9]{1,8}))$  (i)
        let rest = &name[1..];
        let (hex, digits) = if rest.len() > 1 && (rest.as_bytes()[0] | 0x20) == b'x' {
            (true, &rest[1..])
        } else {
            (false, rest)
        };
        let ok = !digits.is_empty()
            && digits.len() <= 8
            && digits.bytes().all(|b| if hex { b.is_ascii_hexdigit() } else { b.is_ascii_digit() });
        if ok {
            let code = if hex { u32::from_str_radix(digits, 16) } else { digits.parse::<u32>() }.unwrap_or(u32::MAX);
            if is_valid_entity_code(code) {
                return from_code_point(code);
            }
            return m.to_string();
        }
    }
    let decoded = decode_html_legacy(m);
    if decoded != m {
        return decoded;
    }
    m.to_string()
}

/// `unescapeMd`
#[allow(dead_code)]
pub fn unescape_md(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() && is_unescapable(b[i + 1]) {
            out.push(b[i + 1] as char);
            i += 2;
            continue;
        }
        let l = char_len_at(s, i);
        out.push_str(&s[i..i + l]);
        i += l;
    }
    out
}

/// `unescapeAll`: Backslash-Escapes und Entitaeten aufloesen.
pub fn unescape_all(s: &str) -> String {
    if !s.contains('\\') && !s.contains('&') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() && is_unescapable(b[i + 1]) {
            out.push(b[i + 1] as char);
            i += 2;
            continue;
        }
        if b[i] == b'&' {
            // &([a-z#][a-z0-9]{1,31});  (gi)
            let mut j = i + 1;
            if j < b.len() && (b[j].is_ascii_alphabetic() || b[j] == b'#') {
                j += 1;
                let start_rest = j;
                while j < b.len() && b[j].is_ascii_alphanumeric() && j - start_rest < 31 {
                    j += 1;
                }
                if j - start_rest >= 1 && j < b.len() && b[j] == b';' {
                    let m = &s[i..=j];
                    let name = &s[i + 1..j];
                    out.push_str(&replace_entity_pattern(m, name));
                    i = j + 1;
                    continue;
                }
            }
        }
        let l = char_len_at(s, i);
        out.push_str(&s[i..i + l]);
        i += l;
    }
    out
}

/// `escapeHtml`
pub fn escape_html(s: &str) -> String {
    if !s.bytes().any(|c| matches!(c, b'&' | b'<' | b'>' | b'"')) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `normalizeReference`: Verweisnamen vergleichbar machen.
pub fn normalize_reference(s: &str) -> String {
    let t = js_trim(s);
    let mut out = String::with_capacity(t.len());
    let mut in_ws = false;
    for c in t.chars() {
        if is_js_space(c) {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out.to_lowercase().to_uppercase()
}

fn is_ascii_trimmable(c: u8) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0a | 0x0d)
}

/// `asciiTrim`
pub fn ascii_trim(s: &str) -> &str {
    let b = s.as_bytes();
    let mut start = 0;
    while start < b.len() && is_ascii_trimmable(b[start]) {
        start += 1;
    }
    let mut end = b.len();
    while end > start && is_ascii_trimmable(b[end - 1]) {
        end -= 1;
    }
    &s[start..end]
}

// ---------------------------------------------------------------- HTML-Regex

/// JS `\s` als Zeichenklassen-Inhalt fuer die Regex-Bibliothek
pub const JS_WS_CLASS: &str =
    r"\t\n\x0B\x0C\r \xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

fn html_parts() -> (String, String) {
    let ws = format!("[{JS_WS_CLASS}]");
    let attr_name = "[a-zA-Z_:][a-zA-Z0-9:._-]*";
    let unquoted = "[^\"'=<>`\\x00-\\x20]+";
    let single_quoted = "'[^']*'";
    let double_quoted = "\"[^\"]*\"";
    let attr_value = format!("(?:{unquoted}|{single_quoted}|{double_quoted})");
    let attribute = format!("(?:{ws}+{attr_name}(?:{ws}*={ws}*{attr_value})?)");
    let open_tag = format!("<[A-Za-z][A-Za-z0-9\\-]*{attribute}*{ws}*/?>");
    let close_tag = format!("</[A-Za-z][A-Za-z0-9\\-]*{ws}*>");
    (open_tag, close_tag)
}

/// `HTML_TAG_RE`
pub fn html_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let (open_tag, close_tag) = html_parts();
        let comment = "<!---?>|<!--(?:[^-]|-[^-]|--[^>])*-->";
        let processing = "<[?][\\s\\S]*?[?]>";
        let declaration = "<![A-Za-z][^>]*>";
        let cdata = "<!\\[CDATA\\[[\\s\\S]*?\\]\\]>";
        Regex::new(&format!("^(?:{open_tag}|{close_tag}|{comment}|{processing}|{declaration}|{cdata})"))
            .expect("HTML_TAG_RE")
    })
}

/// `HTML_OPEN_CLOSE_TAG_RE` + `\s*$`
pub fn html_open_close_tag_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let (open_tag, close_tag) = html_parts();
        Regex::new(&format!("^(?:{open_tag}|{close_tag})[{JS_WS_CLASS}]*$")).expect("HTML_OPEN_CLOSE_TAG_RE")
    })
}

/// lib/common/html_blocks.mjs
pub const BLOCK_NAMES: &[&str] = &[
    "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col",
    "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt", "fieldset", "figcaption", "figure",
    "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hr",
    "html", "iframe", "legend", "li", "link", "main", "menu", "menuitem", "nav", "noframes", "ol",
    "optgroup", "option", "p", "param", "search", "section", "summary", "table", "tbody", "td", "tfoot",
    "th", "thead", "title", "tr", "track", "ul",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_und_entitaeten() {
        assert_eq!(unescape_all("a\\*b"), "a*b");
        assert_eq!(unescape_all("&amp;&#65;&#x42;&copy;"), "&AB\u{a9}");
        assert_eq!(unescape_all("&ampx;"), "&x;");
        assert_eq!(unescape_all("&nosuch;"), "&nosuch;");
        assert_eq!(escape_html("<a href=\"x\">&</a>"), "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;");
        assert_eq!(normalize_reference("  Foo \n bar "), "FOO BAR");
        assert!(html_tag_re().is_match("<a href=\"x\">"));
        assert!(html_tag_re().is_match("<!-- c -->"));
    }
}
