//! Vorbild: src/logic/external-change.js
//! Aenderung einer Datei durch ein anderes Programm (reine Logik).
//!
//! known – Inhalt, den Entropy zuletzt von der Platte gelesen oder dorthin geschrieben hat
//! disk  – Inhalt, der jetzt auf der Platte liegt (`None` = unbekannt)
//! dirty – der Reiter hat ungespeicherte eigene Aenderungen

/// JS-Werte 'ignore' | 'reload' | 'conflict'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalChangeAction {
    /// nichts zu tun (gleicher Inhalt, z. B. Echo des eigenen Speicherns)
    Ignore,
    /// still neu laden
    Reload,
    /// Hinweis zeigen: "Neu laden" oder "Meine Version behalten"
    Conflict,
}

pub fn decide_external_change(known: Option<&str>, disk: Option<&str>, dirty: bool) -> ExternalChangeAction {
    if disk == known {
        return ExternalChangeAction::Ignore;
    }
    if dirty {
        ExternalChangeAction::Conflict
    } else {
        ExternalChangeAction::Reload
    }
}

/// Darf gespeichert werden, ohne eine fremde Aenderung zu ueberschreiben?
pub fn can_overwrite(known: Option<&str>, disk: Option<&str>) -> bool {
    known.is_none() || disk.is_none() || disk == known
}

#[cfg(test)]
mod tests {
    use super::*;
    use ExternalChangeAction::*;

    #[test]
    fn gleicher_inhalt_wird_ignoriert() {
        assert_eq!(decide_external_change(Some("a"), Some("a"), true), Ignore);
    }

    #[test]
    fn ohne_eigene_aenderungen_still_neu_laden() {
        assert_eq!(decide_external_change(Some("a"), Some("b"), false), Reload);
    }

    #[test]
    fn mit_eigenen_aenderungen_konflikt() {
        assert_eq!(decide_external_change(Some("a"), Some("b"), true), Conflict);
    }

    #[test]
    fn speichern_ueberschreibt_keine_fremde_aenderung() {
        assert!(can_overwrite(Some("a"), Some("a")));
        assert!(!can_overwrite(Some("a"), Some("b")));
        assert!(can_overwrite(None, Some("b")));
    }
}
