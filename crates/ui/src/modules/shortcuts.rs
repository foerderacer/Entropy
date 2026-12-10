//! Vorbild: src/modules/shortcuts.js
//! Globale Tastenkuerzel von Entropy (von toolbar.rs ausgewertet; Erweiterungen pruefen eigene Kuerzel dagegen auf Konflikte).

/// Ein Kuerzel (JS: { key, ctrl, shift, alt, cmd }); `key` wie `KeyboardEvent.key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub key: &'static str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub cmd: &'static str,
}

pub const SHORTCUTS: &[Shortcut] = &[
    Shortcut { key: "n", ctrl: true, shift: false, alt: false, cmd: "file:new" },
    Shortcut { key: "n", ctrl: true, shift: true, alt: false, cmd: "file:new-from-template" },
    Shortcut { key: "o", ctrl: true, shift: false, alt: false, cmd: "file:open" },
    Shortcut { key: "s", ctrl: true, shift: false, alt: false, cmd: "file:save" },
    Shortcut { key: "e", ctrl: true, shift: true, alt: false, cmd: "export:html" },
    Shortcut { key: "p", ctrl: true, shift: true, alt: false, cmd: "export:pdf" },
    Shortcut { key: "p", ctrl: true, shift: false, alt: false, cmd: "file:print" },
    Shortcut { key: "z", ctrl: true, shift: false, alt: false, cmd: "editor:undo" },
    Shortcut { key: "y", ctrl: true, shift: false, alt: false, cmd: "editor:redo" },
    Shortcut { key: "f", ctrl: true, shift: false, alt: false, cmd: "search:toggle" },
    Shortcut { key: "b", ctrl: true, shift: false, alt: false, cmd: "format:bold" },
    Shortcut { key: "i", ctrl: true, shift: false, alt: false, cmd: "format:italic" },
    Shortcut { key: "b", ctrl: true, shift: false, alt: true, cmd: "toc:toggle" },
    Shortcut { key: "Tab", ctrl: true, shift: false, alt: false, cmd: "cycle-tab-forward" },
    Shortcut { key: "Tab", ctrl: true, shift: true, alt: false, cmd: "cycle-tab-backward" },
    Shortcut { key: "w", ctrl: true, shift: false, alt: false, cmd: "close-active-tab" },
    Shortcut { key: "+", ctrl: true, shift: false, alt: false, cmd: "zoom:in" },
    Shortcut { key: "=", ctrl: true, shift: false, alt: false, cmd: "zoom:in" },
    Shortcut { key: "-", ctrl: true, shift: false, alt: false, cmd: "zoom:out" },
    Shortcut { key: "0", ctrl: true, shift: false, alt: false, cmd: "zoom:reset" },
    Shortcut { key: "+", ctrl: true, shift: true, alt: false, cmd: "zoom:panel-in" },
    Shortcut { key: "=", ctrl: true, shift: true, alt: false, cmd: "zoom:panel-in" },
    Shortcut { key: "-", ctrl: true, shift: true, alt: false, cmd: "zoom:panel-out" },
    Shortcut { key: "m", ctrl: true, shift: true, alt: false, cmd: "view:cycle-mode" },
    Shortcut { key: "t", ctrl: true, shift: true, alt: false, cmd: "theme:open-settings" },
    Shortcut { key: "ArrowLeft", ctrl: false, shift: false, alt: true, cmd: "history:back" },
    Shortcut { key: "ArrowRight", ctrl: false, shift: false, alt: true, cmd: "history:forward" },
    Shortcut { key: "ArrowUp", ctrl: false, shift: false, alt: true, cmd: "doc:go-up" },
    Shortcut { key: "ArrowDown", ctrl: false, shift: false, alt: true, cmd: "doc:go-down" },
    Shortcut { key: "ArrowUp", ctrl: false, shift: true, alt: true, cmd: "editor:move-line-up" },
    Shortcut { key: "ArrowDown", ctrl: false, shift: true, alt: true, cmd: "editor:move-line-down" },
];

