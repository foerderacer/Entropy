//! Vorbild: src/modules/zoom.js
//!
//! Zoom pro Reiter. Es zoomt nur der Inhalt der Datei (Text, Vorschau, PDF-Seite,
//! Tabelle); Menues, Leisten und Seitenpanels bleiben gleich gross. Ein neuer Reiter
//! hat 100 %; der Zoom wird je Datei (Pfad) gemerkt, auch nach einem Neustart.
//! Dateien ohne Pfad haben immer 100 %.
use crate::area_registry::{active_tab_of, area_of_element, get_active_area, set_active_area, AreaRef, TabRef};
use crate::bus;
use crate::dom::{self, emit};
use crate::settings::{get_setting, set_setting};
use entropy_core::zoom_model::{clamp_zoom, step_zoom, wheel_direction, zoom_font_px};
use entropy_core::zoom_store::{remember_zoom, ZoomMap};
use serde_json::{Map, Value};
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Einstellung `fileZoom` (JSON-Objekt { pfad: prozent }) -> ZoomMap in Schluessel-Reihenfolge.
fn zoom_map_from(v: &Value) -> ZoomMap {
    match v {
        Value::Object(m) => m.iter().filter_map(|(k, v)| v.as_f64().map(|n| (k.clone(), n as i64))).collect(),
        _ => Vec::new(),
    }
}
fn zoom_map_to(map: &ZoomMap) -> Value {
    let mut m = Map::new();
    for (k, v) in map {
        m.insert(k.clone(), Value::from(*v));
    }
    Value::Object(m)
}

/// Merkt den Zoom einer Datei (100 % loescht den Eintrag).
pub fn persist_file_zoom(tab: Option<&TabRef>) {
    let Some(tab) = tab else { return };
    let (path, zoom) = {
        let d = tab.d.borrow();
        (d.meta.path.clone(), d.zoom)
    };
    let Some(path) = path.filter(|p| !p.is_empty()) else { return };
    let map = zoom_map_from(&get_setting("fileZoom"));
    let out = remember_zoom(&map, Some(&path), zoom.unwrap_or(100.0));
    set_setting("fileZoom", zoom_map_to(&out));
}

pub fn create_zoom(area: &AreaRef) {
    // Zeigt den Zoom des aktiven Reiters (Text, Vorschau, Viewer, Fussleiste)
    let weak = Rc::downgrade(area);
    let apply: Rc<dyn Fn(f64)> = Rc::new(move |percent: f64| {
        let Some(area) = weak.upgrade() else { return };
        let z = clamp_zoom(percent) as f64;
        area.s.borrow_mut().zoom = z;
        let px = format!("{}px", zoom_font_px(z));
        dom::set_style(&area.editor_pane, "font-size", &px);
        dom::set_style(&area.preview_pane, "font-size", &px);
        if let Some(v) = area.hook_viewer() {
            (v.apply_zoom)();
        }
        if let Some(f) = area.hook_footer() {
            (f.set_zoom)(z);
        }
    });
    area.h.borrow_mut().apply_zoom = Some(apply.clone());

    // Setzt den Zoom eines Reiters (Standard: der aktive Reiter des Bereichs)
    let weak = Rc::downgrade(area);
    area.h.borrow_mut().set_zoom = Some(Rc::new(move |percent: f64, persist: bool, tab: Option<TabRef>| {
        let Some(area) = weak.upgrade() else { return };
        let tab = tab.or_else(|| active_tab_of(&area));
        let z = clamp_zoom(percent) as f64;
        if let Some(t) = &tab {
            t.d.borrow_mut().zoom = Some(z);
        }
        let is_active = match &tab {
            None => true,
            Some(t) => Some(t.id) == area.active_tab_id(),
        };
        if is_active {
            if let Some(f) = area.hook_apply_zoom() {
                f(z);
            }
        } else if let Some(v) = area.hook_viewer() {
            (v.apply_zoom)();
        }
        if persist {
            persist_file_zoom(tab.as_ref());
            emit("entropy:layout-changed", JsValue::UNDEFINED);
        }
    }));
    area.s.borrow_mut().zoom = 100.0;
    apply(100.0);
}

fn zoom_active(f: impl Fn(f64) -> f64) -> JsValue {
    let Some(area) = get_active_area() else { return JsValue::NULL };
    let current = area.s.borrow().zoom;
    if let Some(set) = area.hook_set_zoom() {
        set(f(current), true, None);
    }
    let z = area.s.borrow().zoom;
    JsValue::from_f64(z)
}

/// Strg+Mausrad: Vorzeichen wie JS `Math.sign`
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

pub fn init_zoom() {
    // Die Oberflaeche selbst bleibt bei 15 px (100 %), nur Dateiinhalte zoomen.
    if let Some(root) = dom::document().document_element() {
        if let Some(root) = root.dyn_ref::<web_sys::HtmlElement>() {
            dom::set_style(root, "font-size", "15px");
        }
    }

    bus::register_sync("zoom:in", |_a| Ok(zoom_active(|z| step_zoom(z, 1.0) as f64)));
    bus::register_sync("zoom:out", |_a| Ok(zoom_active(|z| step_zoom(z, -1.0) as f64)));
    bus::register_sync("zoom:reset", |_a| Ok(zoom_active(|_| 100.0)));
    bus::register_sync("zoom:get", |_a| {
        Ok(JsValue::from_f64(get_active_area().map(|a| a.s.borrow().zoom).unwrap_or(100.0)))
    });
    bus::register_sync("zoom:set", |a| {
        // JS: clampZoom(value) mit Number(value)
        let value = js_sys::Number::from(bus::arg(&a, 0)).value_of();
        Ok(zoom_active(move |_| clamp_zoom(value) as f64))
    });
    // Frueher Panel-Zoom; gilt jetzt wie der Bereichs-Zoom.
    bus::register_sync("zoom:panel-in", |_a| Ok(zoom_active(|z| step_zoom(z, 1.0) as f64)));
    bus::register_sync("zoom:panel-out", |_a| Ok(zoom_active(|z| step_zoom(z, -1.0) as f64)));

    // Strg+Mausrad: zoomt den Bereich unter dem Mauszeiger (nach oben hinein).
    let acc = Rc::new(Cell::new(0.0f64));
    let handler = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        let Some(e) = e.dyn_ref::<web_sys::WheelEvent>() else { return };
        if !(e.ctrl_key() || e.meta_key()) {
            return;
        }
        e.prevent_default();
        let Some(target) = dom::event_target_el(e) else { return };
        let Some(area) = area_of_element(&target) else { return };
        let dy = e.delta_y();
        if sign(acc.get()) != sign(dy) {
            acc.set(0.0);
        }
        acc.set(acc.get() + dy);
        if acc.get().abs() < 40.0 {
            return;
        }
        acc.set(0.0);
        let is_active = get_active_area().map(|a| Rc::ptr_eq(&a, &area)).unwrap_or(false);
        if !is_active {
            set_active_area(&area.id);
        }
        let current = area.s.borrow().zoom;
        if let Some(set) = area.hook_set_zoom() {
            set(step_zoom(current, wheel_direction(dy) as f64) as f64, true, None);
        }
    });
    // { passive: false, capture: true }
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_passive(false);
    opts.set_capture(true);
    let _ = dom::document().add_event_listener_with_callback_and_add_event_listener_options(
        "wheel",
        handler.as_ref().unchecked_ref(),
        &opts,
    );
    handler.forget();
}
