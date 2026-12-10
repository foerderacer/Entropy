//! Vorbild: src/modules/outline-numbering.js (reine Logik: Nummerierungs-Schemata, Tastenbehandlung)
//! Test-Vorbild: test/outline-numbering.test.js
//!
//! Positionen (`line_from`, `head`, Ergebnis-`from`/`to`/`anchor`) sind wie in CodeMirror
//! UTF-16-Einheiten.
use crate::wizard_text::{is_js_ws, utf16_len};

#[derive(Clone, Debug, PartialEq)]
pub struct NumericPrefix {
    pub indent: String,
    pub prefix: String,
}

/// `detectNumericPrefix(line)`: `/^(\s*)((?:\d+\.)+)\s/`
pub fn detect_numeric_prefix(line: &str) -> Option<NumericPrefix> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() && is_js_ws(chars[i]) {
        i += 1;
    }
    let indent_end = i;
    let mut groups_end = i;
    loop {
        let mut j = groups_end;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
        if j > groups_end && chars.get(j) == Some(&'.') {
            groups_end = j + 1;
        } else {
            break;
        }
    }
    if groups_end == indent_end {
        return None;
    }
    if !chars.get(groups_end).map(|c| is_js_ws(*c)).unwrap_or(false) {
        return None;
    }
    Some(NumericPrefix {
        indent: chars[..indent_end].iter().collect(),
        prefix: chars[indent_end..groups_end].iter().collect(),
    })
}

fn number_string(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        0.0
    } else {
        t.parse::<f64>().unwrap_or(f64::NAN)
    }
}

fn fmt_number(n: f64) -> String {
    if n.is_nan() {
        "NaN".to_string()
    } else {
        format!("{}", n)
    }
}

fn strip_trailing_dot(prefix: &str) -> &str {
    prefix.strip_suffix('.').unwrap_or(prefix)
}

/// `incrementNumericPrefix(prefix)`
pub fn increment_numeric_prefix(prefix: &str) -> String {
    let clean = strip_trailing_dot(prefix);
    let mut parts: Vec<String> = clean.split('.').map(|s| s.to_string()).collect();
    let last = parts.len() - 1;
    parts[last] = fmt_number(number_string(&parts[last]) + 1.0);
    format!("{}.", parts.join("."))
}

/// `deepenNumericPrefix(prefix)`
pub fn deepen_numeric_prefix(prefix: &str) -> String {
    format!("{prefix}1.")
}

/// `shallowNumericPrefix(prefix)`: None bei einfacher Nummerierung.
pub fn shallow_numeric_prefix(prefix: &str) -> Option<String> {
    let clean = strip_trailing_dot(prefix);
    let mut parts: Vec<&str> = clean.split('.').collect();
    if parts.len() <= 1 {
        return None;
    }
    parts.pop();
    Some(format!("{}.", parts.join(".")))
}

/// `buildNumericLinePrefix(prefix)`
pub fn build_numeric_line_prefix(prefix: &str) -> String {
    format!("{prefix} ")
}

const ROMAN_UPPER: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
const ALPHA_LOWER: &str = "abcdefghijklmnopqrstuvwxyz";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedType {
    Numeric,
    Alpha,
    Roman,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixedPrefix {
    pub indent: String,
    pub prefix: String,
    pub kind: MixedType,
}

/// `detectMixedPrefix(line)`
pub fn detect_mixed_prefix(line: &str) -> Option<MixedPrefix> {
    let chars: Vec<char> = line.chars().collect();
    let mut ws = 0;
    while ws < chars.len() && is_js_ws(chars[ws]) {
        ws += 1;
    }
    let indent: String = chars[..ws].iter().collect();
    let followed_by_ws = |i: usize| chars.get(i).map(|c| is_js_ws(*c)).unwrap_or(false);

    // m1: ^(\s*)(\d+)\.\s
    let mut j = ws;
    while j < chars.len() && chars[j].is_ascii_digit() {
        j += 1;
    }
    if j > ws && chars.get(j) == Some(&'.') && followed_by_ws(j + 1) {
        let digits: String = chars[ws..j].iter().collect();
        return Some(MixedPrefix { indent, prefix: format!("{digits}."), kind: MixedType::Numeric });
    }
    // m2: ^(\s+)([a-z])\)\s
    if ws >= 1 {
        if let Some(c) = chars.get(ws) {
            if c.is_ascii_lowercase() && chars.get(ws + 1) == Some(&')') && followed_by_ws(ws + 2) {
                return Some(MixedPrefix { indent, prefix: format!("{c})"), kind: MixedType::Alpha });
            }
        }
    }
    // m3: ^(\s{4,})(i{1,3}|iv|vi{0,3}|ix)\.\s  (ohne Beachtung der Gross-/Kleinschreibung)
    if ws >= 4 {
        let mut k = ws;
        while k < chars.len() && chars[k].is_ascii_alphabetic() {
            k += 1;
        }
        let word: String = chars[ws..k].iter().collect::<String>().to_ascii_lowercase();
        let valid = matches!(word.as_str(), "i" | "ii" | "iii" | "iv" | "v" | "vi" | "vii" | "viii" | "ix");
        if valid && chars.get(k) == Some(&'.') && followed_by_ws(k + 1) {
            return Some(MixedPrefix { indent, prefix: format!("{word}."), kind: MixedType::Roman });
        }
    }
    None
}

/// `incrementMixedPrefix(prefix, type)`
pub fn increment_mixed_prefix(prefix: &str, kind: MixedType) -> String {
    match kind {
        MixedType::Numeric => {
            // parseInt(prefix, 10)
            let digits: String = prefix.chars().take_while(|c| c.is_ascii_digit()).collect();
            let n = digits.parse::<f64>().unwrap_or(f64::NAN);
            format!("{}.", fmt_number(n + 1.0))
        }
        MixedType::Alpha => {
            let ch = prefix.chars().next().unwrap_or(' ');
            let letters: Vec<char> = ALPHA_LOWER.chars().collect();
            let next = match letters.iter().position(|c| *c == ch) {
                Some(idx) if idx < letters.len() - 1 => letters[idx + 1],
                _ => ch,
            };
            format!("{next})")
        }
        MixedType::Roman => {
            let val = prefix.replacen('.', "", 1).to_lowercase();
            let lower: Vec<String> = ROMAN_UPPER.iter().map(|r| r.to_lowercase()).collect();
            let next = match lower.iter().position(|r| *r == val) {
                Some(idx) if idx < ROMAN_UPPER.len() - 1 => lower[idx + 1].clone(),
                _ => val,
            };
            format!("{next}.")
        }
    }
}

/// Ergebnis einer Tastenbehandlung: Text ersetzen und Cursor setzen
/// (`view.dispatch({ changes: { from, to, insert }, selection: { anchor } })`), alles in UTF-16.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineEdit {
    pub from: usize,
    pub to: usize,
    pub insert: String,
    pub anchor: usize,
}

