//! Vorbild: src/modules/table-wizard.js (reine Logik: Tabellen-Text)
//! Test-Vorbild: test/table-wizard.test.js

/// Tabellen-Zeilen: Kopfzeile, Trennzeile, Datenzeilen (ohne fuehrende/abschliessende Zeilenumbrueche).
pub fn generate_table(num_rows: usize, num_cols: usize, align: &str) -> String {
    let sep = match align {
        "center" => ":---:",
        "right" => "---:",
        _ => "---",
    };
    let header = format!(
        "| {} |",
        (0..num_cols).map(|i| format!("Spalte {}", i + 1)).collect::<Vec<_>>().join(" | ")
    );
    let divider = format!("| {} |", (0..num_cols).map(|_| sep).collect::<Vec<_>>().join(" | "));
    let data_row = format!("| {} |", (0..num_cols).map(|_| "   ").collect::<Vec<_>>().join(" | "));
    let mut lines = vec![header, divider];
    for _ in 0..num_rows.saturating_sub(1) {
        lines.push(data_row.clone());
    }
    lines.join("\n")
}

/// Text, der in den Editor eingefuegt wird (`insertTable`): "\n\n" + Tabelle + "\n".
pub fn table_insert_text(num_rows: usize, num_cols: usize, align: &str) -> String {
    format!("\n\n{}\n", generate_table(num_rows, num_cols, align))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Das Original-Testprogramm erzeugt "\n" + Zeilen + "\n" und trimmt vor dem Zaehlen.
    fn gen(r: usize, c: usize, a: &str) -> String {
        format!("\n{}\n", generate_table(r, c, a))
    }

    #[test]
    fn drei_mal_drei() {
        let t = gen(3, 3, "left");
        let lines: Vec<&str> = t.trim().split('\n').collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].contains("Spalte 1"));
        assert!(lines[0].contains("Spalte 3"));
        assert!(lines[1].contains("---"));
    }
    #[test]
    fn zentriert() {
        assert!(gen(2, 2, "center").contains(":---:"));
    }
    #[test]
    fn rechtsbuendig() {
        let t = gen(2, 2, "right");
        assert!(t.contains("---:"));
        assert!(!t.contains(":---:"));
    }
    #[test]
    fn datenzeilen() {
        assert_eq!(gen(5, 2, "left").trim().split('\n').count(), 6);
    }
    #[test]
    fn eins_mal_eins() {
        assert_eq!(gen(1, 1, "left").trim().split('\n').count(), 2);
    }
    #[test]
    fn zehn_mal_zehn() {
        let t = gen(10, 10, "left");
        let lines: Vec<&str> = t.trim().split('\n').collect();
        assert_eq!(lines.len(), 11);
        assert_eq!(lines[0].split('|').filter(|s| !s.trim().is_empty()).count(), 10);
    }
    #[test]
    fn einfuege_text() {
        assert!(table_insert_text(2, 1, "left").starts_with("\n\n| Spalte 1 |\n| --- |\n|     |"));
        assert!(table_insert_text(2, 1, "left").ends_with("\n"));
    }
}
