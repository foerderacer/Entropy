//! Vorbild: src/modules/toc.js (reine Teile: Filter und Einrueckung der Eintraege).
//! Tests: test/toc-side.test.js (der Rest dort prueft nur lokale Hilfen des Tests bzw. dock.js)

/// filterList: `text.toLowerCase().includes(query.toLowerCase())`
pub fn filter_matches(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(&query.to_lowercase())
}

/// Einrueckung eines Eintrags in px: (level - minLevel) * 16
pub fn indent_px(level: f64, min_level: f64) -> f64 {
    (level - min_level) * 16.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_findet_teilstrings() {
        let titles = ["Einleitung", "Hauptteil", "Einzel-Abschnitt"];
        assert_eq!(titles.iter().filter(|t| filter_matches(t, "ein")).count(), 2);
        assert!(filter_matches("Einleitung", "EIN"));
        assert!(filter_matches("x", ""));
    }
    #[test]
    fn einrueckung() {
        assert_eq!(indent_px(3.0, 2.0), 16.0);
        assert_eq!(indent_px(1.0, 1.0), 0.0);
    }
}
