//! Vorbild: src/modules/sync-scroll.js
//!
//! Scroll-Abgleich Editor -> Vorschau, je Datei-Bereich. Ein Ereignis pro
//! Bild (requestAnimationFrame), das letzte geht nie verloren. Die Elementliste
//! der Vorschau (area.anchors) baut der Renderer nach jedem Rendern einmal auf.
use crate::area_registry::{get_active_area, Anchor, Area, AreaRef};
use crate::bus;
use crate::dom;
use crate::vendor::cm;
use entropy_core::scroll_anchors::{self, find_anchor};
use std::cell::Cell;
use std::rc::Rc;
use web_sys::HtmlElement;

/// Ansicht eines UI-Ankers fuer die reine Logik (scroll_anchors::Anchor).
struct A<'a>(&'a Anchor);
impl scroll_anchors::Anchor for A<'_> {
    fn start(&self) -> f64 {
        self.0.start
    }
    fn end(&self) -> f64 {
        self.0.end
    }
}

/// findAnchor(area.anchors || [], line)
fn find(area: &Area, line: f64) -> Option<Anchor> {
    let s = area.s.borrow();
    let list: Vec<A> = s.anchors.iter().map(A).collect();
    find_anchor(&list, line).map(|a| a.0.clone())
}

fn scroll_top(e: &HtmlElement) -> f64 {
    dom::get_f64(e, "scrollTop").unwrap_or(0.0)
}
fn set_scroll_top(e: &HtmlElement, v: f64) {
    dom::set(e, "scrollTop", &v.into());
}

pub fn create_sync_scroll(area: &AreaRef) {
    let Some(view) = area.view() else { return };
    let pending = Rc::new(Cell::new(false));
    let weak = Rc::downgrade(area);
    dom::on_passive(&cm::scroll_dom(&view), "scroll", true, move |_| {
        if pending.get() {
            return;
        }
        pending.set(true);
        let pending = pending.clone();
        let weak = weak.clone();
        dom::request_animation_frame(move || {
            pending.set(false);
            let Some(area) = weak.upgrade() else { return };
            let hold = area.s.borrow().hold_sync_until;
            if dom::now() < hold {
                return;
            }
            sync_area(&area);
        });
    });

    let weak = Rc::downgrade(area);
    area.h.borrow_mut().sync_scroll = Some(Rc::new(move || {
        if let Some(a) = weak.upgrade() {
            sync_area(&a);
        }
    }));
}

pub fn sync_area(area: &Area) {
    let (view, shown) = {
        let s = area.s.borrow();
        (s.view.clone(), s.viewer_shown)
    };
    let Some(view) = view else { return };
    let preview_el = &area.preview_pane;
    if shown {
        return;
    }
    if preview_el.offset_parent().is_none() {
        return; // Vorschau ausgeblendet
    }

    let scroller = cm::scroll_dom(&view);
    let scroll_height = scroller.scroll_height() as f64 - scroller.client_height() as f64;
    let preview_scroll_height = preview_el.scroll_height() as f64 - preview_el.client_height() as f64;

    if scroll_height <= 0.0 {
        set_scroll_top(preview_el, 0.0);
        return;
    }
    if preview_scroll_height <= 0.0 {
        return;
    }

    let st = scroll_top(&scroller);
    let top_block = cm::line_block_at_height(&view, st);
    let top_line = cm::line_at(&view, top_block.from).number - 1.0;
    let anchor = find(area, top_line);

    match anchor.and_then(|a| a.el).filter(|el| el.is_connected()) {
        Some(el) => {
            let top = el.get_bounding_client_rect().top() - preview_el.get_bounding_client_rect().top()
                + scroll_top(preview_el);
            set_scroll_top(preview_el, 0f64.max(top).min(preview_scroll_height));
        }
        None => set_scroll_top(preview_el, (st / scroll_height) * preview_scroll_height),
    }
}

/// Stellt die Vorschau sofort so, dass das Element der Zeile am oberen Rand steht.
pub fn align_preview_to_line(area: Option<&AreaRef>, line: f64) {
    let Some(area) = area else { return };
    let preview_el = &area.preview_pane;
    if preview_el.offset_parent().is_none() {
        return;
    }
    let Some(el) = find(area, line).and_then(|a| a.el).filter(|el| el.is_connected()) else { return };
    let max = 0f64.max(preview_el.scroll_height() as f64 - preview_el.client_height() as f64);
    let top = el.get_bounding_client_rect().top() - preview_el.get_bounding_client_rect().top() + scroll_top(preview_el);
    set_scroll_top(preview_el, 0f64.max(top).min(max));
}

/// scrollPreviewToLine(line, area = getActiveArea())
pub fn scroll_preview_to_line(line: f64, area: Option<AreaRef>) {
    let Some(area) = area.or_else(get_active_area) else { return };
    if let Some(el) = find(&area, line).and_then(|a| a.el) {
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_behavior(web_sys::ScrollBehavior::Smooth);
        opts.set_block(web_sys::ScrollLogicalPosition::Start);
        el.scroll_into_view_with_scroll_into_view_options(&opts);
    }
}

pub fn register_sync_scroll_commands() {
    bus::register_sync("sync-scroll:editor-to-preview", |_a| {
        if let Some(area) = get_active_area() {
            sync_area(&area);
        }
        bus::ok()
    });
}
