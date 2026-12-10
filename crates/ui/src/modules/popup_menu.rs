//! Vorbild: src/modules/popup-menu.js
//! Kleines Popup-Menue fuer Viewer, Tabellen-Editor, Notebook-Baum und Reiter.
//! Eintraege: `MenuItem::Item(PopupItem)` oder `MenuItem::Sep` (JS: '-' als Trenner).
//! Untermenue: Liste gleicher Eintraege, oeffnet sich beim Darueberfahren rechts daneben.
use crate::dom::{self, document, el, on, on_capture, Listener};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, Node};

pub type Action = Rc<dyn Fn()>;

/// Menue-Eintrag (JS: { label, action, disabled, shortcut, color, submenu }).
#[derive(Clone, Default)]
pub struct PopupItem {
    pub label: String,
    pub action: Option<Action>,
    pub disabled: bool,
    pub shortcut: Option<String>,
    /// CSS-Farbe fuer das Farbfeld vor der Beschriftung
    pub color: Option<String>,
    pub submenu: Option<Vec<MenuItem>>,
}

#[derive(Clone)]
pub enum MenuItem {
    /// JS: '-'
    Sep,
    Item(PopupItem),
}

impl MenuItem {
    /// Eintrag mit Beschriftung und Aktion.
    pub fn new(label: &str, action: impl Fn() + 'static) -> Self {
        MenuItem::Item(PopupItem { label: label.to_string(), action: Some(Rc::new(action)), ..Default::default() })
    }
    /// Eintrag ohne Aktion (z. B. nur zur Anzeige oder mit Untermenue).
    pub fn label(label: &str) -> Self {
        MenuItem::Item(PopupItem { label: label.to_string(), ..Default::default() })
    }
    /// Eintrag mit Untermenue.
    pub fn with_submenu(label: &str, submenu: Vec<MenuItem>) -> Self {
        MenuItem::Item(PopupItem { label: label.to_string(), submenu: Some(submenu), ..Default::default() })
    }
    fn map(self, f: impl FnOnce(&mut PopupItem)) -> Self {
        match self {
            MenuItem::Item(mut i) => {
                f(&mut i);
                MenuItem::Item(i)
            }
            s => s,
        }
    }
    pub fn disabled(self, on: bool) -> Self {
        self.map(|i| i.disabled = on)
    }
    pub fn shortcut(self, text: &str) -> Self {
        self.map(|i| i.shortcut = Some(text.to_string()))
    }
    pub fn color(self, css: &str) -> Self {
        self.map(|i| i.color = Some(css.to_string()))
    }
    pub fn submenu(self, items: Vec<MenuItem>) -> Self {
        self.map(|i| i.submenu = Some(items))
    }
}

thread_local! {
    static CURRENT: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static SUB: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static LISTENERS: RefCell<Vec<Listener>> = RefCell::new(Vec::new());
}

fn close_sub() {
    if let Some(s) = SUB.with(|s| s.borrow_mut().take()) {
        s.remove();
    }
}

pub fn close_menu() {
    close_sub();
    if let Some(c) = CURRENT.with(|c| c.borrow_mut().take()) {
        c.remove();
        // Entfernen verzoegert: close_menu() laeuft auch aus diesen Listenern heraus.
        let ls: Vec<Listener> = LISTENERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
        if !ls.is_empty() {
            dom::set_timeout(0, move || ls.into_iter().for_each(Listener::remove));
        }
    }
}

fn contains(menu: &Option<HtmlElement>, target: &Option<web_sys::EventTarget>) -> bool {
    match (menu, target.as_ref().and_then(|t| t.dyn_ref::<Node>())) {
        (Some(m), Some(n)) => m.contains(Some(n)),
        _ => false,
    }
}

fn on_outside(e: &Event) {
    let cur = CURRENT.with(|c| c.borrow().clone());
    if cur.is_none() {
        return;
    }
    let sub = SUB.with(|s| s.borrow().clone());
    let target = e.target();
    if !contains(&cur, &target) && !(sub.is_some() && contains(&sub, &target)) {
        close_menu();
    }
}

fn on_key(e: &Event) {
    if let Some(k) = e.dyn_ref::<KeyboardEvent>() {
        if k.key() == "Escape" {
            e.stop_propagation();
            close_menu();
        }
    }
}

