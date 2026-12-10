//! Vorbild: src/logic/menus.js
//! Menueaufteilung: Das obere Menue enthaelt nur allgemeine Funktionen,
//! alles nur fuer Markdown Geltende sitzt in der Markdown-Kopfzeile (md-header.js).
//! Eintraege: Befehl (`MenuItem`), Trennlinie, Ueberschrift oder Untermenue.
//! JS `GLOBAL_MENUS` / `MD_MENUS` sind hier die Funktionen `global_menus()` / `md_menus()`.

/// Ein Befehlseintrag. `indent` ist fuer Eintraege einer Erweiterung im Menue "Plugins" gesetzt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub cmd: String,
    pub shortcut: Option<String>,
    pub indent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
    Heading { label: String },
    Submenu { label: String, items: Vec<MenuEntry> },
}

/// Ein Menue mit Ueberschrift in der Kopfzeile (JS `{ label, items }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuGroup {
    pub label: String,
    pub items: Vec<MenuEntry>,
}

/// Menue "Plugins": Gruppe je Erweiterung (JS `{ label, items }`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginGroup {
    pub label: String,
    pub items: Vec<MenuEntry>,
}

/// Darstellung des Menues "Plugins" (JS-Einstellung `'submenu'`, sonst flach).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PluginMenuStyle {
    #[default]
    Flat,
    Submenu,
}

// Menue fuer Erweiterungen, steht immer rechts neben Extras (toolbar.js).
pub const PLUGIN_MENU_LABEL: &str = "Plugins";

/// Eintraege des Menues "Plugins". Ohne Erweiterungen bleibt es leer.
pub fn build_plugin_items(groups: &[PluginGroup], style: PluginMenuStyle) -> Vec<MenuEntry> {
    if style == PluginMenuStyle::Submenu {
        return groups
            .iter()
            .map(|g| MenuEntry::Submenu { label: g.label.clone(), items: g.items.clone() })
            .collect();
    }
    let mut items = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            items.push(MenuEntry::Separator);
        }
        items.push(MenuEntry::Heading { label: g.label.clone() });
        for it in &g.items {
            items.push(match it {
                MenuEntry::Item(m) => MenuEntry::Item(MenuItem { indent: true, ..m.clone() }),
                other => other.clone(),
            });
        }
    }
    items
}

fn item(label: &str, cmd: &str) -> MenuEntry {
    MenuEntry::Item(MenuItem { label: label.into(), cmd: cmd.into(), shortcut: None, indent: false })
}

fn item_key(label: &str, cmd: &str, shortcut: &str) -> MenuEntry {
    MenuEntry::Item(MenuItem { label: label.into(), cmd: cmd.into(), shortcut: Some(shortcut.into()), indent: false })
}

fn sep() -> MenuEntry {
    MenuEntry::Separator
}

fn group(label: &str, items: Vec<MenuEntry>) -> MenuGroup {
    MenuGroup { label: label.into(), items }
}

/// Menues oben (immer sichtbar).
pub fn global_menus() -> Vec<MenuGroup> {
    vec![
        group(
            "Datei",
            vec![
                item_key("Neue Datei", "file:new", "Strg+N"),
                item_key("Neue aus Vorlage", "file:new-from-template", "Strg+Shift+N"),
                item_key("Oeffnen", "file:open", "Strg+O"),
                item_key("Speichern", "file:save", "Strg+S"),
                item("Speichern unter", "file:save-as"),
                sep(),
                item("Updates pruefen", "update:check"),
            ],
        ),
        group(
            "Ansicht",
            vec![
                item_key("Thema", "theme:open-settings", "Strg+Shift+T"),
                item("Notebooks", "notebooks:toggle"),
                sep(),
                item_key("Zurueck", "history:back", "Alt+Links"),
                item_key("Vorwaerts", "history:forward", "Alt+Rechts"),
            ],
        ),
        group(
            "Extras",
            vec![item("Einstellungen", "settings:open-window"), item("Tutorial", "tutorial:open")],
        ),
    ]
}

