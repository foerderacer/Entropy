//! Vorbild: src/modules/md-header.js
//!
//! Kopfzeile fuer Markdown- und Text-Tabs eines Datei-Bereichs, im Design der
//! Viewer-Kopfzeile: links Dateiname, rechts die Menues, die nur fuer Markdown
//! gelten. Darunter sitzt die Markdown-Leiste (icon_toolbar.rs). Bei PDF- und
//! Tabellen-Tabs blendet das Stylesheet beide aus (Klasse viewer-active am Bereich).
use crate::area_registry::{get_active_area, AreaRef, MdHeaderApi, TabRef};
use crate::bus;
use crate::dom::{self, el};
use crate::modules::bar_overflow::{setup_bar_overflow, OverflowItem};
use crate::modules::file_open::show_open_with_menu;
use crate::modules::popup_menu::{show_menu_at, MenuItem};
use entropy_core::menus::{md_menus, MenuEntry};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use web_sys::HtmlElement;

const SPLIT_RATIOS: [f64; 3] = [50.0, 34.0, 66.0];

pub fn create_md_header(area: &AreaRef) {
    let header = area.header.clone();
    dom::add_class(&header, "viewer-bar");
    let title_el = el("span", "viewer-title", Some(""));
    let _ = header.append_child(&title_el);
    let _ = header.append_child(&el("span", "viewer-spacer", None));
    let active_tab: Rc<RefCell<Option<TabRef>>> = Rc::new(RefCell::new(None));

    let mut overflow: Vec<OverflowItem> = Vec::new();
    // JS MD_MENUS
    for group in md_menus() {
        let btn = el("button", "sheet-btn", Some(&format!("{} ▾", group.label)));
        dom::on(&btn, "mousedown", |e| e.prevent_default());
        let items = Rc::new(group.items);
        let b = btn.clone();
        let it = items.clone();
        dom::on(&btn, "click", move |_| {
            let items = &it;
            let entries: Vec<MenuItem> = items.iter().map(to_menu_item).collect();
            show_menu_at(&b, &entries);
        });
        let _ = header.append_child(&btn);
        let label = group.label;
        overflow.push(OverflowItem {
            el: btn,
            menu_item: Rc::new(move |_anchor: &HtmlElement| {
                MenuItem::with_submenu(&label, items.iter().map(to_menu_item).collect())
            }),
        });
    }

    let show_open_with: Rc<dyn Fn(&HtmlElement)> = {
        let active_tab = active_tab.clone();
        Rc::new(move |anchor: &HtmlElement| {
            let r = anchor.get_bounding_client_rect();
            let path = active_tab.borrow().as_ref().and_then(|t| t.path()).filter(|p| !p.is_empty());
            match path {
                Some(path) => {
                    let (x, y) = (r.left(), r.bottom() + 2.0);
                    wasm_bindgen_futures::spawn_local(async move {
                        show_open_with_menu(&path, x, y).await;
                    });
                }
                None => {
                    show_menu_at(anchor, &[MenuItem::label("Datei ist noch nicht gespeichert").disabled(true)]);
                }
            }
        })
    };
    let open_with = el("button", "sheet-btn", Some("Oeffnen mit ▾"));
    open_with.set_title("In einem anderen Programm oeffnen");
    {
        let f = show_open_with.clone();
        let ow = open_with.clone();
        dom::on(&open_with, "click", move |_| f(&ow));
    }
    let _ = header.append_child(&open_with);
    {
        let f = show_open_with.clone();
        overflow.push(OverflowItem {
            el: open_with,
            menu_item: Rc::new(move |anchor: &HtmlElement| {
                let f = f.clone();
                let anchor = anchor.clone();
                MenuItem::new("Oeffnen mit", move || f(&anchor))
            }),
        });
    }
    let fit = setup_bar_overflow(&header, overflow);

    let t = title_el.clone();
    let at = active_tab.clone();
    area.h.borrow_mut().md_header = Some(Rc::new(MdHeaderApi {
        update: Rc::new(move |tab: Option<TabRef>| {
            let (name, path, dirty) = match &tab {
                Some(tab) => {
                    let d = tab.d.borrow();
                    (d.name.clone(), d.meta.path.clone().unwrap_or_default(), d.dirty)
                }
                None => (String::new(), String::new(), false),
            };
            *at.borrow_mut() = tab;
            t.set_text_content(Some(&name));
            // tab?.meta?.path || tab?.name || ''
            t.set_title(if !path.is_empty() { &path } else { &name });
            dom::toggle_class(&t, "dirty", dirty);
            fit.refresh();
        }),
        set_dirty: Rc::new(move |dirty: bool| dom::toggle_class(&title_el, "dirty", dirty)),
    }));

    let split_index = Rc::new(Cell::new(0usize));
    let weak = Rc::downgrade(area);
    area.h.borrow_mut().cycle_split = Some(Rc::new(move || {
        let i = (split_index.get() + 1) % SPLIT_RATIOS.len();
        split_index.set(i);
        if let Some(f) = weak.upgrade().and_then(|a| a.hook_set_split()) {
            f(SPLIT_RATIOS[i], true);
        }
    }));
}

pub fn register_md_header_commands() {
    bus::register_sync("view:cycle-split", |_a| {
        if let Some(f) = get_active_area().and_then(|a| a.hook_cycle_split()) {
            f();
        }
        bus::ok()
    });
}

fn to_menu_item(item: &MenuEntry) -> MenuItem {
    match item {
        MenuEntry::Separator => MenuItem::Sep,
        MenuEntry::Item(it) => {
            let cmd = it.cmd.clone();
            let disabled = !bus::has(&cmd);
            let mut m = MenuItem::new(&it.label, move || {
                let cmd = cmd.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Err(err) = bus::execute(&cmd, vec![]).await {
                        web_sys::console::error_1(&err);
                    }
                });
            })
            .disabled(disabled);
            if let Some(sc) = &it.shortcut {
                m = m.shortcut(sc);
            }
            m
        }
        // Kommen in MD_MENUS nicht vor; JS haette { label, disabled: !has(undefined) } erzeugt.
        MenuEntry::Heading { label } | MenuEntry::Submenu { label, .. } => MenuItem::label(label).disabled(true),
    }
}
