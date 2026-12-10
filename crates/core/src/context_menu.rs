//! Vorbild: src/modules/context-menu.js (buildMenuItems; reine Logik, ohne DOM)
//! Die Eintraege des Kontextmenues (Rechtsklick in Editor und Vorschau) je nach Kontext.
//! Die Oberflaeche (entropy-ui, modules/context_menu.rs) ordnet jeder `Action` ihre Wirkung zu.

/// Kontext des Klicks (JS: Ergebnis von detectContext).
#[derive(Debug, Clone, PartialEq)]
pub enum Context {
    Editor,
    Preview,
    Checkbox { checked: bool },
    Link { href: String, text: String },
    /// `text`: Inhalt des `<code>`-Elements, sonst des `<pre>`-Elements
    Code { text: String },
    Table,
}

/// Was ein Eintrag bewirkt.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Cut,
    Copy,
    Paste,
    PasteClipboardImage,
    /// `insert:image`
    InsertImage,
    /// `insert:link`
    InsertLink,
    ToggleCheckbox,
    OpenLink(String),
    CopyLink(String),
    CopyCode(String),
    /// `editor:insert-at-cursor` mit "\n| | |\n|---|---|"
    InsertTableRow,
    /// `table:delete-at-cursor`
    DeleteTable,
}

/// Eintrag des Menues: Trenner (`{ type: 'separator' }`) oder Eintrag mit Beschriftung.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Separator,
    Item { label: String, action: Action },
}

impl Entry {
    /// Beschriftung, bei Trennern None (JS: `items.filter(i => !i.type).map(i => i.label)`).
    pub fn label(&self) -> Option<&str> {
        match self {
            Entry::Item { label, .. } => Some(label),
            Entry::Separator => None,
        }
    }
}

fn item(label: &str, action: Action) -> Entry {
    Entry::Item { label: label.to_string(), action }
}

/// JS: buildMenuItems(ctx)
pub fn build_menu_items(ctx: &Context) -> Vec<Entry> {
    let mut items = vec![
        item("Ausschneiden", Action::Cut),
        item("Kopieren", Action::Copy),
        item("Einfuegen", Action::Paste),
        item("Bild aus Zwischenablage", Action::PasteClipboardImage),
        Entry::Separator,
        item("Bild einfuegen", Action::InsertImage),
        item("Link einfuegen", Action::InsertLink),
    ];

    match ctx {
        Context::Checkbox { checked } => {
            items.push(Entry::Separator);
            items.push(item(
                if *checked { "Abhaken rueckgaengig" } else { "Abhaken" },
                Action::ToggleCheckbox,
            ));
        }
        Context::Link { href, .. } => {
            items.push(Entry::Separator);
            items.push(item("Link oeffnen", Action::OpenLink(href.clone())));
            items.push(item("Link kopieren", Action::CopyLink(href.clone())));
        }
        Context::Code { text } => {
            items.push(Entry::Separator);
            items.push(item("Inhalt kopieren", Action::CopyCode(text.clone())));
        }
        Context::Table => {
            items.push(Entry::Separator);
            items.push(item("Zeile einfuegen", Action::InsertTableRow));
            items.push(item("Tabelle loeschen", Action::DeleteTable));
        }
        Context::Editor | Context::Preview => {}
    }

    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(ctx: &Context) -> Vec<String> {
        build_menu_items(ctx).iter().filter_map(|e| e.label().map(String::from)).collect()
    }
    fn separators(ctx: &Context) -> usize {
        build_menu_items(ctx).iter().filter(|e| **e == Entry::Separator).count()
    }
    fn has(l: &[String], s: &str) -> bool {
        l.iter().any(|x| x == s)
    }

    #[test]
    fn enthaelt_basis_eintraege_fuer_editor_kontext() {
        let l = labels(&Context::Editor);
        for s in ["Ausschneiden", "Kopieren", "Einfuegen", "Bild einfuegen", "Link einfuegen", "Bild aus Zwischenablage"] {
            assert!(has(&l, s), "{s}");
        }
    }

    #[test]
    fn enthaelt_trenner_zwischen_basis_und_insert() {
        assert!(separators(&Context::Editor) >= 1);
    }

    #[test]
    fn fuegt_abhaken_fuer_unchecked_checkbox_hinzu() {
        let l = labels(&Context::Checkbox { checked: false });
        assert!(has(&l, "Abhaken"));
        assert!(!has(&l, "Abhaken rueckgaengig"));
    }

    #[test]
    fn fuegt_abhaken_rueckgaengig_fuer_checked_checkbox_hinzu() {
        let l = labels(&Context::Checkbox { checked: true });
        assert!(has(&l, "Abhaken rueckgaengig"));
        assert!(!has(&l, "Abhaken"));
    }

    #[test]
    fn fuegt_link_aktionen_hinzu() {
        let l = labels(&Context::Link { href: "https://example.com".into(), text: "Test".into() });
        assert!(has(&l, "Link oeffnen"));
        assert!(has(&l, "Link kopieren"));
    }

    #[test]
    fn fuegt_inhalt_kopieren_fuer_code_block_hinzu() {
        let l = labels(&Context::Code { text: "code".into() });
        assert!(has(&l, "Inhalt kopieren"));
    }

    #[test]
    fn fuegt_tabellen_aktionen_hinzu() {
        let l = labels(&Context::Table);
        assert!(has(&l, "Zeile einfuegen"));
        assert!(has(&l, "Tabelle loeschen"));
    }

    #[test]
    fn link_kontext_hat_mindestens_2_trenner() {
        assert!(separators(&Context::Link { href: String::new(), text: String::new() }) >= 2);
    }

    #[test]
    fn preview_kontext_hat_nur_basis_eintraege() {
        assert_eq!(build_menu_items(&Context::Preview), build_menu_items(&Context::Editor));
    }
}