/// Menues in der Markdown-Kopfzeile (nur fuer Markdown-Reiter).
pub fn md_menus() -> Vec<MenuGroup> {
    vec![
        group(
            "Bearbeiten",
            vec![
                item_key("Rueckgaengig", "editor:undo", "Strg+Z"),
                item_key("Wiederholen", "editor:redo", "Strg+Y"),
                sep(),
                item_key("Zeile nach oben", "editor:move-line-up", "Alt+Shift+Hoch"),
                item_key("Zeile nach unten", "editor:move-line-down", "Alt+Shift+Runter"),
                sep(),
                item_key("Suchen/Ersetzen", "search:toggle", "Strg+F"),
            ],
        ),
        group(
            "Einfuegen",
            vec![
                item("Tabelle", "table:wizard"),
                item("Formel", "formula:open"),
                item("Formel-Bibliothek", "formula:library"),
                sep(),
                item("Flowchart", "flowchart:wizard"),
                item("Gantt-Diagramm", "gantt:wizard"),
                sep(),
                item("Bild", "insert:image"),
                item("Link", "insert:link"),
                item("Fussnote", "footnote:insert"),
                item("Checkbox", "insert:checkbox"),
                item("Trennlinie", "format:hr"),
                sep(),
                item("Excel-Import", "excel:import"),
            ],
        ),
        group(
            "Format",
            vec![
                item_key("Fett", "format:bold", "Strg+B"),
                item_key("Kursiv", "format:italic", "Strg+I"),
                item("Durchgestrichen", "format:strikethrough"),
                item("Code", "format:code"),
                sep(),
                item("Ueberschrift H1", "format:heading-h1"),
                item("Ueberschrift H2", "format:heading-h2"),
                item("Ueberschrift H3", "format:heading-h3"),
                item("Ueberschrift H4", "format:heading-h4"),
                item("Ueberschrift H5", "format:heading-h5"),
                item("Ueberschrift H6", "format:heading-h6"),
                sep(),
                item("Blockzitat", "format:quote"),
                item("Nummerierung", "format:ordered-list"),
            ],
        ),
        group(
            "Ansicht",
            vec![
                item_key("Ansichtsmodus wechseln", "view:cycle-mode", "Strg+Shift+M"),
                item("Aufteilung wechseln", "view:cycle-split"),
                sep(),
                item_key("Zoom +", "zoom:in", "Strg+Plus"),
                item_key("Zoom -", "zoom:out", "Strg+Minus"),
                item_key("Zoom 100%", "zoom:reset", "Strg+0"),
                sep(),
                item_key("Content", "toc:toggle", "Strg+Alt+B"),
                item_key("Dok. hoch", "doc:go-up", "Alt+Hoch"),
                item_key("Dok. runter", "doc:go-down", "Alt+Runter"),
            ],
        ),
        group(
            "Dokument",
            vec![
                item_key("Export HTML", "export:html", "Strg+Shift+E"),
                item_key("Export PDF", "export:pdf", "Strg+Shift+P"),
                item_key("Drucken", "file:print", "Strg+P"),
            ],
        ),
    ]
}

