//! Vorbild: src/modules/toolbar.js
//! Oberes Menue (nur allgemeine Funktionen aus entropy_core::menus) + Menue "Plugins"
//! (register_extra_group, flach oder Untermenues) + globale Tastenkuerzel.
//! Markdown-Kuerzel wirken nur bei aktivem Markdown-Tab (is_md_only_command).
use crate::area_registry::get_active_area;
use crate::bus::{self, execute, has};
use crate::dom::{self, document, el, on};
use crate::modules::shortcuts::find_shortcut;
use crate::settings::get_str;
use entropy_core::menus::{self as core_menus, MenuEntry, PluginGroup, PluginMenuStyle};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Event, HtmlElement, KeyboardEvent};

/// Gruppe einer Erweiterung fuer das Menue "Plugins" (JS: { label, items }).
/// ABWEICHUNG: Eintraege der Erweiterungen sind (wie in entropy_core::menus) reine Befehlseintraege
/// (`cmd`); JS-Eintraege mit `action` oder `disabled` gibt es nicht. Erweiterungen registrieren dafuer
/// einen Befehl am Bus.
pub type ExtraGroup = PluginGroup;

thread_local! {
    static TOOLBAR_EL: RefCell<Option<HtmlElement>> = RefCell::new(None);
    // Erweiterungen melden hier ihre Gruppe an. Sie erscheinen nicht als eigenes Menue, sondern im Menue
    // "Plugins" neben Extras. Darstellung laut Einstellung "pluginMenuStyle": 'flat' (Ueberschrift +
    // Eintraege, Standard) oder 'submenu' (je Erweiterung ein Untermenue).
    static EXTRA_GROUPS: RefCell<Vec<ExtraGroup>> = RefCell::new(Vec::new());
    static CLICK_CLOSE_INSTALLED: Cell<bool> = Cell::new(false);
}

pub fn register_extra_group(group: ExtraGroup) {
    EXTRA_GROUPS.with(|g| {
        let mut g = g.borrow_mut();
        match g.iter().position(|x| x.label == group.label) {
            Some(i) => g[i] = group,
            None => g.push(group),
        }
    });
    if TOOLBAR_EL.with(|t| t.borrow().is_some()) {
        render();
    }
}

pub fn unregister_extra_group(label: &str) {
    let removed = EXTRA_GROUPS.with(|g| {
        let mut g = g.borrow_mut();
        match g.iter().position(|x| x.label == label) {
            Some(i) => {
                g.remove(i);
                true
            }
            None => false,
        }
    });
    if removed && TOOLBAR_EL.with(|t| t.borrow().is_some()) {
        render();
    }
}

pub fn init_toolbar(container: &HtmlElement) {
    TOOLBAR_EL.with(|t| *t.borrow_mut() = Some(container.clone()));
    bus::register_sync("toolbar:refresh", |_a| {
        render();
        bus::ok()
    });
    render();
    on(&document(), "keydown", handle_keydown);
    // JS: document.addEventListener('click', closeAllMenus) auf Modulebene
    if !CLICK_CLOSE_INSTALLED.with(|c| c.replace(true)) {
        on(&document(), "click", |_| close_all_menus());
    }
}

fn handle_keydown(e: Event) {
    let Some(k) = e.dyn_ref::<KeyboardEvent>() else { return };
    let Some(sc) = find_shortcut(&k.key(), k.ctrl_key() || k.meta_key(), k.shift_key(), k.alt_key()) else {
        return;
    };
    // Markdown-Kuerzel wirken nur, wenn ein Markdown-Tab aktiv ist
    if core_menus::is_md_only_command(sc.cmd)
        && get_active_area().map(|a| a.s.borrow().viewer_shown).unwrap_or(false)
    {
        return;
    }
    e.prevent_default();
    let cmd = sc.cmd;
    spawn_local(async move { dispatch_shortcut(cmd).await });
}