fn build(items: &[MenuItem], is_sub: bool) -> HtmlElement {
    let menu = el("div", if is_sub { "popup-menu popup-submenu" } else { "popup-menu" }, None);
    for item in items {
        let item = match item {
            MenuItem::Sep => {
                menu.append_child(&el("div", "popup-menu-sep", None)).unwrap();
                continue;
            }
            MenuItem::Item(i) => i,
        };
        let row = el(
            "div",
            if item.disabled { "popup-menu-item disabled" } else { "popup-menu-item" },
            None,
        );
        if let Some(color) = &item.color {
            let dot = el("span", "popup-menu-swatch", None);
            dom::set_style(&dot, "background", color);
            row.append_child(&dot).unwrap();
        }
        row.append_child(&el("span", "", Some(&item.label))).unwrap();
        if let Some(sc) = &item.shortcut {
            row.append_child(&el("span", "popup-menu-shortcut", Some(sc))).unwrap();
        }
        match (&item.submenu, item.disabled) {
            (Some(sub_items), false) => {
                dom::add_class(&row, "has-sub");
                row.append_child(&el("span", "popup-menu-shortcut", Some("\u{25b8}"))).unwrap();
                for ev in ["mouseenter", "click"] {
                    let anchor = row.clone();
                    let sub_items = sub_items.clone();
                    on(&row, ev, move |_| open_sub(&anchor, &sub_items));
                }
            }
            _ => {
                if !is_sub {
                    on(&row, "mouseenter", |_| close_sub());
                }
                if !item.disabled {
                    let action = item.action.clone();
                    on(&row, "click", move |_| {
                        close_menu();
                        if let Some(a) = &action {
                            a();
                        }
                    });
                }
            }
        }
        menu.append_child(&row).unwrap();
    }
    menu
}

fn inner_size() -> (f64, f64) {
    let w = dom::window();
    (
        w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0),
        w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0),
    )
}

fn open_sub(anchor: &HtmlElement, items: &[MenuItem]) {
    close_sub();
    let menu = build(items, true);
    let r = anchor.get_bounding_client_rect();
    dom::set_style(&menu, "left", &format!("{}px", r.right() - 2.0));
    dom::set_style(&menu, "top", &format!("{}px", r.top() - 4.0));
    dom::body().append_child(&menu).unwrap();
    let rect = menu.get_bounding_client_rect();
    let (iw, ih) = inner_size();
    if rect.right() > iw {
        dom::set_style(&menu, "left", &format!("{}px", (r.left() - rect.width() + 2.0).max(0.0)));
    }
    if rect.bottom() > ih {
        dom::set_style(&menu, "top", &format!("{}px", (ih - rect.height() - 4.0).max(0.0)));
    }
    SUB.with(|s| *s.borrow_mut() = Some(menu));
}

/// Zeigt ein Menue an der Stelle (x, y) und liefert das Menue-Element.
pub fn show_menu(items: &[MenuItem], x: f64, y: f64) -> HtmlElement {
    close_menu();
    let menu = build(items, false);
    dom::set_style(&menu, "left", &format!("{x}px"));
    dom::set_style(&menu, "top", &format!("{y}px"));
    dom::body().append_child(&menu).unwrap();
    let rect = menu.get_bounding_client_rect();
    let (iw, ih) = inner_size();
    if rect.right() > iw {
        dom::set_style(&menu, "left", &format!("{}px", (iw - rect.width() - 4.0).max(0.0)));
    }
    if rect.bottom() > ih {
        dom::set_style(&menu, "top", &format!("{}px", (ih - rect.height() - 4.0).max(0.0)));
    }
    CURRENT.with(|c| *c.borrow_mut() = Some(menu.clone()));
    dom::set_timeout(0, || {
        // JS: addEventListener mit denselben Funktionen ist idempotent.
        let old: Vec<Listener> = LISTENERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
        old.into_iter().for_each(Listener::remove);
        let a = on_capture(&document(), "mousedown", |e| on_outside(&e));
        let b = on_capture(&document(), "keydown", |e| on_key(&e));
        LISTENERS.with(|l| l.borrow_mut().extend([a, b]));
    });
    menu
}

/// Zeigt ein Menue unterhalb eines Elements.
pub fn show_menu_at(anchor: &Element, items: &[MenuItem]) -> HtmlElement {
    let r = anchor.get_bounding_client_rect();
    show_menu(items, r.left(), r.bottom() + 2.0)
}

