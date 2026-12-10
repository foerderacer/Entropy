//! Vorbild: src/modules/outline-numbering.js
//! Reine Logik (Praefixe, Tastenbehandlung als Textaenderung): `entropy_core::outline_numbering`.
//! Positionen im Editor sind UTF-16-Einheiten (wie CodeMirror).
use crate::dom::{self, el, on, on_capture, Listener};
use crate::settings::{get_bool, get_setting, get_str, set_setting};
use crate::vendor::cm;
use crate::{args, bus};
use entropy_core::outline_numbering::outline_key_edit;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, KeyboardEvent};

thread_local! {
    static OUTLINE_ACTIVE: RefCell<bool> = RefCell::new(false);
    static OUTLINE_SCHEMA: RefCell<String> = RefCell::new("numeric".to_string());
}

fn active() -> bool {
    OUTLINE_ACTIVE.with(|a| *a.borrow())
}
fn schema() -> String {
    OUTLINE_SCHEMA.with(|a| a.borrow().clone())
}

pub fn init_outline_numbering() {
    OUTLINE_ACTIVE.with(|a| *a.borrow_mut() = get_bool("outlineActive"));
    let s = get_str("outlineSchema");
    OUTLINE_SCHEMA.with(|a| *a.borrow_mut() = if s.is_empty() { "numeric".to_string() } else { s });

    bus::register_sync("outline:toggle", |_a| {
        let now = !active();
        OUTLINE_ACTIVE.with(|a| *a.borrow_mut() = now);
        set_setting("outlineActive", Value::Bool(now));
        update_button_state();
        bus::ok()
    });

    bus::register_sync("outline:set-schema", |a| {
        let sch = bus::arg_str(&a, 0).unwrap_or_default();
        OUTLINE_SCHEMA.with(|s| *s.borrow_mut() = sch.clone());
        set_setting("outlineSchema", Value::String(sch.clone()));
        if sch != "none" {
            OUTLINE_ACTIVE.with(|a| *a.borrow_mut() = true);
            set_setting("outlineActive", Value::Bool(true));
        }
        update_button_state();
        bus::ok()
    });

    bus::register_sync("outline:get-state", |_a| {
        let o = dom::obj();
        dom::set(&o, "active", &JsValue::from_bool(active()));
        dom::set(&o, "schema", &JsValue::from_str(&schema()));
        Ok(o)
    });

    // Jeder Datei-Bereich hat eine eigene Markdown-Leiste mit Nummerierungs-Knopf.
    // Der Knopf wird bei jedem Ereignis in alle Leisten gesetzt, die ihn noch nicht haben
    // (addOutlineToolbarButton ist wie im Original idempotent).
    dom::listen_doc("entropy:icon-toolbar-created", |_detail| add_buttons_to_all_toolbars()).forget();
    add_buttons_to_all_toolbars();
    hook_editor_keydown();
    let _ = get_setting("outlineActive");
}

fn add_buttons_to_all_toolbars() {
    for bar in dom::query_all_doc(".icon-toolbar") {
        add_outline_toolbar_button(&bar);
    }
}

fn update_button_state() {
    let on = active() && schema() != "none";
    for b in dom::query_all_doc(".outline-schema-btn, .sb-outline") {
        dom::toggle_class(&b, "active", on);
    }
}

fn add_outline_toolbar_button(toolbar: &HtmlElement) {
    if dom::query(toolbar, ".outline-schema-btn").is_some() {
        return;
    }
    let btn = el("button", &format!("outline-schema-btn icon-toolbar-btn{}", if active() { " active" } else { "" }), Some("1.1"));
    let _ = btn.dataset().set("extra", "1");
    btn.set_title("Nummerierungsschema");
    {
        let b2 = btn.clone();
        on(&btn, "click", move |e: Event| {
            e.stop_propagation();
            show_schema_menu(&b2);
        })
        .forget();
    }
    toolbar.append_child(&btn).ok();
}

