//! Vorbild: src/modules/toc.js
//!
//! Content (frueher Inhaltsverzeichnis): Einheit links oder rechts, per Ziehen der Kopfzeile
//! verschiebbar. Zeigt die Ueberschriften der Markdown-Datei im aktiven Bereich und
//! aktualisiert sich bei neuer Datei, Reiter- oder Bereichswechsel und geaenderten
//! Ueberschriften. Bei PDF und Tabellen blendet es sich aus und kommt zurueck, wenn es
//! vorher an war. Ein Klick auf einen Eintrag stellt die Ueberschrift an den oberen Rand
//! von Editor und Vorschau.
use crate::area_registry::{active_tab_of, get_active_area, is_viewer_tab};
use crate::args;
use crate::bus;
use crate::dom::{self, el};
use crate::modules::dock::{begin_toc_drag, build_close_button, set_toc_edge, set_unit, update_toggle_buttons};
use crate::settings::{get_bool, set_setting};
use crate::vendor::cm;
use entropy_core::headings::{extract_headings, Heading};
use entropy_core::toc_model::{filter_matches, indent_px};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlInputElement};

struct State {
    panel: Option<HtmlElement>,
    toc_list: Option<HtmlElement>,
    toc_filter: Option<HtmlInputElement>,
    refresh_timer: Option<i32>,
}

thread_local! {
    static ST: RefCell<State> = const { RefCell::new(State { panel: None, toc_list: None, toc_filter: None, refresh_timer: None }) };
}

fn panel() -> Option<HtmlElement> {
    ST.with(|s| s.borrow().panel.clone())
}
fn toc_list() -> Option<HtmlElement> {
    ST.with(|s| s.borrow().toc_list.clone())
}
fn toc_filter() -> Option<HtmlInputElement> {
    ST.with(|s| s.borrow().toc_filter.clone())
}

/// Soll der Nutzer-Schalter "an" gelten und ist der aktive Reiter Markdown?
fn should_show() -> bool {
    if !get_bool("tocVisible") {
        return false;
    }
    match get_active_area().and_then(|a| active_tab_of(&a)) {
        None => true,
        Some(tab) => !is_viewer_tab(&tab),
    }
}

fn build_panel() {
    let panel = dom::div("toc-panel side-panel");
    panel.set_id("toc-panel");

    let header = dom::div("side-panel-header");
    dom::on(&header, "mousedown", |e| {
        let t = e.target().map(wasm_bindgen::JsValue::from).unwrap_or(wasm_bindgen::JsValue::UNDEFINED);
        if dom::closest(&t, ".unit-btn").is_some() {
            return;
        }
        if let Some(me) = e.dyn_ref::<web_sys::MouseEvent>() {
            begin_toc_drag(me);
        }
    });
    let title = el("span", "", Some("Content"));
    let _ = header.append_child(&title);
    let close = build_close_button(Rc::new(|| bus::fire("toc:toggle", args![])), "Content schliessen");
    let _ = header.append_child(&close);

    let filter: HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
    filter.set_type("text");
    filter.set_placeholder("Filtern...");
    filter.set_class_name("side-panel-filter");
    {
        let f = filter.clone();
        dom::on(&filter, "input", move |_| filter_list(&f.value()));
    }

    let list = el("ul", "toc-list", None);

    let _ = panel.append_child(&header);
    let _ = panel.append_child(&filter);
    let _ = panel.append_child(&list);

    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.panel = Some(panel);
        s.toc_list = Some(list);
        s.toc_filter = Some(filter);
    });
}

fn sync() {
    let show = should_show();
    let has_panel = panel().is_some();
    if show && !has_panel {
        build_panel();
        set_unit("toc", panel());
        refresh_toc();
    } else if !show && has_panel {
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.panel = None;
            s.toc_list = None;
            s.toc_filter = None;
        });
        set_unit("toc", None);
    } else if show {
        refresh_toc();
    }
    update_toggle_buttons();
}

fn schedule_refresh() {
    if let Some(t) = ST.with(|s| s.borrow_mut().refresh_timer.take()) {
        dom::clear_timeout(t);
    }
    let id = dom::set_timeout(80, sync);
    ST.with(|s| s.borrow_mut().refresh_timer = Some(id));
}

fn current_content() -> Option<String> {
    let area = get_active_area()?;
    let tab = active_tab_of(&area)?;
    if is_viewer_tab(&tab) {
        return None;
    }
    area.view().map(|v| cm::doc_string(&v))
}

fn refresh_toc() {
    if panel().is_none() {
        return;
    }
    let content = current_content();
    render_toc_list(&content.map(|c| extract_headings(&c)).unwrap_or_default());
    if let Some(f) = toc_filter() {
        let v = f.value();
        if !v.is_empty() {
            filter_list(&v);
        }
    }
}

pub fn init_toc() {
    bus::register_sync("toc:toggle", |_a| {
        set_setting("tocVisible", serde_json::Value::Bool(!get_bool("tocVisible")));
        sync();
        if panel().is_some() {
            if let Some(f) = toc_filter() {
                let _ = f.focus();
            }
        }
        bus::ok()
    });

    bus::register_sync("toc:refresh", |_a| {
        sync();
        bus::ok()
    });

    bus::register_sync("toc:set-side", |a| {
        set_toc_edge(&bus::arg_str(&a, 0).unwrap_or_default());
        bus::ok()
    });

    dom::listen_doc("entropy:doc-changed", |detail| {
        let id = dom::get_str(&detail, "areaId");
        if id.is_some() && id == get_active_area().map(|a| a.id.clone()) {
            schedule_refresh();
        }
    });
    dom::listen_doc("entropy:tab-activated", |_| schedule_refresh());
    dom::listen_doc("entropy:area-active", |_| schedule_refresh());
    dom::listen_doc("entropy:tabs-changed", |_| schedule_refresh());

    sync();
}

fn render_toc_list(headings: &[Heading]) {
    let Some(list) = toc_list() else { return };
    let scroll_top = dom::get_f64(&list, "scrollTop").unwrap_or(0.0);
    list.set_inner_html("");
    if headings.is_empty() {
        let li = el("li", "toc-empty", Some("Keine Ueberschriften."));
        let _ = list.append_child(&li);
        return;
    }

    let min_level = headings.iter().map(|h| h.level).min().unwrap_or(0) as f64;
    for h in headings {
        let li = el("li", "toc-item", Some(&h.title));
        dom::set_style(&li, "padding-left", &format!("{}px", indent_px(h.level as f64, min_level)));
        dom::set_attr(&li, "data-line", &h.line.to_string());
        let line = h.line as f64;
        dom::on(&li, "click", move |_| bus::fire("editor:goto-line", args![line, true]));
        let _ = list.append_child(&li);
    }
    dom::set(&list, "scrollTop", &scroll_top.into());
}

fn filter_list(query: &str) {
    let Some(list) = toc_list() else { return };
    let children = list.children();
    for i in 0..children.length() {
        let Some(li) = children.item(i).and_then(|e| e.dyn_into::<HtmlElement>().ok()) else { continue };
        if dom::has_class(&li, "toc-empty") {
            continue;
        }
        let text = li.text_content().unwrap_or_default();
        dom::set_style(&li, "display", if filter_matches(&text, query) { "" } else { "none" });
    }
}
