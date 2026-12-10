//! Vorbild: src/modules/updater.js (reine Entscheidungen und Texte) und
//! test/updater.test.js, test/updater-startup.test.js.

/// Wartezeit nach dem Start, bevor leise nach Updates gesucht wird (STARTUP_DELAY_MS).
pub const STARTUP_DELAY_MS: i32 = 3000;

/// Beim Start: Auto-Update an (Standard) -> still installieren, aus -> nachfragen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupAction {
    InstallSilently,
    Ask,
}

/// `getSetting('autoUpdate') !== false`; `auto_update` = Einstellung, `None` wenn nicht gesetzt.
pub fn startup_action(auto_update: Option<bool>) -> StartupAction {
    if auto_update != Some(false) {
        StartupAction::InstallSilently
    } else {
        StartupAction::Ask
    }
}

pub fn startup_ask_text(version: &str) -> String {
    format!("Neue Version {version} verfügbar, jetzt aktualisieren?")
}

pub fn installed_text() -> &'static str {
    "Aktualisierung installiert. Sie gilt ab dem nächsten Start von Entropy."
}

pub fn installed_log(version: &str) -> String {
    format!("[updater] Version {version} installiert, gilt ab dem naechsten Start")
}

pub const NOT_TAURI_TEXT: &str = "Aktualisierungsprüfung ist nur in der installierten App verfügbar.";
pub const INTERN_TEXT: &str =
    "In der internen Fassung ist die Update-Funktion ausgeschaltet. Sie wird lokal gebaut und installiert.";
pub const UP_TO_DATE_TEXT: &str = "Entropy ist auf dem neuesten Stand.";

/// Frage beim manuellen Pruefen; `body` leer/None = keine Hinweise.
pub fn available_text(version: &str, body: Option<&str>) -> String {
    let notes = match body {
        Some(b) if !b.is_empty() => format!("\n\nHinweise:\n{b}"),
        _ => String::new(),
    };
    format!("Version {version} ist verfügbar.{notes}\n\nJetzt herunterladen und installieren?")
}

/// Fehlertext -> Meldung: "kein Update" wie "auf dem neuesten Stand", sonst Fehlermeldung.
pub fn error_text(msg: &str) -> String {
    if msg.contains("No update available") || msg.contains("up to date") {
        UP_TO_DATE_TEXT.to_string()
    } else {
        format!("Fehler bei der Aktualisierungsprüfung:\n{msg}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_update_standard_installiert_still() {
        assert_eq!(startup_action(None), StartupAction::InstallSilently);
        assert_eq!(startup_action(Some(true)), StartupAction::InstallSilently);
    }

    #[test]
    fn auto_update_aus_fragt_nach() {
        assert_eq!(startup_action(Some(false)), StartupAction::Ask);
        assert!(startup_ask_text("9.9.9").contains("9.9.9"));
    }

    #[test]
    fn hinweis_ausserhalb_tauri_nennt_installierte_app() {
        assert!(NOT_TAURI_TEXT.contains("installierten App"));
    }

    #[test]
    fn verfuegbar_mit_und_ohne_hinweise() {
        assert_eq!(
            available_text("1.2.3", Some("Neu")),
            "Version 1.2.3 ist verfügbar.\n\nHinweise:\nNeu\n\nJetzt herunterladen und installieren?"
        );
        assert_eq!(
            available_text("1.2.3", None),
            "Version 1.2.3 ist verfügbar.\n\nJetzt herunterladen und installieren?"
        );
        assert_eq!(available_text("1.2.3", Some("")), available_text("1.2.3", None));
    }

    #[test]
    fn fehlertexte() {
        assert_eq!(error_text("No update available"), UP_TO_DATE_TEXT);
        assert_eq!(error_text("x is up to date y"), UP_TO_DATE_TEXT);
        assert_eq!(error_text("offline"), "Fehler bei der Aktualisierungsprüfung:\noffline");
    }
}
