//! Hilfen fuer die Schreibhilfen/Wizards: JavaScript-Zeichenklassen (`\s`, Zeilenende).
//! Vorbild: Verhalten der regulaeren Ausdruecke in src/modules/footnote-tool.js und
//! src/modules/outline-numbering.js (JS-`\s` und `.`/`$` im Multiline-Modus).

/// Entspricht `\s` in JavaScript.
pub fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// Zeilenende im Sinne von JS (`.` trifft diese Zeichen nicht, `^`/`$` im m-Modus beachten sie).
pub fn is_js_line_term(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Laenge in UTF-16-Einheiten (JS `String.length`).
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JS `String.prototype.trim` (Leerraum im Sinne von `\s`).
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}
