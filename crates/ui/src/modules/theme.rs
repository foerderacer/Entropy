//! Vorbild: src/modules/theme.js
//! Themen pro Bereich (Einstellungen, jeweils System/Hell/Dunkel):
//!   headerTheme   - Rahmen: Menueleiste, Reiterleiste, Markdown-Kopfzeile,
//!                   Icon-Leiste, Statusleiste (sowie Dialoge und Seitenleisten)
//!   notebookTheme - Notebook-Panel
//!   editorTheme   - Editor
//!   previewTheme  - Vorschau
//! "Ansicht -> Thema" oeffnet die Einstellungen beim Abschnitt Thema.
use crate::dom::{self, document, listen_doc, on};
use crate::settings::get_str;
use crate::{args, bus};
use std::cell::RefCell;
use web_sys::MediaQueryList;

thread_local! {
    static MEDIA_QUERY: RefCell<Option<MediaQueryList>> = RefCell::new(None);
}

const PANELS: [(&str, &str); 3] = [
    (".editor-pane", "editorTheme"),
    (".preview-pane", "previewTheme"),
    ("#notebooks-panel", "notebookTheme"),
];

pub fn init_theme() {
    let mq = dom::window().match_media("(prefers-color-scheme: dark)").ok().flatten();
    MEDIA_QUERY.with(|m| *m.borrow_mut() = mq.clone());
    apply_all();
    if let Some(mq) = &mq {
        on(mq, "change", |_| apply_all());
    }
    listen_doc("entropy:area-created", |_| apply_all());

    bus::register("theme:open-settings", |_a| async move {
        bus::execute("settings:open-window", args!["theme"]).await
    });
    bus::register_sync("theme:apply-panels", |_a| {
        apply_all();
        bus::ok()
    });
}

fn resolve(theme: &str) -> &'static str {
    if theme == "dark" {
        return "dark";
    }
    if theme == "light" {
        return "light";
    }
    let dark = MEDIA_QUERY.with(|m| m.borrow().as_ref().map(|q| q.matches()).unwrap_or(false));
    if dark { "dark" } else { "light" }
}

fn apply_all() {
    let header = get_str("headerTheme");
    let root = document().document_element().expect("kein documentElement");
    if header == "light" || header == "dark" {
        dom::set_attr(&root, "data-theme", &header);
    } else {
        let _ = root.remove_attribute("data-theme");
    }

    for (selector, key) in PANELS {
        let value = resolve(&get_str(key));
        for el in dom::query_all_doc(selector) {
            dom::add_class(&el, "theme-area");
            dom::set_attr(&el, "data-theme", value);
        }
    }
}