/// Teil von `handleEditorKeydown`: liefert Some(edit), wenn die Taste behandelt wird
/// (dann `preventDefault` + `stopPropagation`). `active` = Nummerierung an und Schema != "none".
#[allow(clippy::too_many_arguments)]
pub fn outline_key_edit(
    key: &str,
    shift: bool,
    ctrl: bool,
    meta: bool,
    schema: &str,
    line_from: usize,
    line_to: usize,
    line_text: &str,
    head: usize,
) -> Option<OutlineEdit> {
    if schema != "numeric" {
        return None;
    }
    let parsed = detect_numeric_prefix(line_text)?;
    let indent_len = parsed.indent.chars().count();
    let prefix_len = parsed.prefix.chars().count();
    let rest: String = line_text.chars().skip(indent_len + prefix_len + 1).collect();
    let indent_u = utf16_len(&parsed.indent);

    if key == "Enter" && !shift && !ctrl && !meta {
        if head == line_to {
            let next_prefix = build_numeric_line_prefix(&increment_numeric_prefix(&parsed.prefix));
            return Some(OutlineEdit {
                from: head,
                to: head,
                insert: format!("\n{}{}", parsed.indent, next_prefix),
                anchor: head + 1 + indent_u + utf16_len(&next_prefix),
            });
        }
        return None;
    }

    if key == "Tab" && !shift && !ctrl && !meta {
        let deeper = deepen_numeric_prefix(&parsed.prefix);
        let full_new = format!("{}  {}{}", parsed.indent, build_numeric_line_prefix(&deeper), rest);
        return Some(OutlineEdit { from: line_from, to: line_to, anchor: line_from + utf16_len(&full_new), insert: full_new });
    }

    if key == "Tab" && shift && !ctrl && !meta {
        let shallower = shallow_numeric_prefix(&parsed.prefix)?;
        let new_indent: String = parsed.indent.chars().take(indent_len.saturating_sub(2)).collect();
        let full_new = format!("{}{}{}", new_indent, build_numeric_line_prefix(&shallower), rest);
        return Some(OutlineEdit { from: line_from, to: line_to, anchor: line_from + utf16_len(&full_new), insert: full_new });
    }

    if key == "Backspace" && !shift && !ctrl && !meta && (head == line_from || head == line_from + indent_u) {
        return Some(OutlineEdit {
            from: line_from,
            to: line_to,
            insert: format!("{}{}", parsed.indent, rest),
            anchor: line_from + indent_u,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // detectNumericPrefix
    #[test]
    fn erkennt_einfach() {
        let r = detect_numeric_prefix("1. Erster Punkt").unwrap();
        assert_eq!(r.prefix, "1.");
        assert_eq!(r.indent, "");
    }
    #[test]
    fn erkennt_verschachtelt() {
        assert_eq!(detect_numeric_prefix("1.2. Unterpunkt").unwrap().prefix, "1.2.");
    }
    #[test]
    fn erkennt_eingerueckt() {
        let r = detect_numeric_prefix("  1.1. Eingerueckt").unwrap();
        assert_eq!(r.indent, "  ");
        assert_eq!(r.prefix, "1.1.");
    }
    #[test]
    fn kein_prefix_normaler_text() {
        assert!(detect_numeric_prefix("Kein Prefix").is_none());
    }
    #[test]
    fn kein_prefix_aufzaehlung() {
        assert!(detect_numeric_prefix("- Listenpunkt").is_none());
    }
    #[test]
    fn kein_prefix_ueberschrift() {
        assert!(detect_numeric_prefix("# Ueberschrift").is_none());
    }

    // incrementNumericPrefix
    #[test]
    fn inkrement_einfach() {
        assert_eq!(increment_numeric_prefix("1."), "2.");
    }
    #[test]
    fn inkrement_letzte_zahl() {
        assert_eq!(increment_numeric_prefix("1.2."), "1.3.");
    }
    #[test]
    fn inkrement_dreifach() {
        assert_eq!(increment_numeric_prefix("2.3.1."), "2.3.2.");
    }
    #[test]
    fn inkrement_neun_auf_zehn() {
        assert_eq!(increment_numeric_prefix("1.9."), "1.10.");
    }

    // deepen / shallow
    #[test]
    fn tiefer() {
        assert_eq!(deepen_numeric_prefix("1."), "1.1.");
        assert_eq!(deepen_numeric_prefix("2.3."), "2.3.1.");
    }
    #[test]
    fn flacher() {
        assert_eq!(shallow_numeric_prefix("1.1.").as_deref(), Some("1."));
        assert_eq!(shallow_numeric_prefix("2.3.4.").as_deref(), Some("2.3."));
        assert_eq!(shallow_numeric_prefix("1."), None);
    }

    #[test]
    fn zeilenprefix() {
        assert_eq!(build_numeric_line_prefix("1."), "1. ");
        assert_eq!(build_numeric_line_prefix("1.2."), "1.2. ");
    }

    // detectMixedPrefix
    #[test]
    fn gemischt_numerisch() {
        assert_eq!(detect_mixed_prefix("1. Punkt").unwrap().kind, MixedType::Numeric);
    }
    #[test]
    fn gemischt_alpha() {
        assert_eq!(detect_mixed_prefix("  a) Unterpunkt").unwrap().kind, MixedType::Alpha);
    }
    #[test]
    fn gemischt_normaler_text() {
        assert!(detect_mixed_prefix("Normaler Text").is_none());
    }
    #[test]
    fn gemischt_roemisch() {
        let r = detect_mixed_prefix("    IV. Punkt").unwrap();
        assert_eq!(r.kind, MixedType::Roman);
        assert_eq!(r.prefix, "iv.");
        assert!(detect_mixed_prefix("    xi. Punkt").is_none());
    }

    // incrementMixedPrefix
    #[test]
    fn gemischt_inkrement_numerisch() {
        assert_eq!(increment_mixed_prefix("2.", MixedType::Numeric), "3.");
    }
    #[test]
    fn gemischt_inkrement_alpha() {
        assert_eq!(increment_mixed_prefix("a)", MixedType::Alpha), "b)");
        assert_eq!(increment_mixed_prefix("z)", MixedType::Alpha), "z)");
    }
    #[test]
    fn gemischt_inkrement_roemisch() {
        assert_eq!(increment_mixed_prefix("i.", MixedType::Roman), "ii.");
        assert_eq!(increment_mixed_prefix("x.", MixedType::Roman), "x.");
    }

    // Tastenbehandlung
    #[test]
    fn taste_enter_am_zeilenende() {
        let e = outline_key_edit("Enter", false, false, false, "numeric", 10, 22, "1.2. Unterpunkt", 22).unwrap();
        assert_eq!(e.insert, "\n1.3. ");
        assert_eq!((e.from, e.to, e.anchor), (22, 22, 22 + 1 + 5));
        // nicht am Zeilenende: normal weiter
        assert!(outline_key_edit("Enter", false, false, false, "numeric", 10, 22, "1.2. Unterpunkt", 15).is_none());
    }
    #[test]
    fn taste_tab_und_shift_tab() {
        let e = outline_key_edit("Tab", false, false, false, "numeric", 0, 8, "1. Punkt", 3).unwrap();
        assert_eq!(e.insert, "  1.1. Punkt");
        assert_eq!(e.anchor, 12);
        let e = outline_key_edit("Tab", true, false, false, "numeric", 0, 12, "  1.1. Punkt", 3).unwrap();
        assert_eq!(e.insert, "1. Punkt");
        assert!(outline_key_edit("Tab", true, false, false, "numeric", 0, 8, "1. Punkt", 3).is_none());
    }
    #[test]
    fn taste_backspace_entfernt_prefix() {
        let e = outline_key_edit("Backspace", false, false, false, "numeric", 5, 17, "  1.1. Punkt", 7).unwrap();
        assert_eq!(e.insert, "  Punkt");
        assert_eq!(e.anchor, 7);
        assert!(outline_key_edit("Backspace", false, false, false, "numeric", 5, 17, "  1.1. Punkt", 12).is_none());
    }
    #[test]
    fn taste_anderes_schema_unbehandelt() {
        assert!(outline_key_edit("Enter", false, false, false, "mixed", 0, 8, "1. Punkt", 8).is_none());
    }
}
