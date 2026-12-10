//! Vorbild: src/modules/editor.js
//!
//! Editor eines Datei-Bereichs. Jeder Bereich hat einen EditorView, jeder Reiter einen
//! eigenen EditorState (Rueckgaengig-Verlauf, Auswahl). Die Erweiterungen (Zeilennummern,
//! Markdown, Tastenkuerzel, data-uri-fold, Theme) stecken in vendor/core.js und sind fuer
//! alle gleich; der Rueckruf bei Textaenderungen findet den Bereich ueber den View.
use crate::area_registry::{get_active_area, AreaRef};
use crate::bus::{self, Args};
use crate::dom;
use crate::modules::sync_scroll::align_preview_to_line;
use crate::vendor::{self, cm};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// Legt den Editor in area.editorPane an. area.onDocChanged wird bei jeder
/// Aenderung des Textes aufgerufen (nicht bei setState).
pub fn create_editor(area: &AreaRef) -> JsValue {
    // JS: viewToArea (WeakMap) + updateListener -> area.onDocChanged
    let weak = Rc::downgrade(area);
    let on_changed = Closure::<dyn FnMut(JsValue)>::new(move |_view: JsValue| {
        if let Some(area) = weak.upgrade() {
            if let Some(f) = area.hook_on_doc_changed() {
                f();
            }
        }
    })
    .into_js_value();
    let view = cm::create_view(&area.editor_pane, on_changed.unchecked_ref());
    area.s.borrow_mut().view = Some(view.clone());
    // area.makeEditorState = makeState: in Rust direkt vendor::cm::make_state (keine Bereichs-Eigenschaft noetig).

    {
        let v = view.clone();
        area.h.borrow_mut().toggle_checkbox = Some(Rc::new(move |line| toggle_checkbox_in(&v, line)));
    }

    // Klick in die Vorschau: Cursor an den Anfang der Zeile, Editor bekommt den Fokus.
    // Es wird nicht gescrollt (die Vorschau bewegt den Editor nicht).
    let v = view.clone();
    let weak = Rc::downgrade(area);
    area.h.borrow_mut().place_cursor_at_line = Some(Rc::new(move |line: f64| {
        let lines = cm::doc_lines(&v);
        let pos = cm::line(&v, 1f64.max((line + 1.0).min(lines))).from;
        // Liegt die Stelle ausserhalb des sichtbaren Editors, wird sie in die Mitte geholt.
        // Die Vorschau bleibt dabei stehen (sonst springt sie unter dem Mauszeiger weg).
        let coords = cm::coords_at_pos(&v, pos);
        let rect = cm::scroll_dom(&v).get_bounding_client_rect();
        let hidden = match coords {
            None => true,
            Some(c) => c.top < rect.top() || c.bottom > rect.bottom(),
        };
        if hidden {
            if let Some(area) = weak.upgrade() {
                area.s.borrow_mut().hold_sync_until = dom::now() + 600.0;
            }
        }
        cm::dispatch(&v, &cm::Spec {
            selection: Some(cm::SelSpec { anchor: pos, head: None }),
            scroll_to: if hidden { Some(cm::ScrollTo { pos, y: "center".into(), y_margin: None }) } else { None },
            ..Default::default()
        });
        if cm::dom(&v).offset_parent().is_some() {
            cm::focus(&v);
        }
    }));
    view
}

// ---------- Befehle (wirken auf den aktiven Bereich) ----------

#[allow(non_snake_case)]
fn V() -> Result<JsValue, JsValue> {
    get_active_area()
        .and_then(|a| a.view())
        .ok_or_else(|| js_sys::Error::new("Kein Editor aktiv").into())
}

/// Schaltet die Checkbox in Zeile `line` (0-basiert) um.
pub fn toggle_checkbox_in(view: &JsValue, line: f64) {
    let lines = cm::doc_lines(view);
    if line < 0.0 || line >= lines {
        return;
    }
    let line_obj = cm::line(view, line.floor() + 1.0);
    let text = line_obj.text;
    let new_text = entropy_core::checkbox::toggle_checkbox_line(&text);
    if new_text == text {
        return;
    }
    cm::dispatch(view, &cm::Spec {
        changes: Some(cm::Change { from: line_obj.from, to: Some(line_obj.to), insert: new_text }),
        ..Default::default()
    });
}