/// Erstes Kuerzel, das zum Tastendruck passt (Auswahlregeln wie in toolbar.js handleKeydown).
/// `ctrl_or_meta` = `e.ctrlKey || e.metaKey`.
pub fn find_shortcut(key: &str, ctrl_or_meta: bool, shift: bool, alt: bool) -> Option<&'static Shortcut> {
    // ABWEICHUNG (Fehlerkorrektur): Das Original vergleicht `e.key` exakt. Mit Umschalt liefert der
    // Browser aber Grossbuchstaben ("M" statt "m"), daher griffen Strg+Umschalt+N/E/P/M/T nie.
    // Einzelne Buchstaben werden deshalb ohne Gross-/Kleinschreibung verglichen.
    let lowered;
    let key = if key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() {
        lowered = key.to_ascii_lowercase();
        lowered.as_str()
    } else {
        key
    };
    for sc in SHORTCUTS {
        if key != sc.key {
            continue;
        }
        if sc.ctrl && !ctrl_or_meta {
            continue;
        }
        if !sc.ctrl && ctrl_or_meta {
            continue;
        }
        if sc.shift && !shift {
            continue;
        }
        if !sc.shift && shift && sc.key != "+" {
            continue;
        }
        if sc.alt && !alt {
            continue;
        }
        if !sc.alt && alt {
            continue;
        }
        return Some(sc);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_fuer_neue_datei_befehle_sind_korrekt() {
        let new_file = SHORTCUTS.iter().find(|s| s.cmd == "file:new").unwrap();
        assert_eq!(new_file.key, "n");
        assert!(new_file.ctrl);
        assert!(!new_file.shift);
        let tpl = SHORTCUTS.iter().find(|s| s.cmd == "file:new-from-template").unwrap();
        assert!(tpl.ctrl);
        assert!(tpl.shift);
    }

    #[test]
    fn find_shortcut_unterscheidet_umschalt_und_alt() {
        assert_eq!(find_shortcut("n", true, false, false).unwrap().cmd, "file:new");
        assert_eq!(find_shortcut("n", true, true, false).unwrap().cmd, "file:new-from-template");
        assert!(find_shortcut("n", false, false, false).is_none());
        assert_eq!(find_shortcut("ArrowUp", false, false, true).unwrap().cmd, "doc:go-up");
        assert_eq!(find_shortcut("ArrowUp", false, true, true).unwrap().cmd, "editor:move-line-up");
        assert!(find_shortcut("b", true, false, true).unwrap().cmd == "toc:toggle");
    }

    #[test]
    fn umschalt_buchstaben_kommen_als_grossbuchstaben() {
        assert_eq!(find_shortcut("M", true, true, false).unwrap().cmd, "view:cycle-mode");
        assert_eq!(find_shortcut("N", true, true, false).unwrap().cmd, "file:new-from-template");
        assert_eq!(find_shortcut("E", true, true, false).unwrap().cmd, "export:html");
        assert_eq!(find_shortcut("P", true, true, false).unwrap().cmd, "export:pdf");
        assert_eq!(find_shortcut("T", true, true, false).unwrap().cmd, "theme:open-settings");
        // Feststelltaste ohne Umschalt: weiterhin der Befehl ohne Umschalt
        assert_eq!(find_shortcut("S", true, false, false).unwrap().cmd, "file:save");
        assert!(find_shortcut("Tab", true, false, false).is_some());
    }

    #[test]
    fn plus_mit_umschalt_zaehlt_als_zoom_in() {
        // Ausnahme im Original: bei '+' blockiert Umschalt nicht; der erste Treffer (zoom:in) gewinnt
        assert_eq!(find_shortcut("+", true, true, false).unwrap().cmd, "zoom:in");
    }

    #[test]
    fn keine_doppelten_kuerzel() {
        for (i, a) in SHORTCUTS.iter().enumerate() {
            for b in &SHORTCUTS[i + 1..] {
                assert!(!(a.key == b.key && a.ctrl == b.ctrl && a.shift == b.shift && a.alt == b.alt), "{a:?}");
            }
        }
    }
}
