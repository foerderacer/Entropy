//! Vorbild: src/modules/status-bar.js
//!
//! Fussleiste eines Datei-Bereichs: Zoom, Thema, Ansichtsmodus, Content,
//! Nummerierung und die Zaehler der Datei. Die Markdown-Teile blendet das
//! Stylesheet bei PDF und Tabellen aus (Klasse foot-md).
use crate::area_registry::{get_active_area, AreaRef, FooterApi};
use crate::bus;
use crate::dom::{self, el};
use entropy_core::stats::{compute_stats, Stats};
use entropy_core::status_bar_model::{mode_label, next_view_mode, stats_texts, zoom_text};
use entropy_core::zoom_model::step_zoom;
use std::rc::Rc;
use web_sys::{Event, HtmlElement};

fn button(cls: &str, text: &str, title: &str, on_click: impl FnMut(Event) + 'static) -> HtmlElement {
    let b = el("button", cls, Some(text));
    b.set_title(title);
    dom::on(&b, "click", on_click);
    b
}

fn cmd_if_present(cmd: &'static str) -> impl FnMut(Event) + 'static {
    move |_| {
        if bus::has(cmd) {
            bus::fire(cmd, vec![]);
        }
    }
}

pub fn create_footer(area: &AreaRef) {
    let bar = &area.foot;

    let left = dom::div("status-left");

    let weak = Rc::downgrade(area);
    let zoom_btn = button("sb-zoom", "100%", "Zoom: Linksklick hinein, Rechtsklick hinaus (Strg+Mausrad)", move |_| {
        let Some(area) = weak.upgrade() else { return };
        let z = area.s.borrow().zoom;
        if let Some(f) = area.hook_set_zoom() {
            f(step_zoom(z, 1.0) as f64, true, None);
        }
    });
    let weak = Rc::downgrade(area);
    dom::on(&zoom_btn, "contextmenu", move |e| {
        e.prevent_default();
        e.stop_propagation();
        let Some(area) = weak.upgrade() else { return };
        let z = area.s.borrow().zoom;
        if let Some(f) = area.hook_set_zoom() {
            f(step_zoom(z, -1.0) as f64, true, None);
        }
    });
    let _ = left.append_child(&zoom_btn);

    let theme_btn = button("sb-theme foot-md", "Theme", "Thema einstellen", cmd_if_present("theme:open-settings"));
    let weak = Rc::downgrade(area);
    let mode_btn = button("sb-split foot-md", "Geteilt", "Ansichtsmodus", move |_| {
        let Some(area) = weak.upgrade() else { return };
        let next = next_view_mode(&area.view_mode());
        if let Some(f) = area.hook_set_view_mode() {
            f(next);
        }
    });
    let toc_btn = button("sb-toc foot-md", "Content", "Content ein-/ausblenden", cmd_if_present("toc:toggle"));
    let outline_btn = button("sb-outline foot-md", "1.1", "Nummerierung", cmd_if_present("outline:toggle"));
    for b in [&theme_btn, &mode_btn, &toc_btn, &outline_btn] {
        let _ = left.append_child(b);
    }

    let right = dom::div("status-right foot-md");
    let lines = el("span", "", None);
    let words = el("span", "", None);
    let chars = el("span", "", None);
    for s in [&lines, &words, &chars] {
        let _ = right.append_child(s);
    }

    let _ = bar.append_child(&left);
    let _ = bar.append_child(&right);

    let set_stats: Rc<dyn Fn(Stats)> = Rc::new(move |s: Stats| {
        let [l, w, c] = stats_texts(&s);
        lines.set_text_content(Some(&l));
        words.set_text_content(Some(&w));
        chars.set_text_content(Some(&c));
    });
    set_stats(Stats { lines: 0, words: 0, chars: 0 });

    let ss = set_stats.clone();
    area.h.borrow_mut().footer = Some(Rc::new(FooterApi {
        set_zoom: Rc::new(move |pct: f64| zoom_btn.set_text_content(Some(&zoom_text(pct)))),
        set_mode: Rc::new(move |mode: &str| mode_btn.set_text_content(Some(mode_label(mode)))),
        set_stats,
        set_content: Rc::new(move |content: &str| ss(compute_stats(content))),
    }));
}

pub fn register_status_commands() {
    bus::register_sync("status:update", |a| {
        let Some(content) = bus::arg_str(&a, 0) else { return bus::ok() };
        if let Some(f) = get_active_area().and_then(|a| a.hook_footer()) {
            (f.set_content)(&content);
        }
        bus::ok()
    });
}
