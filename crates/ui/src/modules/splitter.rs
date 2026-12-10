//! Vorbild: src/modules/splitter.js
//!
//! Trenner zwischen Editor und Vorschau, je Datei-Bereich.
use crate::area_registry::{get_active_area, AreaRef};
use crate::bus;
use crate::dom::{self, emit};
use crate::settings::{get_f64, set_setting};
use entropy_core::splitter_model::{clamp_split, js_round};
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Zahl als Text wie JS `String(n)`.
fn num_str(n: f64) -> String {
    if n.is_nan() {
        "NaN".into()
    } else {
        format!("{n}")
    }
}

pub fn create_splitter(area: &AreaRef) {
    let is_dragging = Rc::new(Cell::new(false));

    let weak = Rc::downgrade(area);
    let set_split: Rc<dyn Fn(f64, bool)> = Rc::new(move |pct: f64, persist: bool| {
        let Some(area) = weak.upgrade() else { return };
        let clamped = clamp_split(pct);
        area.s.borrow_mut().split = Some(clamped);
        dom::set_style(&area.editor_pane, "flex", &num_str(clamped));
        dom::set_style(&area.preview_pane, "flex", &num_str(100.0 - clamped));
        if persist {
            let r = js_round(clamped);
            let v = if r.is_finite() { Value::from(r as i64) } else { Value::Null };
            set_setting("splitPosition", v);
            emit("entropy:layout-changed", JsValue::UNDEFINED);
        }
    });
    area.h.borrow_mut().set_split = Some(set_split.clone());
    let initial = area.s.borrow().split.or_else(|| get_f64("splitPosition")).unwrap_or(50.0);
    set_split(initial, false);

    {
        let is_dragging = is_dragging.clone();
        dom::on(&area.divider, "mousedown", move |e| {
            is_dragging.set(true);
            let body = dom::body();
            dom::set_style(&body, "cursor", "col-resize");
            dom::set_style(&body, "user-select", "none");
            e.prevent_default();
        });
    }

    let weak = Rc::downgrade(area);
    let drag = is_dragging.clone();
    let on_move = dom::on(&dom::document(), "mousemove", move |e| {
        if !drag.get() {
            return;
        }
        let Some(area) = weak.upgrade() else { return };
        let Some(e) = e.dyn_ref::<web_sys::MouseEvent>() else { return };
        let rect = area.workspace.get_bounding_client_rect();
        let pct = ((e.client_x() as f64 - rect.left()) / rect.width()) * 100.0;
        if let Some(f) = area.hook_set_split() {
            f(pct, false);
        }
    });
    let weak = Rc::downgrade(area);
    let drag = is_dragging;
    let on_up = dom::on(&dom::document(), "mouseup", move |_| {
        if !drag.get() {
            return;
        }
        drag.set(false);
        let body = dom::body();
        dom::set_style(&body, "cursor", "");
        dom::set_style(&body, "user-select", "");
        let Some(area) = weak.upgrade() else { return };
        let split = area.s.borrow().split.unwrap_or(f64::NAN);
        if let Some(f) = area.hook_set_split() {
            f(split, true);
        }
    });
    area.s.borrow_mut().cleanup.push(Box::new(move || {
        on_move.remove();
        on_up.remove();
    }));
}

pub fn register_splitter_commands() {
    bus::register_sync("splitter:set", |a| {
        let pct = bus::arg_f64(&a, 0).unwrap_or(f64::NAN);
        if let Some(f) = get_active_area().and_then(|a| a.hook_set_split()) {
            f(pct, true);
        }
        bus::ok()
    });
}
