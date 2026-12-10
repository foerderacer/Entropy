//! Vorbild: src/modules/new-file.js (reine Teile) und test/new-file.test.js

/// `entries.filter(e => e.name && e.name.endsWith('.md'))` (Namen der Ordnereintraege)
pub fn md_templates(names: &[String]) -> Vec<String> {
    names.iter().filter(|n| !n.is_empty() && n.ends_with(".md")).cloned().collect()
}

/// Vorlagenliste filtern: Teilstring, Gross-/Kleinschreibung egal; leere Suche = alle.
pub fn filter_templates(templates: &[String], query: &str) -> Vec<String> {
    if query.is_empty() {
        return templates.to_vec();
    }
    let q = query.to_lowercase();
    templates.iter().filter(|t| t.to_lowercase().contains(&q)).cloned().collect()
}

/// `${folder}/${fileName}`
pub fn template_path(folder: &str, file_name: &str) -> String {
    format!("{folder}/{file_name}")
}

/// `dest.split('/').pop()`
pub fn last_segment(path: &str) -> String {
    path.rsplit('/').next().unwrap_or("").to_string()
}

/// Filter des Speichern-Dialogs fuer "Speichern unter": (Name, Endungen).
pub fn save_as_filter(ext: &str) -> (String, Vec<String>) {
    if ext == "md" || ext == "markdown" {
        ("Markdown".to_string(), vec!["md".to_string(), "markdown".to_string()])
    } else {
        (ext.to_uppercase(), vec![ext.to_string()])
    }
}

/// Vorschlag fuer "Speichern unter": bisheriger Ort, sonst Ordner der zuletzt geoeffneten Datei + Name, sonst Name.
pub fn save_as_default_path(tab_path: Option<&str>, last_folder: Option<&str>, tab_name: &str, join: impl Fn(&str, &str) -> String) -> String {
    if let Some(p) = tab_path.filter(|p| !p.is_empty()) {
        return p.to_string();
    }
    match last_folder.filter(|f| !f.is_empty()) {
        Some(f) => join(f, tab_name),
        None => tab_name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn template_liste_filtert_nach_dateinamen_case_insensitive() {
        let t = s(&["Brief.md", "Protokoll.md", "Bericht.md"]);
        assert_eq!(filter_templates(&t, "bri").len(), 1);
        assert_eq!(filter_templates(&t, "bri")[0], "Brief.md");
        assert_eq!(filter_templates(&t, "BER").len(), 1);
        assert_eq!(filter_templates(&t, "").len(), 3);
    }

    #[test]
    fn leere_template_liste_liefert_leeres_ergebnis() {
        assert_eq!(filter_templates(&[], "test").len(), 0);
    }

    #[test]
    fn dateiname_wird_aus_pfad_extrahiert() {
        assert_eq!(last_segment("/home/user/vorlagen/Brief.md"), "Brief.md");
    }

    #[test]
    fn template_filter_matcht_auf_teilstring() {
        let t = s(&["Projektplan.md", "Meeting.md"]);
        assert_eq!(filter_templates(&t, "plan").len(), 1);
        assert_eq!(filter_templates(&t, "plan")[0], "Projektplan.md");
    }

    #[test]
    fn nur_md_dateien_werden_aus_ordner_akzeptiert() {
        let names = s(&["Brief.md", "Bild.png", "Protokoll.md", "config.json"]);
        assert_eq!(md_templates(&names).len(), 2);
    }

    #[test]
    fn speichern_unter_filter_und_vorschlag() {
        assert_eq!(save_as_filter("md"), ("Markdown".to_string(), s(&["md", "markdown"])));
        assert_eq!(save_as_filter("txt"), ("TXT".to_string(), s(&["txt"])));
        let j = |d: &str, n: &str| format!("{d}/{n}");
        assert_eq!(save_as_default_path(Some("/a/b.md"), Some("/x"), "b.md", j), "/a/b.md");
        assert_eq!(save_as_default_path(None, Some("/x"), "n.md", j), "/x/n.md");
        assert_eq!(save_as_default_path(None, None, "n.md", j), "n.md");
        assert_eq!(template_path("/v", "a.md"), "/v/a.md");
    }
}