/// Befehle, die nur fuer Markdown-Reiter gelten: alle Befehle der Markdown-Menues
/// (oberste Ebene) plus Kuerzel ohne Menueeintrag.
pub fn is_md_only_command(cmd: &str) -> bool {
    const EXTRA: [&str; 2] = ["zoom:panel-in", "zoom:panel-out"];
    EXTRA.contains(&cmd)
        || md_menus()
            .iter()
            .flat_map(|g| g.items.iter())
            .any(|e| matches!(e, MenuEntry::Item(m) if m.cmd == cmd))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmds(groups: &[MenuGroup]) -> Vec<String> {
        groups
            .iter()
            .flat_map(|g| g.items.iter())
            .filter_map(|e| match e {
                MenuEntry::Item(m) => Some(m.cmd.clone()),
                _ => None,
            })
            .collect()
    }

    fn labels(groups: &[MenuGroup]) -> Vec<&str> {
        groups.iter().map(|g| g.label.as_str()).collect()
    }

    #[test]
    fn oben_bleiben_datei_ansicht_und_extras() {
        assert_eq!(labels(&global_menus()), vec!["Datei", "Ansicht", "Extras"]);
    }

    #[test]
    fn markdown_kopfzeile_hat_bearbeiten_einfuegen_format_ansicht_und_dokument() {
        assert_eq!(labels(&md_menus()), vec!["Bearbeiten", "Einfuegen", "Format", "Ansicht", "Dokument"]);
    }

    #[test]
    fn kein_befehl_steht_in_beiden_menues() {
        let global = cmds(&global_menus());
        let md = cmds(&md_menus());
        let doubled: Vec<String> = md.into_iter().filter(|c| global.contains(c)).collect();
        assert!(doubled.is_empty());
    }

    #[test]
    fn alle_bisherigen_menuebefehle_sind_weiter_erreichbar() {
        let mut all = cmds(&global_menus());
        all.extend(cmds(&md_menus()));
        for c in [
            "file:new", "file:new-from-template", "file:open", "file:save", "file:save-as", "export:html", "export:pdf",
            "file:print", "update:check", "editor:undo", "editor:redo", "search:toggle", "table:wizard", "formula:open",
            "footnote:insert", "format:bold", "format:heading-h6", "view:cycle-mode", "theme:open-settings", "zoom:in", "toc:toggle",
            "history:back", "doc:go-up", "settings:open-window", "notebooks:toggle", "excel:import",
            "tutorial:open",
        ] {
            assert!(all.iter().any(|x| x == c), "{c}");
        }
    }

    #[test]
    fn dateiliste_ist_entfernt_speichern_unter_steht_unter_datei() {
        let mut all = cmds(&global_menus());
        all.extend(cmds(&md_menus()));
        assert!(!all.iter().any(|c| c == "file-tree:toggle"));
        assert!(cmds(&global_menus()[..1]).iter().any(|c| c == "file:save-as"));
        assert!(!cmds(&md_menus()).iter().any(|c| c == "file:save-as"));
    }

    #[test]
    fn erkennt_markdown_befehle_fuer_die_kuerzel_sperre() {
        assert!(is_md_only_command("format:bold"));
        assert!(is_md_only_command("export:pdf"));
        assert!(is_md_only_command("zoom:panel-in"));
        assert!(!is_md_only_command("file:save"));
        assert!(!is_md_only_command("theme:open-settings"));
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;

    fn it(label: &str, cmd: &str) -> MenuEntry {
        MenuEntry::Item(MenuItem { label: label.into(), cmd: cmd.into(), shortcut: None, indent: false })
    }

    fn groups() -> Vec<PluginGroup> {
        vec![
            PluginGroup {
                label: "Erweiterung A".into(),
                items: vec![it("Eintrag 1", "a"), MenuEntry::Separator, it("Einstellungen", "b")],
            },
            PluginGroup { label: "Erweiterung B".into(), items: vec![it("Eintrag 3", "c")] },
        ]
    }

    #[test]
    fn heisst_plugins() {
        assert_eq!(PLUGIN_MENU_LABEL, "Plugins");
    }

    #[test]
    fn bleibt_ohne_erweiterungen_leer() {
        assert!(build_plugin_items(&[], PluginMenuStyle::Flat).is_empty());
        assert!(build_plugin_items(&[], PluginMenuStyle::Submenu).is_empty());
    }

    #[test]
    fn flache_liste_ueberschrift_eingerueckte_eintraege_trennlinie_zwischen_erweiterungen() {
        let items = build_plugin_items(&groups(), PluginMenuStyle::Flat);
        assert_eq!(items[0], MenuEntry::Heading { label: "Erweiterung A".into() });
        match &items[1] {
            MenuEntry::Item(m) => {
                assert_eq!(m.label, "Eintrag 1");
                assert_eq!(m.cmd, "a");
                assert!(m.indent);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(items[2], MenuEntry::Separator);
        assert_eq!(items[4], MenuEntry::Separator);
        assert_eq!(items[5], MenuEntry::Heading { label: "Erweiterung B".into() });
    }

    #[test]
    fn standard_ohne_einstellung_ist_die_flache_liste() {
        let items = build_plugin_items(&groups(), PluginMenuStyle::default());
        assert!(matches!(items[0], MenuEntry::Heading { .. }));
    }

    #[test]
    fn untermenues_je_erweiterung_ein_eintrag_mit_untermenue() {
        let g = groups();
        let items = build_plugin_items(&g, PluginMenuStyle::Submenu);
        let labels: Vec<&str> = items
            .iter()
            .map(|i| match i {
                MenuEntry::Submenu { label, .. } => label.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(labels, vec!["Erweiterung A", "Erweiterung B"]);
        match &items[0] {
            MenuEntry::Submenu { items, .. } => assert_eq!(items, &g[0].items),
            other => panic!("{other:?}"),
        }
    }
}
