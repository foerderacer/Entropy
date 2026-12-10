//! Zeilen, Woerter und Zeichen eines Textes (Fussleiste). Vorbild: src/logic/stats.js
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Stats {
    pub lines: usize,
    pub words: usize,
    /// Zeichen wie JS `text.length` (UTF-16-Einheiten)
    pub chars: usize,
}

/// JS-`\s` (ECMAScript WhiteSpace + LineTerminator)
pub fn is_js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

/// JS `String.prototype.trim`
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

pub fn compute_stats(content: &str) -> Stats {
    let lines = content.split('\n').count();
    let trimmed = js_trim(content);
    let words = if trimmed.is_empty() { 0 } else { trimmed.split(is_js_space).filter(|w| !w.is_empty()).count() };
    Stats { lines, words, chars: content.encode_utf16().count() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts() {
        assert_eq!(compute_stats(""), Stats { lines: 1, words: 0, chars: 0 });
        assert_eq!(compute_stats("Hallo Welt\nzwei"), Stats { lines: 2, words: 3, chars: 15 });
        assert_eq!(compute_stats("  a   b  "), Stats { lines: 1, words: 2, chars: 9 });
        assert_eq!(compute_stats("ä€😀"), Stats { lines: 1, words: 1, chars: 4 });
    }
}
