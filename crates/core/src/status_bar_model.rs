//! Vorbild: src/modules/status-bar.js (reine Teile: Beschriftungen der Fussleiste).
//! Tests: test/status-bar.test.js (Statistik ueber stats::compute_stats)
use crate::stats::Stats;

/// MODE_LABELS[mode] || MODE_LABELS.split
pub fn mode_label(mode: &str) -> &'static str {
    match mode {
        "editor" => "Nur Text",
        "preview" => "Nur Vorschau",
        _ => "Geteilt",
    }
}

/// Klick auf den Modus-Knopf: split -> editor -> preview -> split
pub fn next_view_mode(mode: &str) -> &'static str {
    if mode == "split" {
        "editor"
    } else if mode == "editor" {
        "preview"
    } else {
        "split"
    }
}

/// Texte der Zaehler: [Zeilen, Woerter, Zeichen]
pub fn stats_texts(s: &Stats) -> [String; 3] {
    [format!("Zeilen: {}", s.lines), format!("Woerter: {}", s.words), format!("Zeichen: {}", s.chars)]
}

/// Zoom-Knopf: `${pct}%`
pub fn zoom_text(pct: f64) -> String {
    format!("{pct}%")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::compute_stats;

    #[test]
    fn leerer_inhalt() {
        let s = compute_stats("");
        assert_eq!((s.lines, s.words, s.chars), (1, 0, 0));
    }
    #[test]
    fn einzeiliger_text() {
        let s = compute_stats("Hallo Welt");
        assert_eq!((s.lines, s.words, s.chars), (1, 2, 10));
    }
    #[test]
    fn mehrzeiliger_text() {
        let s = compute_stats("Zeile eins\nZeile zwei\nZeile drei");
        assert_eq!((s.lines, s.words), (3, 6));
    }
    #[test]
    fn mehrfache_leerzeichen() {
        assert_eq!(compute_stats("Eins  Zwei   Drei").words, 3);
    }
    #[test]
    fn zeichenanzahl() {
        assert_eq!(compute_stats("abc\ndef").chars, 7);
    }
    #[test]
    fn nur_leerzeichen() {
        assert_eq!(compute_stats("   ").words, 0);
    }

    #[test]
    fn beschriftungen() {
        assert_eq!(mode_label("editor"), "Nur Text");
        assert_eq!(mode_label("preview"), "Nur Vorschau");
        assert_eq!(mode_label("split"), "Geteilt");
        assert_eq!(mode_label("x"), "Geteilt");
        assert_eq!(next_view_mode("split"), "editor");
        assert_eq!(next_view_mode("editor"), "preview");
        assert_eq!(next_view_mode("preview"), "split");
        assert_eq!(zoom_text(110.0), "110%");
        assert_eq!(stats_texts(&Stats { lines: 2, words: 3, chars: 4 }), ["Zeilen: 2", "Woerter: 3", "Zeichen: 4"]);
    }
}
