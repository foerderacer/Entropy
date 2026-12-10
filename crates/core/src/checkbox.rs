//! Vorbild: src/logic/checkbox.js
use crate::stats::is_js_space;

/// Position nach dem Aufzaehlungszeichen und dem Leerraum, also dort, wo `[ ]`/`[x]` beginnt.
/// Entspricht dem Praefix `^\s*[-*+]\s+` der JS-Regexe.
fn box_start(text: &str) -> Option<usize> {
    let i = skip_space(text, 0);
    let marker = text[i..].chars().next()?;
    if !matches!(marker, '-' | '*' | '+') {
        return None;
    }
    let after = i + marker.len_utf8();
    let j = skip_space(text, after);
    if j == after {
        return None;
    }
    Some(j)
}

/// Erster Index ab `i`, der kein JS-Leerraum ist (oder Laenge).
fn skip_space(s: &str, i: usize) -> usize {
    for (k, c) in s[i..].char_indices() {
        if !is_js_space(c) {
            return i + k;
        }
    }
    s.len()
}

/// Schaltet `[ ]` <-> `[x]` (auch `[X]`) in einer Aufgabenzeile um. Andere Zeilen bleiben gleich.
pub fn toggle_checkbox_line(text: &str) -> String {
    if let Some(b) = box_start(text) {
        let rest = &text[b..];
        if rest.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("[x]")) {
            return format!("{}[ ]{}", &text[..b], &text[b + 3..]);
        }
        if rest.starts_with("[ ]") {
            return format!("{}[x]{}", &text[..b], &text[b + 3..]);
        }
    }
    text.to_string()
}

/// Schaltet die Checkbox in Zeile `line_index` (0-basiert) eines Dokuments um.
/// Ungueltige Zeilennummern liefern den Inhalt unveraendert.
pub fn toggle_checkbox_in_document(content: &str, line_index: i64) -> String {
    let mut lines: Vec<String> = content.split('\n').map(str::to_string).collect();
    if line_index < 0 || line_index as usize >= lines.len() {
        return content.to_string();
    }
    let idx = line_index as usize;
    let toggled = toggle_checkbox_line(&lines[idx]);
    if toggled == lines[idx] {
        return content.to_string();
    }
    lines[idx] = toggled;
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schaltet_leer_auf_x() {
        assert_eq!(toggle_checkbox_line("- [ ] Aufgabe"), "- [x] Aufgabe");
    }

    #[test]
    fn schaltet_x_auf_leer() {
        assert_eq!(toggle_checkbox_line("- [x] Erledigt"), "- [ ] Erledigt");
    }

    #[test]
    fn schaltet_gross_x_auf_leer() {
        assert_eq!(toggle_checkbox_line("- [X] Gross"), "- [ ] Gross");
    }

    #[test]
    fn behandelt_stern_als_aufzaehlungszeichen() {
        assert_eq!(toggle_checkbox_line("* [ ] Stern"), "* [x] Stern");
    }

    #[test]
    fn behandelt_plus_als_aufzaehlungszeichen() {
        assert_eq!(toggle_checkbox_line("+ [ ] Plus"), "+ [x] Plus");
    }

    #[test]
    fn erhaelt_einrueckung() {
        assert_eq!(toggle_checkbox_line("  - [ ] Eingerueckt"), "  - [x] Eingerueckt");
        assert_eq!(toggle_checkbox_line("    - [x] Tief"), "    - [ ] Tief");
    }

    #[test]
    fn erhaelt_tiefe_einrueckung_4_ebenen() {
        assert_eq!(toggle_checkbox_line("        - [ ] Sehr tief"), "        - [x] Sehr tief");
    }

    #[test]
    fn aendert_zeile_ohne_checkbox_nicht() {
        assert_eq!(toggle_checkbox_line("- Normaler Eintrag"), "- Normaler Eintrag");
    }

    #[test]
    fn aendert_leere_zeile_nicht() {
        assert_eq!(toggle_checkbox_line(""), "");
    }

    #[test]
    fn aendert_text_ohne_liste_nicht() {
        assert_eq!(toggle_checkbox_line("Normaler Text"), "Normaler Text");
    }

    #[test]
    fn erhaelt_text_nach_der_checkbox() {
        assert_eq!(toggle_checkbox_line("- [ ] Aufgabe mit **fettem** Text"), "- [x] Aufgabe mit **fettem** Text");
    }

    const DOC: &str = "- [ ] Eins\n- [x] Zwei\n- [ ] Drei";

    #[test]
    fn dokument_schaltet_zeile_0_um() {
        let r = toggle_checkbox_in_document(DOC, 0);
        assert!(r.starts_with("- [x] Eins"));
    }

    #[test]
    fn dokument_schaltet_zeile_1_um() {
        let r = toggle_checkbox_in_document(DOC, 1);
        assert!(r.contains("- [ ] Zwei"));
    }

    #[test]
    fn dokument_ignoriert_ungueltige_zeile_negativ() {
        assert_eq!(toggle_checkbox_in_document(DOC, -1), DOC);
    }

    #[test]
    fn dokument_ignoriert_ungueltige_zeile_zu_gross() {
        assert_eq!(toggle_checkbox_in_document(DOC, 100), DOC);
    }

    #[test]
    fn dokument_behandelt_verschachtelte_listen() {
        let nested = "- [ ] Eltern\n  - [ ] Kind\n    - [x] Enkel";
        let r = toggle_checkbox_in_document(nested, 1);
        assert!(r.contains("  - [x] Kind"));
    }

    #[test]
    fn dokument_aendert_nur_die_angegebene_zeile() {
        let r = toggle_checkbox_in_document(DOC, 0);
        let lines: Vec<&str> = r.split('\n').collect();
        assert_eq!(lines[0], "- [x] Eins");
        assert_eq!(lines[1], "- [x] Zwei");
        assert_eq!(lines[2], "- [ ] Drei");
    }
}
