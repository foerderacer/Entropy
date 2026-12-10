//! Vorbild: src/modules/footnote-tool.js (reine Logik: Quellen-Text, Nummerierung, Definitionen)
//! Test-Vorbild: test/footnote-tool.test.js
use crate::wizard_text::{is_js_line_term, is_js_ws};

/// `buildFootnoteText(author, title, year, url, note)` (Felder bereits getrimmt)
pub fn build_footnote_text(author: &str, title: &str, year: &str, url: &str, note: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !author.is_empty() {
        parts.push(author.to_string());
    }
    if !title.is_empty() {
        parts.push(format!("*{title}*"));
    }
    if !year.is_empty() {
        parts.push(format!("({year})"));
    }
    if !url.is_empty() {
        parts.push(format!("[Link]({url})"));
    }
    if !note.is_empty() {
        parts.push(note.to_string());
    }
    parts.join(", ")
}

/// Alle Vorkommen von `[^<Ziffern>]` (Regex `\[\^(\d+)\]`) als Ziffernfolge.
fn footnote_refs(content: &str) -> Vec<String> {
    let chars: Vec<char> = content.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' && chars.get(i + 1) == Some(&'^') {
            let mut j = i + 2;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && chars.get(j) == Some(&']') {
                out.push(chars[i + 2..j].iter().collect());
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_num(digits: &str) -> f64 {
    digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `getNextFootnoteNumber(content)`: hoechste vorhandene Nummer + 1, sonst 1.
pub fn next_footnote_number(content: &str) -> u64 {
    let nums: Vec<f64> = footnote_refs(content).iter().map(|d| parse_num(d)).collect();
    if nums.is_empty() {
        return 1;
    }
    let max = nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (max + 1.0) as u64
}

/// Eine Fussnoten-Definition: `{ num, text, full }`
#[derive(Clone, Debug, PartialEq)]
pub struct FootnoteDef {
    pub num: u64,
    pub text: String,
    pub full: String,
}

/// Definitionen laut `/^\[\^(\d+)\]:\s*(.+)$/gm`.
pub fn parse_footnote_defs(content: &str) -> Vec<FootnoteDef> {
    let chars: Vec<char> = content.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        // ^ im m-Modus: Anfang oder nach Zeilenende
        let at_line_start = i == 0 || is_js_line_term(chars[i - 1]);
        if at_line_start && chars[i] == '[' && chars.get(i + 1) == Some(&'^') {
            let mut j = i + 2;
            while j < n && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && chars.get(j) == Some(&']') && chars.get(j + 1) == Some(&':') {
                let digits: String = chars[i + 2..j].iter().collect();
                let after = j + 2;
                // \s* gierig, dann (.+) mindestens ein Nicht-Zeilenende-Zeichen (mit Backtracking)
                let mut ws_end = after;
                while ws_end < n && is_js_ws(chars[ws_end]) {
                    ws_end += 1;
                }
                let mut start = None;
                let mut k = ws_end as isize;
                while k >= after as isize {
                    let ku = k as usize;
                    if ku < n && !is_js_line_term(chars[ku]) {
                        start = Some(ku);
                        break;
                    }
                    k -= 1;
                }
                if let Some(s) = start {
                    let mut e = s;
                    while e < n && !is_js_line_term(chars[e]) {
                        e += 1;
                    }
                    out.push(FootnoteDef {
                        num: parse_num(&digits) as u64,
                        text: chars[s..e].iter().collect(),
                        full: chars[i..e].iter().collect(),
                    });
                    i = e.max(i + 1);
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Text nach dem Einfuegen der Definition: `content.trimEnd() + '\n\n' + def + '\n'`
pub fn append_footnote_definition(content: &str, def: &str) -> String {
    let trimmed = content.trim_end_matches(is_js_ws);
    format!("{trimmed}\n\n{def}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_felder() {
        let text = build_footnote_text("Autor", "Titel", "2024", "https://example.com", "Seite 42");
        assert_eq!(text, "Autor, *Titel*, (2024), [Link](https://example.com), Seite 42");
    }
    #[test]
    fn autor_und_titel() {
        assert_eq!(build_footnote_text("Max", "Buch", "", "", ""), "Max, *Buch*");
    }
    #[test]
    fn nur_url() {
        assert_eq!(build_footnote_text("", "", "", "https://x.com", ""), "[Link](https://x.com)");
    }
    #[test]
    fn leere_eingabe() {
        assert_eq!(build_footnote_text("", "", "", "", ""), "");
    }
    #[test]
    fn nummer_in_leerem_dokument() {
        assert_eq!(next_footnote_number(""), 1);
    }
    #[test]
    fn nummer_nach_bestehenden() {
        assert_eq!(next_footnote_number("Text[^1] und mehr[^2]\n\n[^1]: A\n[^2]: B"), 3);
    }
    #[test]
    fn nummer_bei_luecken() {
        assert_eq!(next_footnote_number("Text[^1] und[^5]\n\n[^1]: A\n[^5]: B"), 6);
    }
    #[test]
    fn nicht_numerische_ignoriert() {
        assert_eq!(next_footnote_number("Text[^abc]\n\n[^abc]: Notiz"), 1);
    }

    #[test]
    fn definitionen_lesen() {
        let c = "Text[^1] und[^2]\n\n[^1]: Erste\n[^2]:Zweite Quelle\nkein [^3]: Treffer";
        let d = parse_footnote_defs(c);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], FootnoteDef { num: 1, text: "Erste".into(), full: "[^1]: Erste".into() });
        assert_eq!(d[1].num, 2);
        assert_eq!(d[1].text, "Zweite Quelle");
    }
    #[test]
    fn definition_leer_wird_nicht_erkannt() {
        assert!(parse_footnote_defs("[^1]:").is_empty());
        assert!(parse_footnote_defs("[^1]: \n").len() <= 1);
    }
    #[test]
    fn definition_anhaengen() {
        assert_eq!(append_footnote_definition("Text[^1]  \n\n", "[^1]: A"), "Text[^1]\n\n[^1]: A\n");
    }
}