fn s(a: &Args, i: usize) -> String {
    bus::arg_str(a, i).unwrap_or_default()
}

pub fn init_editor_commands() {
    // data-uri-fold (vendor/core.js): Beschriftung aus logic/image-paths
    let label = Closure::<dyn Fn(String, f64) -> String>::new(|head: String, len: f64| {
        entropy_core::image_paths::short_data_label(&head, len)
    })
    .into_js_value();
    cm::set_short_data_label(label.unchecked_ref());

    bus::register_sync("editor:set-content", |a| {
        let view = V()?;
        let content = s(&a, 0);
        cm::dispatch(&view, &cm::Spec {
            changes: Some(cm::Change { from: 0.0, to: Some(cm::doc_length(&view)), insert: content }),
            ..Default::default()
        });
        bus::ok()
    });

    bus::register_sync("editor:get-content", |_a| Ok(JsValue::from_str(&cm::doc_string(&V()?))));

    bus::register_sync("editor:toggle-checkbox", |a| {
        let view = V()?;
        toggle_checkbox_in(&view, bus::arg_f64(&a, 0).unwrap_or(f64::NAN));
        bus::ok()
    });

    // atTop: die Zeile steht danach am oberen Rand von Editor und Vorschau (Klick im Content)
    bus::register_sync("editor:goto-line", |a| {
        let area = get_active_area();
        let view = V()?;
        let line = bus::arg_f64(&a, 0).unwrap_or(0.0);
        let at_top = bus::arg(&a, 1).is_truthy();
        let line_num = 1f64.max((line + 1.0).min(cm::doc_lines(&view)));
        let line_obj = cm::line(&view, line_num);
        if at_top {
            cm::dispatch(&view, &cm::Spec {
                selection: Some(cm::SelSpec { anchor: line_obj.from, head: None }),
                scroll_to: Some(cm::ScrollTo { pos: line_obj.from, y: "start".into(), y_margin: Some(0.0) }),
                ..Default::default()
            });
            cm::focus(&view);
            // Vorschau gleich mitstellen (sie folgt dem Editor sonst erst nach dessen Scroll-Ereignis)
            align_preview_to_line(area.as_ref(), line);
            return bus::ok();
        }
        cm::dispatch(&view, &cm::Spec {
            selection: Some(cm::SelSpec { anchor: line_obj.from, head: None }),
            scroll_into_view: true,
            ..Default::default()
        });
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:insert-at-cursor", |a| {
        let view = V()?;
        let text = s(&a, 0);
        let cursor = cm::selection(&view).head;
        let len = vendor::utf16_len(&text);
        cm::dispatch(&view, &cm::Spec {
            changes: Some(cm::Change { from: cursor, to: None, insert: text }),
            selection: Some(cm::SelSpec { anchor: cursor + len, head: None }),
            ..Default::default()
        });
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:replace-selection", |a| {
        let view = V()?;
        let text = s(&a, 0);
        let sel = cm::selection(&view);
        let len = vendor::utf16_len(&text);
        cm::dispatch(&view, &cm::Spec {
            changes: Some(cm::Change { from: sel.from, to: Some(sel.to), insert: text }),
            selection: Some(cm::SelSpec { anchor: sel.from + len, head: None }),
            ..Default::default()
        });
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:get-selection", |_a| {
        let view = V()?;
        let sel = cm::selection(&view);
        Ok(JsValue::from_str(&cm::slice_string(&view, sel.from, sel.to)))
    });

    bus::register_sync("editor:focus", |_a| {
        cm::focus(&V()?);
        bus::ok()
    });

    bus::register_sync("editor:undo", |_a| {
        let v = V()?;
        cm::undo(&v);
        cm::focus(&v);
        bus::ok()
    });
    bus::register_sync("editor:redo", |_a| {
        let v = V()?;
        cm::redo(&v);
        cm::focus(&v);
        bus::ok()
    });
    // Strg+F: Suche oeffnen, bei erneutem Druck schliessen
    bus::register_sync("search:toggle", |_a| {
        let v = V()?;
        cm::search_toggle(&v); // setzt auch den Fokus
        bus::ok()
    });

    bus::register_sync("editor:wrap-selection", |a| {
        let view = V()?;
        let before = s(&a, 0);
        let after = s(&a, 1);
        let sel = cm::selection(&view);
        let blen = vendor::utf16_len(&before);
        if sel.from == sel.to {
            cm::dispatch(&view, &cm::Spec {
                changes: Some(cm::Change { from: sel.from, to: None, insert: format!("{before}{after}") }),
                selection: Some(cm::SelSpec { anchor: sel.from + blen, head: None }),
                ..Default::default()
            });
        } else {
            let text = cm::slice_string(&view, sel.from, sel.to);
            let slen = vendor::utf16_len(&text);
            cm::dispatch(&view, &cm::Spec {
                changes: Some(cm::Change { from: sel.from, to: Some(sel.to), insert: format!("{before}{text}{after}") }),
                selection: Some(cm::SelSpec { anchor: sel.from + blen, head: Some(sel.from + blen + slen) }),
                ..Default::default()
            });
        }
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:toggle-line-prefix", |a| {
        let view = V()?;
        let prefix = s(&a, 0);
        let pos = cm::selection(&view).head;
        let line = cm::line_at(&view, pos);
        if line.text.starts_with(&prefix) {
            cm::dispatch(&view, &cm::Spec {
                changes: Some(cm::Change {
                    from: line.from,
                    to: Some(line.from + vendor::utf16_len(&prefix)),
                    insert: String::new(),
                }),
                ..Default::default()
            });
        } else {
            cm::dispatch(&view, &cm::Spec {
                changes: Some(cm::Change { from: line.from, to: None, insert: prefix }),
                ..Default::default()
            });
        }
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:prefix-line", |a| {
        let view = V()?;
        let prefix = s(&a, 0);
        let pos = cm::selection(&view).head;
        let line = cm::line_at(&view, pos);
        cm::dispatch(&view, &cm::Spec {
            changes: Some(cm::Change { from: line.from, to: None, insert: prefix }),
            ..Default::default()
        });
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:move-line-up", |_a| {
        let view = V()?;
        cm::move_line_up(&view);
        cm::focus(&view);
        bus::ok()
    });

    bus::register_sync("editor:move-line-down", |_a| {
        let view = V()?;
        cm::move_line_down(&view);
        cm::focus(&view);
        bus::ok()
    });
}

