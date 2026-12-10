//! Vorbild: src/modules/areas.js
//!
//! Datei-Bereiche (Areas): Aufbau eines Bereichs mit eigener Reiterleiste, Kopfzeile,
//! Editor, Vorschau, Viewer und Fussleiste. Das Andock-System (dock.rs) ordnet die
//! Bereiche an; hier entsteht nur ein einzelner Bereich.
use crate::area_registry::{
    get_active_area, register_area, set_active_area, unregister_area, Area, AreaHooks, AreaRef, AreaState, TabbarEls,
};
use crate::bus;
use crate::dom::{self, div, emit};
use entropy_core::shell_logic::{area_id_number, next_view_mode, normalize_view_mode, split_left};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsValue;

thread_local! {
    static COUNTER: Cell<i64> = Cell::new(0);
}

pub fn new_area_id() -> String {
    let n = COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    format!("a{n}")
}

/// Nach dem Wiederherstellen eines Layouts: neue Ids duerfen nicht kollidieren.
pub fn reserve_area_id(id: &str) {
    if let Some(n) = area_id_number(id) {
        COUNTER.with(|c| {
            if n > c.get() {
                c.set(n);
            }
        });
    }
}

/// Parameter von buildArea({ id, viewMode, split })
#[derive(Default, Clone, Debug)]
pub struct AreaOpts {
    pub id: Option<String>,
    pub view_mode: Option<String>,
    pub split: Option<f64>,
}

pub fn build_area(opts: AreaOpts) -> AreaRef {
    let id = opts.id.filter(|s| !s.is_empty()).unwrap_or_else(new_area_id);
    reserve_area_id(&id);

    let el = div("area");
    dom::set_attr(&el, "data-area-id", &id);

    let tabbar_el = div("area-tabbar");
    let actions = div("tab-bar-actions");
    let list = div("tab-list");
    let controls = div("area-controls");
    let _ = tabbar_el.append_with_node_3(&actions, &list, &controls);

    let banner = div("viewer-banner area-banner");
    dom::set_style(&banner, "display", "none");
    let header = div("md-header");
    let iconbar = div("icon-toolbar");
    let workspace = div("workspace");
    let editor_pane = div("editor-pane");
    let divider = div("divider");
    let preview_pane = div("preview-pane");
    let viewer_pane = div("viewer-pane");
    let _ = workspace.append_with_node_4(&editor_pane, &divider, &preview_pane, &viewer_pane);
    let foot = div("area-foot");
    for c in [&tabbar_el, &banner, &header, &iconbar, &workspace, &foot] {
        let _ = el.append_child(c);
    }

    let view_mode = opts.view_mode.unwrap_or_else(|| "split".to_string());
    let area: AreaRef = Rc::new(Area {
        id: id.clone(),
        el: el.clone(),
        tabbar: TabbarEls { el: tabbar_el, actions, list, controls },
        banner,
        header,
        iconbar,
        workspace,
        editor_pane,
        divider,
        preview_pane,
        viewer_pane,
        foot,
        s: RefCell::new(AreaState {
            tabs: Vec::new(),
            active_tab_id: None,
            selection: Vec::new(),
            anchor: None,
            zoom: 100.0,
            view_mode: if view_mode.is_empty() { "split".to_string() } else { view_mode },
            split: opts.split,
            viewer_shown: false,
            viewer_active_id: None,
            suppress_change: false,
            anchors: Vec::new(),
            hold_sync_until: 0.0,
            refresh_timer: None,
            view: None,
            cleanup: Vec::new(),
            extra: HashMap::new(),
        }),
        h: RefCell::new(AreaHooks::default()),
    });
    register_area(area.clone());

    crate::modules::editor::create_editor(&area);
    crate::modules::renderer::create_preview(&area);
    crate::modules::sync_scroll::create_sync_scroll(&area);
    crate::modules::splitter::create_splitter(&area);
    crate::modules::viewer::create_viewer(&area);
    crate::modules::md_header::create_md_header(&area);
    crate::modules::icon_toolbar::create_icon_toolbar(&area);
    crate::modules::status_bar::create_footer(&area);
    crate::modules::zoom::create_zoom(&area);
    crate::modules::tabs::create_tab_strip(&area);

    let weak = Rc::downgrade(&area);
    let set_view_mode: Rc<dyn Fn(&str)> = Rc::new(move |mode: &str| {
        let Some(area) = weak.upgrade() else { return };
        let vm = normalize_view_mode(mode);
        let split = {
            let mut s = area.s.borrow_mut();
            s.view_mode = vm.to_string();
            s.split
        };
        dom::toggle_class(&area.el, "mode-editor", vm == "editor");
        dom::toggle_class(&area.el, "mode-preview", vm == "preview");
        if let Some(f) = area.hook_footer() {
            (f.set_mode)(vm);
        }
        if vm == "split" {
            if let Some(set_split) = area.hook_set_split() {
                set_split(split.unwrap_or(50.0), false);
            }
        }
        if let Some(sync) = area.hook_sync_scroll() {
            sync();
        }
        emit("entropy:layout-changed", JsValue::UNDEFINED);
    });
    area.h.borrow_mut().set_view_mode = Some(set_view_mode.clone());
    let vm = area.view_mode();
    set_view_mode(&vm);

    let aid = id.clone();
    dom::on_capture(&el, "mousedown", move |_| set_active_area(&aid)).forget();
    let aid = id.clone();
    dom::on(&el, "focusin", move |_| set_active_area(&aid)).forget();
    let d = dom::obj();
    dom::set(&d, "areaId", &JsValue::from_str(&id));
    emit("entropy:area-created", d);
    area
}

pub fn destroy_area(area: &AreaRef) {
    let cleanup: Vec<Box<dyn FnOnce()>> = std::mem::take(&mut area.s.borrow_mut().cleanup);
    for f in cleanup {
        f();
    }
    if let Some(view) = area.view() {
        crate::vendor::cm::destroy(&view);
    }
    area.el.remove();
    unregister_area(&area.id);
}

/// Ansichtsmodus (Text, Vorschau, Geteilt) wirkt auf den aktiven Bereich.
pub fn register_view_commands() {
    bus::register("view:get-mode", |_a| async move {
        let mode = get_active_area().map(|a| a.view_mode()).filter(|m| !m.is_empty());
        Ok(JsValue::from_str(&mode.unwrap_or_else(|| "split".to_string())))
    });
    bus::register("view:set-mode", |a| async move {
        let mode = bus::arg_str(&a, 0).unwrap_or_default();
        if let Some(f) = get_active_area().and_then(|area| area.hook_set_view_mode()) {
            f(&mode);
        }
        bus::ok()
    });
    bus::register("view:cycle-mode", |_a| async move {
        let Some(area) = get_active_area() else { return Ok(JsValue::from_str("split")) };
        let next = next_view_mode(&area.view_mode());
        if let Some(f) = area.hook_set_view_mode() {
            f(next);
        }
        Ok(JsValue::from_str(next))
    });
    bus::register("view:set-split", |a| async move {
        let v = bus::arg(&a, 0);
        // String(ratio)
        let ratio = match v.as_f64() {
            Some(n) => n.to_string(),
            None => v.as_string().unwrap_or_else(|| "undefined".to_string()),
        };
        if let Some(left) = split_left(&ratio) {
            if let Some(f) = get_active_area().and_then(|area| area.hook_set_split()) {
                // setSplit(pct, persist = true)
                f(left, true);
            }
        }
        bus::ok()
    });
}
