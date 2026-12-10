//! Vorbild: src/modules/bar-overflow.js
//!
//! Kopfzeile mit hoechstens zwei Zeilen: was nicht mehr passt, steht hinter einem Pfeil
//! am Ende der zweiten Zeile. Die Aufteilung folgt der Breite laufend.
//! Die Rechnung steht in entropy_core::bar_fit; hier wird nur gemessen und gesetzt.
use crate::dom::{self, el};
use crate::modules::popup_menu::{show_menu_at, MenuItem};
use entropy_core::bar_fit::{fit_count, FitOptions};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

/// Element der Leiste: { el, menuItem(anchor) } — menuItem liefert den Eintrag fuer das
/// Pfeil-Menue ({ label, action } oder { label, submenu }).
#[derive(Clone)]
pub struct OverflowItem {
    pub el: HtmlElement,
    pub menu_item: Rc<dyn Fn(&HtmlElement) -> MenuItem>,
}

/// Rueckgabe von setupBarOverflow: refresh() nach Aenderung des Titels aufrufen.
#[derive(Clone)]
pub struct BarOverflow {
    pub refresh: Rc<dyn Fn()>,
}
impl BarOverflow {
    pub fn refresh(&self) {
        (self.refresh)()
    }
}

/// JS `parseFloat(s) || 0`-Vorstufe: NaN, wenn keine Zahl.
fn parse_float(s: &str) -> f64 {
    js_sys::parse_float(s)
}
fn or(v: f64, d: f64) -> f64 {
    if v.is_nan() || v == 0.0 {
        d
    } else {
        v
    }
}

/// bar:   Kopfzeile (Flex, umbrechend). Feste Elemente (Titel, Status, Abstandshalter) stehen
///        vor den Elementen aus items.
/// items: Elemente in der Reihenfolge der Leiste.
pub fn setup_bar_overflow(bar: &HtmlElement, items: Vec<OverflowItem>) -> BarOverflow {
    let items = Rc::new(items);
    let more = el("button", "sheet-btn bar-more", Some("▾"));
    more.set_title("Weitere Eintraege");
    dom::set_style(&more, "display", "none");
    dom::on(&more, "mousedown", |e| e.prevent_default());
    let hidden: Rc<RefCell<Vec<OverflowItem>>> = Rc::new(RefCell::new(Vec::new()));
    {
        let hidden = hidden.clone();
        let m = more.clone();
        dom::on(&more, "click", move |_| {
            let entries: Vec<MenuItem> = hidden.borrow().iter().map(|it| (it.menu_item)(&m)).collect();
            show_menu_at(&m, &entries);
        });
    }
    let _ = bar.append_child(&more);

    let last_width = Rc::new(Cell::new(-1.0f64));

    let relayout: Rc<dyn Fn(bool)> = {
        let bar = bar.clone();
        let more = more.clone();
        let items = items.clone();
        let hidden = hidden.clone();
        Rc::new(move |force: bool| {
            let width = bar.client_width() as f64;
            if width == 0.0 {
                return; // ausgeblendet; kommt wieder, sobald die Leiste sichtbar wird
            }
            if !force && (width - last_width.get()).abs() < 1.0 {
                return;
            }
            last_width.set(width);

            for it in items.iter() {
                dom::set_style(&it.el, "display", "");
            }
            dom::set_style(&more, "display", "");

            let Ok(Some(cs)) = dom::window().get_computed_style(&bar) else { return };
            let prop = |n: &str| cs.get_property_value(n).unwrap_or_default();
            let inner = width - or(parse_float(&prop("padding-left")), 0.0) - or(parse_float(&prop("padding-right")), 0.0);
            let gap = or(parse_float(&prop("column-gap")), 6.0);
            let is_item = |c: &Element| items.iter().any(|it| it.el.is_same_node(Some(c)));
            let children = bar.children();
            let fixed_els: Vec<Element> = (0..children.length())
                .filter_map(|i| children.item(i))
                .filter(|c| !more.is_same_node(Some(c)) && !is_item(c))
                .collect();
            let mut widths: Vec<f64> = fixed_els
                .iter()
                .map(|c| if dom::has_class(c, "viewer-spacer") { 0.0 } else { c.get_bounding_client_rect().width() })
                .collect();
            widths.extend(items.iter().map(|it| it.el.get_bounding_client_rect().width()));
            let more_width = or(more.get_bounding_client_rect().width(), 24.0);
            let opts = FitOptions { widths: &widths, gap, max_width: inner, max_rows: 2, more_width, fixed: fixed_els.len() };
            let keep = fit_count(&opts) as isize - fixed_els.len() as isize;

            let start = keep.max(0) as usize;
            *hidden.borrow_mut() = items.iter().skip(start).cloned().collect();
            for (i, it) in items.iter().enumerate() {
                dom::set_style(&it.el, "display", if (i as isize) < keep { "" } else { "none" });
            }
            let any_hidden = !hidden.borrow().is_empty();
            dom::set_style(&more, "display", if any_hidden { "" } else { "none" });
        })
    };

    let timer = Rc::new(Cell::new(0i32));
    let schedule: Rc<dyn Fn(bool)> = Rc::new(move |force: bool| {
        dom::clear_timeout(timer.get());
        let relayout = relayout.clone();
        timer.set(dom::set_timeout(16, move || relayout(force)));
    });

    if !dom::get(&dom::window(), "ResizeObserver").is_undefined() {
        let s = schedule.clone();
        let cb = Closure::<dyn FnMut(JsValue, JsValue)>::new(move |_entries: JsValue, _obs: JsValue| s(false));
        if let Ok(obs) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
            obs.observe(bar);
        }
        cb.forget();
    }
    schedule(true);
    let s = schedule.clone();
    BarOverflow { refresh: Rc::new(move || s(true)) }
}
