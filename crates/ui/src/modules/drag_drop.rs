//! Vorbild: src/modules/drag-drop.js
//! Dateien und Links von aussen auf Editor/Vorschau ziehen. Reine Teile: `entropy_core::drag_drop`.
use crate::area_registry::{active_tab_of, dock_api, get_area};
use crate::dom::{self, shared, Shared};
use crate::modules::dialogs::ask_drop_action;
use crate::modules::insert_helpers::{open_image_wizard, open_link_wizard, ImagePrefill, LinkPrefill};
use crate::{args, bus};
// Wie im Original aus diesem Modul erreichbar (JS: export detectDropType, dropReference, ...)
pub use entropy_core::drag_drop::{detect_drop_type, drop_markdown_lines, drop_reference, extract_url_from_data_transfer};
use entropy_core::drag_drop::{drop_overlay_label, strip_extension};
use entropy_core::file_types::base_name;
use entropy_core::image_paths::is_image_path;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{DataTransfer, DragEvent, Event, HtmlElement, MouseEvent, Node};


// Datei von aussen auf die Mitte eines Bereichs mit offener Markdown-Datei:
// "Oeffnen" (neuer Reiter) oder "Einfuegen" (Bild-Assistent bzw. Link mit relativem Pfad;
// Markdown-Dateien vorlaeufig als Link).
async fn choose_drop(paths: Vec<String>, area_id: &str) {
    let Some(area) = get_area(area_id) else { return };
    if paths.is_empty() {
        return;
    }
    let single = paths.len() == 1;
    let names: Vec<String> = paths.iter().map(|p| base_name(p).to_string()).collect();
    let label = if single && is_image_path(&paths[0]) { "Bild einfuegen" } else { "Einfuegen" };
    let choice = ask_drop_action(&names, Some(label)).await;
    match choice.as_deref() {
        Some("open") => {
            if let Some(api) = dock_api() {
                // ABWEICHUNG: statt des Bereichs-Objekts wird die Bereichs-Id uebergeben
                (api.drop_paths)(paths, area.clone()).await;
            }
        }
        Some("insert") => {
            let doc_path = active_tab_of(&area).and_then(|t| t.path());
            if single && is_image_path(&paths[0]) {
                let name = base_name(&paths[0]);
                open_image_wizard(ImagePrefill {
                    url: drop_reference(&paths[0], doc_path.as_deref()),
                    alt: strip_extension(name),
                    ..Default::default()
                });
            } else {
                let text = drop_markdown_lines(&paths, doc_path.as_deref()).join("\n");
                let _ = bus::execute("editor:insert-at-cursor", args![text]).await;
            }
        }
        _ => {}
    }
}

fn in_target(e: &Event) -> bool {
    let t = e.target().map(JsValue::from).unwrap_or(JsValue::NULL);
    dom::closest(&t, ".editor-pane, .preview-pane").is_some()
}

pub fn init_drag_drop() {
    bus::register("drop:choose", |a| async move {
        let paths: Vec<String> = dom::from_js(&bus::arg(&a, 0)).unwrap_or_default();
        let area_id = bus::arg_str(&a, 1).unwrap_or_default();
        choose_drop(paths, &area_id).await;
        bus::ok()
    });

    let overlay: Shared<Option<HtmlElement>> = shared(None);

    let show_overlay = {
        let overlay = overlay.clone();
        move |kind: Option<&str>| {
            if overlay.borrow().is_some() {
                return;
            }
            let o = dom::el("div", "drop-overlay", Some(drop_overlay_label(kind)));
            let _ = dom::body().append_child(&o);
            *overlay.borrow_mut() = Some(o);
        }
    };
    let hide_overlay = {
        let overlay = overlay.clone();
        move || {
            if let Some(o) = overlay.borrow_mut().take() {
                o.remove();
            }
        }
    };

    let doc = dom::document();

    dom::on(&doc, "dragenter", move |e: Event| {
        if !in_target(&e) {
            return;
        }
        e.prevent_default();
        let kind = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()).and_then(|dt| guess_type(&dt));
        show_overlay(kind.as_deref());
    });

    dom::on(&doc, "dragover", |e: Event| {
        if !in_target(&e) {
            return;
        }
        e.prevent_default();
        if let Some(dt) = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()) {
            dt.set_drop_effect("copy");
        }
    });

    {
        let hide_overlay = hide_overlay.clone();
        dom::on(&doc, "dragleave", move |e: Event| {
            let t = e.target().map(JsValue::from).unwrap_or(JsValue::NULL);
            if let Some(target) = dom::closest(&t, ".editor-pane, .preview-pane") {
                let related = e.dyn_ref::<MouseEvent>().and_then(|m| m.related_target()).and_then(|r| r.dyn_into::<Node>().ok());
                if !target.contains(related.as_ref()) {
                    hide_overlay();
                }
            }
        });
    }

    dom::on(&doc, "drop", move |e: Event| {
        if !in_target(&e) {
            return;
        }
        e.prevent_default();
        hide_overlay();
        if let Some(dt) = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()) {
            handle_drop(&dt);
        }
    });
}

fn guess_type(dt: &DataTransfer) -> Option<String> {
    let items = dt.items();
    for i in 0..items.length() {
        let Some(item) = items.get(i) else { continue };
        if item.kind() == "file" {
            if let Ok(Some(file)) = item.get_as_file() {
                return Some(detect_drop_type(Some(&file.name())).unwrap_or("unknown").to_string());
            }
        }
        if item.type_() == "text/uri-list" {
            return Some("url".to_string());
        }
    }
    None
}

/// Liest die Daten des DataTransfer sofort (nur waehrend des Ereignisses lesbar); der Rest laeuft asynchron.
fn handle_drop(dt: &DataTransfer) {
    if let Some(files) = dt.files().filter(|f| f.length() > 0) {
        let Some(file) = files.get(0) else { return };
        let name = file.name();
        match detect_drop_type(Some(&name)) {
            Some("image") => {
                open_image_wizard(ImagePrefill { url: name.clone(), alt: strip_extension(&name), ..Default::default() });
            }
            Some("markdown") => {
                let text = file.text();
                wasm_bindgen_futures::spawn_local(async move {
                    let content = JsFuture::from(text).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
                    let _ = bus::execute("tabs:open", args![name, content, dom::obj()]).await;
                });
            }
            Some("excel") => bus::fire("excel:import-file", args![name]),
            _ => {}
        }
        return;
    }

    let url = extract_url_from_data_transfer(|t| dt.get_data(t).unwrap_or_default());
    if let Some(url) = url {
        open_link_wizard(LinkPrefill { url, ..Default::default() });
    }
}
