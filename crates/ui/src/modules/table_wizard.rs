//! Vorbild: src/modules/table-wizard.js
//! Tabellen-Text: `entropy_core::table_wizard`.
use super::insert_helpers::{button, make_overlay};
use crate::dom::{self, el, on};
use crate::{args, bus};
use entropy_core::table_wizard::table_insert_text;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, HtmlSelectElement};

pub fn init_table_wizard() {
    bus::register("table:wizard", |_a| async move {
        show_table_dialog();
        bus::ok()
    });
}

fn show_table_dialog() {
    const MAX: usize = 10;
    let rows = Rc::new(Cell::new(3usize));
    let cols = Rc::new(Cell::new(3usize));

    let overlay = make_overlay();
    let modal = dom::div("modal modal-medium");

    modal.append_child(&el("h3", "", Some("Tabelle einfuegen"))).ok();

    let size_label = dom::div("table-wiz-size");
    size_label.set_text_content(Some(&format!("{} x {}", cols.get(), rows.get())));
    modal.append_child(&size_label).ok();

    let grid = dom::div("table-wiz-grid");

    // Ausrichtung (im Original nach dem Raster angelegt, aber vom Klick-Handler gelesen)
    let align_sel: HtmlSelectElement = el("select", "", None).unchecked_into();
    for (v, t) in [("left", "Links"), ("center", "Mitte"), ("right", "Rechts")] {
        let o = el("option", "", Some(t));
        let _ = o.set_attribute("value", v);
        align_sel.append_child(&o).ok();
    }

    let update_highlight: Rc<dyn Fn()> = {
        let grid = grid.clone();
        let rows = rows.clone();
        let cols = cols.clone();
        Rc::new(move || {
            for cell in dom::query_all(&grid, ".table-wiz-cell") {
                let cr: usize = cell.dataset().get("r").and_then(|s| s.parse().ok()).unwrap_or(0);
                let cc: usize = cell.dataset().get("c").and_then(|s| s.parse().ok()).unwrap_or(0);
                dom::toggle_class(&cell, "active", cr < rows.get() && cc < cols.get());
            }
        })
    };

    for r in 0..MAX {
        for c in 0..MAX {
            let cell = dom::div("table-wiz-cell");
            let _ = cell.dataset().set("r", &r.to_string());
            let _ = cell.dataset().set("c", &c.to_string());
            {
                let (rows, cols, size_label, uh) = (rows.clone(), cols.clone(), size_label.clone(), update_highlight.clone());
                on(&cell, "mouseenter", move |_e: Event| {
                    rows.set(r + 1);
                    cols.set(c + 1);
                    size_label.set_text_content(Some(&format!("{} x {}", cols.get(), rows.get())));
                    uh();
                })
                .forget();
            }
            {
                let (rows, cols, align_sel, ov) = (rows.clone(), cols.clone(), align_sel.clone(), overlay.clone());
                on(&cell, "click", move |_e: Event| {
                    let text = table_insert_text(rows.get(), cols.get(), &align_sel.value());
                    bus::fire("editor:insert-at-cursor", args![text]);
                    ov.remove();
                })
                .forget();
            }
            grid.append_child(&cell).ok();
        }
    }
    modal.append_child(&grid).ok();

    let align_row = dom::div("");
    dom::set_attr(&align_row, "style", "margin-top:12px;display:flex;align-items:center;gap:8px;");
    let align_label = el("label", "", Some("Ausrichtung:"));
    dom::set_style(&align_label, "font-size", "13px");
    align_row.append_child(&align_label).ok();
    align_row.append_child(&align_sel).ok();
    modal.append_child(&align_row).ok();

    let actions = dom::div("modal-actions");
    let cancel_btn: HtmlElement = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    dom::body().append_child(&overlay).ok();

    update_highlight();
}