fn show_schema_menu(anchor: &HtmlElement) {
    if let Some(existing) = dom::by_id("outline-schema-menu") {
        existing.remove();
        return;
    }

    let menu = dom::div("dropdown-menu");
    menu.set_id("outline-schema-menu");
    dom::set_attr(
        &menu,
        "style",
        "position:absolute;z-index:1000;background:var(--bg);border:1px solid var(--border);border-radius:4px;box-shadow:0 4px 12px rgba(0,0,0,.3);min-width:180px;",
    );

    let schemas = [
        ("numeric", "Numerisch: 1. / 1.1 / 1.1.1"),
        ("mixed", "Gemischt: 1. / a) / i)"),
        ("roman", "Roemisch: I. / A. / 1."),
        ("none", "Aus"),
    ];
    let current = schema();
    for (id, label) in schemas {
        let item = el("div", "dropdown-item", Some(label));
        dom::set_attr(&item, "style", "padding:8px 14px;cursor:pointer;font-size:13px;");
        if current == id {
            dom::set_style(&item, "font-weight", "bold");
        }
        {
            let i = item.clone();
            on(&item, "mouseenter", move |_e: Event| dom::set_style(&i, "background", "var(--bg-secondary)")).forget();
            let i = item.clone();
            on(&item, "mouseleave", move |_e: Event| dom::set_style(&i, "background", "")).forget();
        }
        {
            let menu = menu.clone();
            on(&item, "click", move |_e: Event| {
                bus::fire("outline:set-schema", args![id]);
                menu.remove();
            })
            .forget();
        }
        menu.append_child(&item).ok();
    }

    let rect = anchor.get_bounding_client_rect();
    let win = dom::window();
    let sy = win.scroll_y().unwrap_or(0.0);
    let sx = win.scroll_x().unwrap_or(0.0);
    dom::set_style(&menu, "top", &format!("{}px", rect.bottom() + sy + 2.0));
    dom::set_style(&menu, "left", &format!("{}px", rect.left() + sx));
    dom::body().append_child(&menu).ok();

    let holder: Rc<RefCell<Option<Listener>>> = Rc::new(RefCell::new(None));
    let (menu2, anchor2, holder2) = (menu.clone(), anchor.clone(), holder.clone());
    dom::set_timeout(0, move || {
        let (menu3, anchor3, holder3) = (menu2.clone(), anchor2.clone(), holder2.clone());
        let l = on(&dom::document(), "click", move |e: Event| {
            let target: JsValue = e.target().map(JsValue::from).unwrap_or(JsValue::UNDEFINED);
            let inside = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()).map(|n| menu3.contains(Some(&n))).unwrap_or(false);
            if !inside && target != JsValue::from(anchor3.clone()) {
                menu3.remove();
                if let Some(l) = holder3.borrow_mut().take() {
                    l.remove();
                }
            }
        });
        *holder2.borrow_mut() = Some(l);
    });
}

fn hook_editor_keydown() {
    on_capture(&dom::document(), "keydown", |e: Event| {
        let in_editor = e.target().map(JsValue::from).and_then(|t| dom::closest(&t, ".editor-pane")).is_some();
        if in_editor {
            handle_editor_keydown(&e);
        }
    })
    .forget();
}

fn handle_editor_keydown(e: &Event) {
    if !active() || schema() == "none" {
        return;
    }
    let ke = match e.dyn_ref::<KeyboardEvent>() {
        Some(k) => k,
        None => return,
    };
    let view = match crate::modules::editor::get_editor_view() {
        Some(v) => v,
        None => return,
    };

    let sel = cm::selection(&view);
    let line = cm::line_at(&view, sel.head);
    let edit = outline_key_edit(
        &ke.key(),
        ke.shift_key(),
        ke.ctrl_key(),
        ke.meta_key(),
        &schema(),
        line.from as usize,
        line.to as usize,
        &line.text,
        sel.head as usize,
    );
    if let Some(edit) = edit {
        e.prevent_default();
        e.stop_propagation();
        cm::dispatch(
            &view,
            &cm::Spec {
                changes: Some(cm::Change { from: edit.from as f64, to: Some(edit.to as f64), insert: edit.insert }),
                selection: Some(cm::SelSpec { anchor: edit.anchor as f64, head: None }),
                ..Default::default()
            },
        );
    }
}
