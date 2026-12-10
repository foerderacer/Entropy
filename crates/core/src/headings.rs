//! Vorbild: src/logic/headings.js
use crate::stats::is_js_space;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 bis 6 (Anzahl der `#`)
    pub level: usize,
    pub title: String,
    /// 0-basierte Zeilennummer
    pub line: usize,
}

/// Erkennt Codezaun-Zeilen: `^\s*(```|~~~)`.
fn is_fence(line: &str) -> bool {
    let rest = line.trim_start_matches(is_js_space);
    rest.starts_with("```") || rest.starts_with("~~~")
}

/// Zeilenende-Zeichen, die `.` in JS-Regexen nicht trifft.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Rest ab `i` ist `\s*#*\s*` bis zum Ende.
fn is_tail(chars: &[char], mut i: usize) -> bool {
    let n = chars.len();
    while i < n && is_js_space(chars[i]) {
        i += 1;
    }
    while i < n && chars[i] == '#' {
        i += 1;
    }
    while i < n && is_js_space(chars[i]) {
        i += 1;
    }
    i == n
}

/// Entspricht `/^(#{1,6})\s+(.+?)\s*#*\s*$/` auf einer Zeile. Liefert (Ebene, Titel).
fn match_heading(line: &str) -> Option<(usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let hashes = chars.iter().take_while(|&&c| c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    // \s+ (gierig, mit Rueckverfolgung): laengste Folge zuerst
    let mut ws_end = hashes;
    while ws_end < n && is_js_space(chars[ws_end]) {
        ws_end += 1;
    }
    let ws_len = ws_end - hashes;
    for k in (1..=ws_len).rev() {
        let start = hashes + k;
        // .+? (faul): kuerzester Titel zuerst
        for end in start + 1..=n {
            if is_line_terminator(chars[end - 1]) {
                break;
            }
            if is_tail(&chars, end) {
                return Some((hashes, chars[start..end].iter().collect()));
            }
        }
    }
    None
}

/// Sammelt alle Ueberschriften eines Markdown-Textes. Rauten in Codebloecken werden ignoriert.
pub fn extract_headings(source: &str) -> Vec<Heading> {
    let mut found = Vec::new();
    let mut fenced = false;
    for (i, line) in source.split('\n').enumerate() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some((level, title)) = match_heading(line) {
            found.push(Heading { level, title, line: i });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(level: usize, title: &str, line: usize) -> Heading {
        Heading { level, title: title.to_string(), line }
    }

    #[test]
    fn extrahiert_einfache_ueberschriften() {
        assert_eq!(extract_headings("# Eins\n## Zwei\n### Drei"), vec![h(1, "Eins", 0), h(2, "Zwei", 1), h(3, "Drei", 2)]);
    }

    #[test]
    fn ignoriert_rauten_in_codebloecken_backticks() {
        assert_eq!(extract_headings("```\n# Kein Heading\n```\n# Echt"), vec![h(1, "Echt", 3)]);
    }

    #[test]
    fn ignoriert_rauten_in_codebloecken_tildes() {
        assert_eq!(extract_headings("~~~\n## Nein\n~~~\n## Ja"), vec![h(2, "Ja", 3)]);
    }

    #[test]
    fn hashtag_ohne_leerschritt_ist_keine_ueberschrift() {
        assert_eq!(extract_headings("#keine\n# Richtig"), vec![h(1, "Richtig", 1)]);
    }

    #[test]
    fn schneidet_schluss_rauten_ab() {
        assert_eq!(extract_headings("## Titel ##"), vec![h(2, "Titel", 0)]);
    }

    #[test]
    fn erkennt_alle_ebenen_1_bis_6() {
        let src = "# A\n## B\n### C\n#### D\n##### E\n###### F";
        let levels: Vec<usize> = extract_headings(src).iter().map(|x| x.level).collect();
        assert_eq!(levels, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn leeres_array_fuer_leeren_inhalt() {
        assert!(extract_headings("").is_empty());
    }

    #[test]
    fn leeres_array_wenn_keine_ueberschriften() {
        assert!(extract_headings("Normaler Text\n\nAbsatz").is_empty());
    }
}
