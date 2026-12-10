//! Vorbild: src/logic/notebook-model.js
//! Notebook: { name, entries: [{ type: 'file' | 'folder', path }] }.
//! Alte Notebooks mit `files: string[]` werden beim Laden umgewandelt.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(rename = "type")]
    pub kind: EntryKind,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notebook {
    pub name: String,
    pub entries: Vec<Entry>,
}

/// Eintrag mit seiner urspruenglichen Position (JS `orderedEntries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderedEntry {
    pub kind: EntryKind,
    pub path: String,
    pub index: usize,
}

fn parse_entries(value: &Value) -> Vec<Entry> {
    // ABWEICHUNG: JS uebernimmt jedes Objekt unveraendert; hier werden nur gueltige
    // Eintraege ({type, path}) uebernommen, der Rest faellt weg.
    value
        .as_array()
        .map(|a| a.iter().filter_map(|e| serde_json::from_value::<Entry>(e.clone()).ok()).collect())
        .unwrap_or_default()
}

/// Wandelt ein Notebook (JSON) in das aktuelle Format um. Neue Notebooks bleiben unveraendert.
pub fn migrate_notebook(nb: &Value) -> Notebook {
    let name = nb.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    if let Some(entries) = nb.get("entries").filter(|e| e.is_array()) {
        return Notebook { name, entries: parse_entries(entries) };
    }
    let files = nb.get("files").and_then(Value::as_array);
    let entries = files
        .map(|f| {
            f.iter()
                .map(|p| Entry { kind: EntryKind::File, path: p.as_str().unwrap_or("").to_string() })
                .collect()
        })
        .unwrap_or_default();
    Notebook { name, entries }
}

/// Wandelt eine Notebook-Liste um. Keine Liste ergibt eine leere Liste.
pub fn migrate_notebooks(list: &Value) -> Vec<Notebook> {
    list.as_array().map(|a| a.iter().map(migrate_notebook).collect()).unwrap_or_default()
}

/// Fuegt einen Eintrag hinzu, wenn derselbe Pfad noch nicht vorhanden ist.
pub fn add_entry(nb: &mut Notebook, kind: EntryKind, path: &str) -> bool {
    if nb.entries.iter().any(|e| e.path == path) {
        return false;
    }
    nb.entries.push(Entry { kind, path: path.to_string() });
    true
}

/// Entfernt den Eintrag an Position `index`. Ungueltige Position: keine Aenderung.
pub fn remove_entry(nb: &mut Notebook, index: usize) {
    if index < nb.entries.len() {
        nb.entries.remove(index);
    }
}

/// Ordner zuerst, dann Dateien – jeweils in Reihenfolge des Hinzufuegens. Indizes bleiben erhalten.
pub fn ordered_entries(nb: &Notebook) -> Vec<OrderedEntry> {
    let mut out: Vec<OrderedEntry> = nb
        .entries
        .iter()
        .enumerate()
        .map(|(index, e)| OrderedEntry { kind: e.kind, path: e.path.clone(), index })
        .collect();
    out.sort_by_key(|e| (e.kind == EntryKind::File, e.index));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn file(p: &str) -> Entry {
        Entry { kind: EntryKind::File, path: p.to_string() }
    }

    fn folder(p: &str) -> Entry {
        Entry { kind: EntryKind::Folder, path: p.to_string() }
    }

    #[test]
    fn wandelt_alte_notebooks_mit_files_um() {
        assert_eq!(
            migrate_notebook(&json!({ "name": "A", "files": ["/a.md"] })),
            Notebook { name: "A".into(), entries: vec![file("/a.md")] }
        );
        assert!(migrate_notebooks(&Value::Null).is_empty());
    }

    #[test]
    fn laesst_neue_notebooks_unveraendert() {
        let nb = Notebook { name: "B".into(), entries: vec![folder("/x")] };
        assert_eq!(migrate_notebook(&json!({ "name": "B", "entries": [{ "type": "folder", "path": "/x" }] })), nb);
    }

    #[test]
    fn verhindert_doppelte_pfade_unabhaengig_vom_typ() {
        let mut nb = Notebook { name: "C".into(), entries: vec![] };
        assert!(add_entry(&mut nb, EntryKind::Folder, "/x"));
        assert!(!add_entry(&mut nb, EntryKind::Folder, "/x"));
        assert_eq!(nb.entries.len(), 1);
    }

    #[test]
    fn zeigt_ordner_vor_dateien_und_behaelt_die_indizes() {
        let mut nb = Notebook { name: "D".into(), entries: vec![file("/a.md"), folder("/x")] };
        let ordered = ordered_entries(&nb);
        let paths: Vec<&str> = ordered.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, vec!["/x", "/a.md"]);
        assert_eq!(ordered[0].index, 1);
        remove_entry(&mut nb, ordered[0].index);
        assert_eq!(nb.entries, vec![file("/a.md")]);
    }
}