async fn dispatch_shortcut(cmd: &str) {
    if cmd == "cycle-tab-forward" || cmd == "cycle-tab-backward" {
        let Ok(tabs) = execute("tabs:list", bus::Args::new()).await else { return };
        let tabs: Vec<JsValue> = js_sys::Array::from(&tabs).iter().collect();
        if tabs.len() < 2 {
            return;
        }
        let active_idx = tabs.iter().position(|t| dom::get(t, "active").is_truthy()).map(|i| i as i64).unwrap_or(-1);
        let dir: i64 = if cmd == "cycle-tab-forward" { 1 } else { -1 };
        let n = tabs.len() as i64;
        let next = &tabs[((active_idx + dir + n) % n) as usize];
        let _ = execute("tabs:activate", vec![dom::get(next, "id")]).await;
    } else if cmd == "close-active-tab" {
        if let Ok(tab) = execute("tabs:get-active", bus::Args::new()).await {
            if tab.is_truthy() {
                let _ = execute("tabs:close", vec![dom::get(&tab, "id")]).await;
            }
        }
    } else if has(cmd) {
        let _ = execute(cmd, bus::Args::new()).await;
    }
}

fn render() {
    let Some(toolbar_el) = TOOLBAR_EL.with(|t| t.borrow().clone()) else { return };
    toolbar_el.set_inner_html("");

    for group in core_menus::global_menus() {
        toolbar_el.append_child(&create_dropdown(&group.label, &group.items)).unwrap();
    }
    toolbar_el.append_child(&create_dropdown(core_menus::PLUGIN_MENU_LABEL, &plugin_items())).unwrap();
}

fn plugin_items() -> Vec<MenuEntry> {
    let groups = EXTRA_GROUPS.with(|g| g.borrow().clone());
    let style = if get_str("pluginMenuStyle") == "submenu" { PluginMenuStyle::Submenu } else { PluginMenuStyle::Flat };
    core_menus::build_plugin_items(&groups, style)
}

fn create_dropdown(label: &str, items: &[MenuEntry]) -> HtmlElement {
    let container = el("div", "toolbar-dropdown", None);

    let trigger = el("button", "toolbar-trigger", Some(label));
    container.append_child(&trigger).unwrap();

    let menu = el("div", "toolbar-menu", None);
    fill_menu(&menu, items);

    {
        let container = container.clone();
        on(&trigger, "click", move |e: Event| {
            e.stop_propagation();
            let was_open = dom::has_class(&container, "open");
            close_all_menus();
            if !was_open {
                dom::add_class(&container, "open");
            }
        });
    }

    container.append_child(&menu).unwrap();
    container
}

fn fill_menu(menu: &HtmlElement, items: &[MenuEntry]) {
    for item in items {
        match item {
            MenuEntry::Separator => {
                menu.append_child(&el("div", "toolbar-menu-separator", None)).unwrap();
            }
            MenuEntry::Heading { label } => {
                menu.append_child(&el("div", "toolbar-menu-heading", Some(label))).unwrap();
            }
            MenuEntry::Submenu { label, items } => {
                let row = el("div", "toolbar-menu-item toolbar-menu-parent", None);
                row.append_child(&el("span", "", Some(label))).unwrap();
                row.append_child(&el("span", "toolbar-shortcut", Some("\u{25b8}"))).unwrap();
                let sub = el("div", "toolbar-menu toolbar-submenu", None);
                fill_menu(&sub, items);
                row.append_child(&sub).unwrap();
                on(&row, "click", |e: Event| e.stop_propagation());
                menu.append_child(&row).unwrap();
            }
            MenuEntry::Item(entry) => {
                let cls = if entry.indent { "toolbar-menu-item toolbar-menu-item-indent" } else { "toolbar-menu-item" };
                let row = el("div", cls, None);
                row.append_child(&el("span", "", Some(&entry.label))).unwrap();

                if let Some(sc) = &entry.shortcut {
                    row.append_child(&el("span", "toolbar-shortcut", Some(sc))).unwrap();
                }

                let cmd = entry.cmd.clone();
                on(&row, "click", move |e: Event| {
                    e.stop_propagation();
                    close_all_menus();
                    let cmd = cmd.clone();
                    spawn_local(async move {
                        if has(&cmd) {
                            let _ = execute(&cmd, bus::Args::new()).await;
                        }
                    });
                });

                menu.append_child(&row).unwrap();
            }
        }
    }
}

fn close_all_menus() {
    for e in dom::query_all_doc(".toolbar-dropdown.open") {
        dom::remove_class(&e, "open");
    }
}
