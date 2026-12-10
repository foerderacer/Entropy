//! Vorbild: src/modules/notebooks.js (reine Teile) und test/notebooks.test.js
//! Reine Hilfen fuer die Notebook-Seitenleiste: Aufklapp-Zustand, Auswahl beim Erstellen.
//! Das Datenmodell selbst liegt in `notebook_model`.
use crate::notebook_model::{Entry, EntryKind};

/// Aufklapp-Zustand (JS: `Set` mit Einfuegereihenfolge; gespeichert als Liste `notebooksExpanded`).
pub fn set_expanded(list: &mut Vec<String>, id: &str, on: bool) {
    if on {
        if !list.iter().any(|x| x == id) {
            list.push(id.to_string());
        }
    } else {
        list.retain(|x| x != id);
    }
}

pub fn is_expanded(list: &[String], id: &str) -> bool {
    list.iter().any(|x| x == id)
}

/// `if (!pending.some(p => p.path === path)) pending.push({ type, path })` (Dialog "Neues Notebook")
pub fn push_pending(pending: &mut Vec<Entry>, kind: EntryKind, path: &str) -> bool {
    if pending.iter().any(|p| p.path == path) {
        return false;
    }
    pending.push(Entry { kind, path: path.to_string() });
    true
}

/// `getNotebooks().some(nb => nb.name === name)`
pub fn name_taken(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Die Tests des Originals pruefen nur einfache Listenoperationen auf `{ name, files }`.
    struct Nb {
        name: String,
        files: Vec<String>,
    }
    fn nb(name: &str, files: &[&str]) -> Nb {
        Nb { name: name.into(), files: files.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn erstellt_leeres_notebook() {
        let n = nb("Test", &[]);
        assert_eq!(n.name, "Test");
        assert_eq!(n.files.len(), 0);
    }

    #[test]
    fn fuegt_dateien_zu_notebook_hinzu() {
        let mut n = nb("Test", &[]);
        n.files.push("/path/to/file.md".into());
        n.files.push("/path/to/other.md".into());
        assert_eq!(n.files.len(), 2);
        assert_eq!(n.files[0], "/path/to/file.md");
    }

    #[test]
    fn verhindert_doppelte_dateien() {
        let mut n = nb("Test", &["/a.md"]);
        let path = "/a.md";
        if !n.files.iter().any(|f| f == path) {
            n.files.push(path.into());
        }
        assert_eq!(n.files.len(), 1);
    }

    #[test]
    fn entfernt_datei_aus_notebook() {
        let mut n = nb("Test", &["/a.md", "/b.md", "/c.md"]);
        n.files.remove(1);
        assert_eq!(n.files, vec!["/a.md", "/c.md"]);
    }

    #[test]
    fn loescht_notebook_aus_liste() {
        let mut list = vec![nb("A", &[]), nb("B", &[]), nb("C", &[])];
        list.remove(1);
        assert_eq!(list.len(), 2);
        assert_eq!(list.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), vec!["A", "C"]);
    }

    #[test]
    fn extrahiert_dateinamen_aus_pfad() {
        let path = "/home/user/docs/README.md";
        assert_eq!(path.split('/').next_back().unwrap(), "README.md");
    }

    #[test]
    fn aufklapp_zustand_und_vorauswahl() {
        let mut l = Vec::new();
        set_expanded(&mut l, "nb:A", true);
        set_expanded(&mut l, "nb:A", true);
        assert_eq!(l, vec!["nb:A"]);
        assert!(is_expanded(&l, "nb:A"));
        set_expanded(&mut l, "nb:A", false);
        assert!(!is_expanded(&l, "nb:A"));
        let mut p = Vec::new();
        assert!(push_pending(&mut p, EntryKind::File, "/a"));
        assert!(!push_pending(&mut p, EntryKind::Folder, "/a"));
        assert!(name_taken(&["x".to_string()], "x"));
    }
}