/// EditorView des aktiven Bereichs (JS: `getActiveArea()?.view || null`).
pub fn get_editor_view() -> Option<JsValue> {
    get_active_area().and_then(|a| a.view())
}

/// Sichtbarer Zeilenbereich (0-basiert) { from, to }.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct LineRange {
    pub from: f64,
    pub to: f64,
}

pub fn get_visible_line_range() -> LineRange {
    let Some(view) = get_editor_view() else { return LineRange { from: 0.0, to: 0.0 } };
    let rect = cm::dom(&view).get_bounding_client_rect();
    let scroll_top = scroll_top(&cm::scroll_dom(&view));
    let top_block = cm::line_block_at_height(&view, scroll_top);
    let bottom_block = cm::line_block_at_height(&view, scroll_top + rect.height());
    let from_line = cm::line_at(&view, top_block.from).number - 1.0;
    let to_line = cm::line_at(&view, bottom_block.to).number - 1.0;
    LineRange { from: from_line, to: to_line }
}

pub fn get_scroll_fraction() -> f64 {
    let Some(view) = get_editor_view() else { return 0.0 };
    let sd = cm::scroll_dom(&view);
    let top = scroll_top(&sd);
    let height = sd.scroll_height() as f64 - sd.client_height() as f64;
    if height <= 0.0 {
        return 0.0;
    }
    top / height
}

/// scrollTop als Gleitkommazahl (web-sys liefert nur ganze Zahlen).
fn scroll_top(e: &web_sys::HtmlElement) -> f64 {
    dom::get_f64(e, "scrollTop").unwrap_or(0.0)
}
