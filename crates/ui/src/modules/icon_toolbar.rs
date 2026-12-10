//! Vorbild: src/modules/icon-toolbar.js
//!
//! Markdown-Leiste eines Datei-Bereichs (area.iconbar). Die Knoepfe lassen sich per
//! Ziehen umsortieren; die Reihenfolge gilt fuer alle Bereiche (Einstellung iconToolbarOrder).
//! Standard-Knoepfe, Reihenfolge und Umsortieren: entropy_core::icon_toolbar_model.
use crate::area_registry::{get_active_area, AreaRef};
use crate::bus;
use crate::dom::{self, el, emit};
use crate::settings::{get_setting, set_setting};
use entropy_core::icon_toolbar_model::{load_order, ordered_tools, reorder as reorder_ids};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{DragEvent, HtmlElement};

thread_local! {
    static TOOL_ORDER: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// JS: containers (Set)
    static CONTAINERS: RefCell<Vec<HtmlElement>> = const { RefCell::new(Vec::new()) };
}

fn load() {
    let order = load_order(&get_setting("iconToolbarOrder"));
    TOOL_ORDER.with(|t| *t.borrow_mut() = Some(order));
}

/// Markdown-Leiste eines Datei-Bereichs (area.iconbar).
pub fn create_icon_toolbar(area: &AreaRef) {
    if TOOL_ORDER.with(|t| t.borrow().is_none()) {
        load();
    }
    let bar = area.iconbar.clone();
    CONTAINERS.with(|c| {
        let mut c = c.borrow_mut();
        if !c.iter().any(|x| x.is_same_node(Some(&bar))) {
            c.push(bar.clone());
        }
    });
    let b = bar.clone();
    area.s.borrow_mut().cleanup.push(Box::new(move || {
        CONTAINERS.with(|c| c.borrow_mut().retain(|x| !x.is_same_node(Some(&b))));
    }));
    render(&bar);
    // Andere Module (z. B. Nummerierung) haengen hier ihre Knoepfe an.
    // ABWEICHUNG: detail ist { areaId } statt { area } (ein Rust-Bereich ist kein JS-Objekt);
    // Empfaenger holen den Bereich mit area_registry::get_area(areaId).
    let d = dom::obj();
    dom::set(&d, "areaId", &JsValue::from_str(&area.id));
    emit("entropy:icon-toolbar-created", d);
}

pub fn register_icon_toolbar_commands() {
    // Vom Nutzer ein-/ausgeblendet; bei PDF und Tabellen blendet das Stylesheet die
    // Leiste ohnehin aus (Klasse viewer-active am Bereich), weil sie nur fuer Markdown gilt.
    bus::register_sync("icon-toolbar:toggle", |_a| {
        if let Some(area) = get_active_area() {
            let _ = area.iconbar.class_list().toggle("user-hidden");
        }
        bus::ok()
    });
}

fn clear_drag_over(container: &HtmlElement) {
    for e in dom::query_all(container, ".drag-over") {
        dom::remove_class(&e, "drag-over");
    }
}

fn render(container: &HtmlElement) {
    // Knoepfe anderer Module (id-lose Zusaetze) bleiben erhalten
    let extras = dom::query_all(container, "[data-extra]");
    container.set_inner_html("");
    let order = TOOL_ORDER.with(|t| t.borrow().clone().unwrap_or_default());

    // (Der Zweig fuer type === 'separator' entfaellt: die Standard-Knoepfe enthalten keine Trenner.)
    for tool in ordered_tools(&order) {
        let cls = match tool.cls {
            Some(c) => format!("icon-tool-btn {c}"),
            None => "icon-tool-btn".to_string(),
        };
        let btn = el("button", &cls, Some(tool.label));
        btn.set_title(tool.title);
        btn.set_draggable(true);
        dom::set_attr(&btn, "data-tool-id", tool.id);

        let cmd = tool.cmd;
        dom::on(&btn, "click", move |_| {
            if !cmd.is_empty() && bus::has(cmd) {
                wasm_bindgen_futures::spawn_local(async move {
                    if let Err(e) = bus::execute(cmd, vec![]).await {
                        web_sys::console::error_1(&e);
                    }
                });
            }
        });

        let id = tool.id;
        {
            let b = btn.clone();
            dom::on(&btn, "dragstart", move |e| {
                dom::add_class(&b, "dragging");
                if let Some(dt) = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()) {
                    dt.set_effect_allowed("move");
                    let _ = dt.set_data("text/plain", id);
                }
            });
        }
        {
            let b = btn.clone();
            let c = container.clone();
            dom::on(&btn, "dragend", move |_| {
                dom::remove_class(&b, "dragging");
                clear_drag_over(&c);
            });
        }
        {
            let b = btn.clone();
            let c = container.clone();
            dom::on(&btn, "dragover", move |e| {
                e.prevent_default();
                if let Some(dt) = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()) {
                    dt.set_drop_effect("move");
                }
                clear_drag_over(&c);
                dom::add_class(&b, "drag-over");
            });
        }
        {
            let b = btn.clone();
            dom::on(&btn, "dragleave", move |_| dom::remove_class(&b, "drag-over"));
        }
        {
            let b = btn.clone();
            dom::on(&btn, "drop", move |e| {
                e.prevent_default();
                dom::remove_class(&b, "drag-over");
                let src_id = e
                    .dyn_ref::<DragEvent>()
                    .and_then(|d| d.data_transfer())
                    .and_then(|dt| dt.get_data("text/plain").ok())
                    .unwrap_or_default();
                if !src_id.is_empty() && src_id != id {
                    reorder(&src_id, id);
                }
            });
        }

        let _ = container.append_child(&btn);
    }
    for e in extras {
        let _ = container.append_child(&e);
    }
}

fn reorder(src_id: &str, target_id: &str) {
    let changed = TOOL_ORDER.with(|t| {
        let mut t = t.borrow_mut();
        let order = t.get_or_insert_with(Vec::new);
        if reorder_ids(order, src_id, target_id) {
            Some(order.clone())
        } else {
            None
        }
    });
    let Some(order) = changed else { return };
    set_setting("iconToolbarOrder", serde_json::Value::from(order));
    let containers = CONTAINERS.with(|c| c.borrow().clone());
    for c in containers {
        render(&c);
    }
}
