//! Vorbild: src/modules/gantt-wizard.js (reine Logik: Mermaid-Gantt-Text)
//! Test-Vorbild: test/gantt-wizard.test.js

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub name: String,
    /// "" | "done" | "active" | "crit"
    pub status: String,
    pub start: String,
    pub duration: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: String,
    pub tasks: Vec<Task>,
}

pub fn task(name: &str, status: &str, start: &str, duration: &str) -> Task {
    Task { name: name.into(), status: status.into(), start: start.into(), duration: duration.into() }
}

/// Voreinstellung des Dialogs (Abschnitt "Phase 1").
pub fn default_sections() -> Vec<Section> {
    vec![Section {
        name: "Phase 1".into(),
        tasks: vec![
            task("Design", "done", "2024-01-01", "5d"),
            task("Implementierung", "active", "after Design", "10d"),
            task("Test", "", "after Implementierung", "3d"),
        ],
    }]
}

/// Datumsformate: (Wert, Beschriftung)
pub const DATE_FORMATS: [(&str, &str); 3] = [
    ("YYYY-MM-DD", "YYYY-MM-DD"),
    ("DD.MM.YYYY", "DD.MM.YYYY"),
    ("MM/DD/YYYY", "MM/DD/YYYY"),
];

/// Status: (Wert, Beschriftung)
pub const STATUSES: [(&str, &str); 4] = [("", "-"), ("done", "Fertig"), ("active", "Aktiv"), ("crit", "Kritisch")];

/// `generateCode()` des Dialogs
pub fn generate_gantt(title: &str, date_format: &str, sections: &[Section]) -> String {
    let mut lines = vec!["gantt".to_string(), format!("  title {title}"), format!("  dateFormat {date_format}")];
    for section in sections {
        lines.push(format!("  section {}", section.name));
        for t in &section.tasks {
            // parts = [name, ' :', (status + ','), (start + ','), duration].join(' ')
            let mut parts: Vec<String> = vec![t.name.clone(), " :".to_string()];
            if !t.status.is_empty() {
                parts.push(format!("{},", t.status));
            }
            parts.push(format!("{},", t.start));
            parts.push(t.duration.clone());
            lines.push(format!("    {}", parts.join(" ")));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec(name: &str, tasks: Vec<Task>) -> Section {
        Section { name: name.into(), tasks }
    }

    #[test]
    fn titel_und_format() {
        let code = generate_gantt("Projekt", "YYYY-MM-DD", &[]);
        assert!(code.contains("gantt"));
        assert!(code.contains("title Projekt"));
        assert!(code.contains("dateFormat YYYY-MM-DD"));
    }
    #[test]
    fn abschnitte_mit_aufgaben() {
        let code = generate_gantt("Test", "YYYY-MM-DD", &[sec("Phase 1", vec![task("Design", "done", "2024-01-01", "5d")])]);
        assert!(code.contains("section Phase 1"));
        assert!(code.contains("Design"));
        assert!(code.contains("done,"));
        assert!(code.contains("5d"));
    }
    #[test]
    fn ohne_status() {
        let code = generate_gantt("Test", "YYYY-MM-DD", &[sec("Phase", vec![task("Task", "", "2024-01-01", "3d")])]);
        assert!(!code.contains("done"));
        assert!(!code.contains("active"));
        assert!(code.contains("Task"));
    }
    #[test]
    fn after_syntax() {
        let code = generate_gantt(
            "Test",
            "YYYY-MM-DD",
            &[sec("Phase", vec![task("A", "done", "2024-01-01", "5d"), task("B", "active", "after A", "3d")])],
        );
        assert!(code.contains("after A"));
    }
    #[test]
    fn mehrere_abschnitte() {
        let code = generate_gantt(
            "Multi",
            "YYYY-MM-DD",
            &[
                sec("Phase 1", vec![task("T1", "", "2024-01-01", "5d")]),
                sec("Phase 2", vec![task("T2", "", "2024-02-01", "10d")]),
            ],
        );
        assert!(code.contains("section Phase 1"));
        assert!(code.contains("section Phase 2"));
    }
    #[test]
    fn kritische_aufgaben() {
        let code = generate_gantt("Test", "YYYY-MM-DD", &[sec("Phase", vec![task("Deadline", "crit", "2024-01-01", "1d")])]);
        assert!(code.contains("crit,"));
    }
    #[test]
    fn zeilenform_exakt() {
        let code = generate_gantt("T", "YYYY-MM-DD", &[sec("P", vec![task("A", "done", "2024-01-01", "5d"), task("B", "", "after A", "3d")])]);
        assert_eq!(
            code,
            "gantt\n  title T\n  dateFormat YYYY-MM-DD\n  section P\n    A  : done, 2024-01-01, 5d\n    B  : after A, 3d"
        );
    }
}
