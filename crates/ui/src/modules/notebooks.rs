//! Vorbild: src/modules/notebooks.js
//! Seitenpanel mit Notebooks und Ordnerbaum, Live-Abgleich der angezeigten Ordner.
//! Reine Hilfen: `entropy_core::notebooks`; Datenmodell: `entropy_core::notebook_model`.
use crate::area_registry::dock_api;
use crate::dom::{self, shared, Shared};
use crate::modules::dialogs::show_message;
use crate::modules::dock::{begin_file_drag, begin_notebooks_drag, refresh_units, set_unit};
use crate::modules::popup_menu::{show_menu, show_menu_at, MenuItem};
use crate::settings::{get_setting, set_setting};
use crate::{args, bus, ipc};
use entropy_core::file_types::{base_name, dir_name, file_icon, is_hidden_entry, join_path, sort_entries, SortableEntry};
use entropy_core::notebook_model::{add_entry, migrate_notebooks, ordered_entries, remove_entry, Entry, EntryKind, Notebook};
use entropy_core::notebooks::{is_expanded, name_taken, push_pending, set_expanded as set_expanded_in};
use futures::future::LocalBoxFuture;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, KeyboardEvent, MouseEvent};

struct WatchHandle {
    cancelled: Rc<Cell<bool>>,
    unwatch: Rc<RefCell<Option<ipc::Unwatch>>>,
}

#[derive(Default)]
struct State {
    panel: Option<HtmlElement>,
    visible: bool,
    expanded: Option<Vec<String>>,
    watchers: HashMap<String, WatchHandle>,
    refresh_timer: Option<i32>,
    render_token: u32,
}

thread_local! {
    static STATE: Shared<State> = shared(State::default());
}

fn st() -> Shared<State> {
    STATE.with(|s| s.clone())
}

fn visible() -> bool {
    st().borrow().visible
}

fn arg_index(a: &bus::Args, i: usize) -> usize {
    bus::arg_f64(a, i).map(|f| f as usize).unwrap_or(usize::MAX)
}

pub fn init_notebooks() {
    bus::register("notebooks:toggle", |_| async move {
        let now = {
            let s = st();
            let mut s = s.borrow_mut();
            s.visible = !s.visible;
            s.visible
        };
        if now {
            show_panel();
        } else {
            hide_panel();
        }
        set_setting("notebooksVisible", json!(now));
        bus::ok()
    });

    bus::register("notebooks:set-side", |a| async move {
        let side = if bus::arg_str(&a, 0).as_deref() == Some("right") { "right" } else { "left" };
        set_setting("notebookSide", json!(side));
        if visible() {
            hide_panel();
            show_panel();
        }
        refresh_units();
        bus::ok()
    });

    // Panel so wiederherstellen, wie es beim Beenden war
    if is_true(&get_setting("notebooksVisible")) {
        st().borrow_mut().visible = true;
        show_panel();
    }

    bus::register("notebooks:create", |a| async move {
        let name = bus::arg_str(&a, 0).unwrap_or_default();
        let entries: Vec<Entry> = dom::from_js(&bus::arg(&a, 1)).unwrap_or_default();
        let mut nbs = get_notebooks();
        let mut nb = Notebook { name: name.clone(), entries: Vec::new() };
        for e in &entries {
            add_entry(&mut nb, e.kind, &e.path);
        }
        nbs.push(nb);
        save_notebooks(&nbs);
        set_expanded(&format!("nb:{name}"), true);
        if visible() {
            render_list();
        }
        bus::ok()
    });

    bus::register("notebooks:delete", |a| async move {
        let index = arg_index(&a, 0);
        let mut nbs = get_notebooks();
        if index < nbs.len() {
            nbs.remove(index);
        }
        save_notebooks(&nbs);
        if visible() {
            render_list();
        }
        bus::ok()
    });

    bus::register("notebooks:add-file", |a| async move {
        add_to_notebook(arg_index(&a, 0), EntryKind::File, &bus::arg_str(&a, 1).unwrap_or_default());
        bus::ok()
    });

    bus::register("notebooks:add-folder", |a| async move {
        add_to_notebook(arg_index(&a, 0), EntryKind::Folder, &bus::arg_str(&a, 1).unwrap_or_default());
        bus::ok()
    });

    bus::register("notebooks:remove-entry", |a| async move {
        let (nb_index, entry_index) = (arg_index(&a, 0), arg_index(&a, 1));
        let mut nbs = get_notebooks();
        if let Some(nb) = nbs.get_mut(nb_index) {
            if entry_index < nb.entries.len() {
                remove_entry(nb, entry_index);
            }
            save_notebooks(&nbs);
            if visible() {
                render_list();
            }
        }
        bus::ok()
    });

    // Alter Befehlsname bleibt erhalten
    bus::register("notebooks:remove-file", |a| async move {
        bus::execute("notebooks:remove-entry", args![bus::arg_f64(&a, 0).unwrap_or(f64::NAN), bus::arg_f64(&a, 1).unwrap_or(f64::NAN)]).await?;
        bus::ok()
    });

    bus::register("notebooks:open-all", |a| async move {
        let nbs = get_notebooks();
        let Some(nb) = nbs.get(arg_index(&a, 0)) else { return bus::ok() };
        for entry in &nb.entries {
            if entry.kind != EntryKind::File {
                continue;
            }
            open_file(&entry.path).await;
        }
        bus::ok()
    });

    bus::register("notebooks:refresh", |_| async move {
        if visible() {
            render_list();
        }
        bus::ok()
    });
}

fn is_true(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn add_to_notebook(nb_index: usize, kind: EntryKind, path: &str) {
    let mut nbs = get_notebooks();
    let Some(nb) = nbs.get_mut(nb_index) else { return };
    if add_entry(nb, kind, path) {
        let name = nb.name.clone();
        save_notebooks(&nbs);
        if kind == EntryKind::Folder {
            set_expanded(&format!("dir:{path}"), true);
        }
        set_expanded(&format!("nb:{name}"), true);
        if visible() {
            render_list();
        }
    }
}

fn get_notebooks() -> Vec<Notebook> {
    migrate_notebooks(&get_setting("notebooks"))
}

fn save_notebooks(nbs: &[Notebook]) {
    set_setting("notebooks", serde_json::to_value(nbs).unwrap_or(Value::Null));
}

// ---------- Aufklapp-Zustand ----------

fn with_expanded<R>(f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    let s = st();
    let mut s = s.borrow_mut();
    if s.expanded.is_none() {
        let list: Vec<String> = match get_setting("notebooksExpanded") {
            Value::Array(a) => a.iter().filter_map(|v| v.as_str().map(|x| x.to_string())).collect(),
            _ => Vec::new(),
        };
        s.expanded = Some(list);
    }
    f(s.expanded.as_mut().unwrap())
}

fn is_expanded_id(id: &str) -> bool {
    with_expanded(|l| is_expanded(l, id))
}

fn set_expanded(id: &str, on: bool) {
    let list = with_expanded(|l| {
        set_expanded_in(l, id, on);
        l.clone()
    });
    set_setting("notebooksExpanded", json!(list));
}

// ---------- Panel ----------

fn is_target(ev: &Event, el: &HtmlElement) -> bool {
    ev.target()
        .map(|t| {
            let a: &JsValue = t.as_ref();
            let b: &JsValue = el.as_ref();
            a == b
        })
        .unwrap_or(false)
}

fn show_panel() {
    let side = if get_setting("notebookSide").as_str() == Some("right") { "right" } else { "left" };

    let panel = dom::el("div", &format!("side-panel notebooks-panel notebooks-{side}"), None);
    panel.set_id("notebooks-panel");

    let header = dom::el("div", "side-panel-header", None);
    header.set_inner_html("<span>Notebooks</span>");
    // Kopfzeile ziehen: Notebooks an den linken oder rechten Rand (Seite wird gemerkt)
    dom::on(&header, "mousedown", |e: Event| {
        if dom::closest(&e.target().map(JsValue::from).unwrap_or(JsValue::NULL), "button").is_some() {
            return;
        }
        if let Ok(me) = e.dyn_into::<MouseEvent>() {
            begin_notebooks_drag(&me);
        }
    });

    let header_btns = dom::div("");
    dom::set_style(&header_btns, "display", "flex");
    dom::set_style(&header_btns, "gap", "4px");

    let add_btn = dom::el("button", "side-panel-close", Some("+"));
    add_btn.set_title("Neues Notebook");
    dom::on(&add_btn, "click", |_| prompt_create_notebook());

    let close_btn = dom::el("button", "side-panel-close", Some("×"));
    dom::on(&close_btn, "click", |_| bus::fire("notebooks:toggle", args![]));

    let _ = header_btns.append_child(&add_btn);
    let _ = header_btns.append_child(&close_btn);
    let _ = header.append_child(&header_btns);
    let _ = panel.append_child(&header);

    let list_el = dom::el("div", "notebooks-list", None);
    dom::set_attr(&list_el, "style", "overflow-y:auto;flex:1;");
    let _ = panel.append_child(&list_el);

    st().borrow_mut().panel = Some(panel.clone());
    set_unit("notebooks", Some(panel.clone()));
    bus::fire("theme:apply-panels", args![]);
    render_list();
}

fn hide_panel() {
    let had = st().borrow_mut().panel.take().is_some();
    if had {
        set_unit("notebooks", None);
    }
    sync_watchers(HashSet::new());
}

fn render_list() {
    wasm_bindgen_futures::spawn_local(render_list_async());
}

fn text_div(class: &str, text: &str) -> HtmlElement {
    dom::el("div", class, Some(text))
}

async fn render_list_async() {
    let Some(panel) = st().borrow().panel.clone() else { return };
    let Some(list_el) = dom::query(&panel, ".notebooks-list") else { return };
    let token = {
        let s = st();
        let mut s = s.borrow_mut();
        s.render_token += 1;
        s.render_token
    };
    let current = |t: u32| st().borrow().render_token == t;
    let scroll_top = list_el.scroll_top();
    let frag = dom::document().create_document_fragment();
    let watch_dirs: Shared<HashSet<String>> = shared(HashSet::new());

    let nbs = get_notebooks();

    if nbs.is_empty() {
        let empty = text_div("toc-empty", "Keine Notebooks. Klicke + zum Erstellen.");
        list_el.replace_children_with_node_1(&empty);
        sync_watchers(HashSet::new());
        return;
    }

    for (ni, nb) in nbs.iter().enumerate() {
        let nb_el = dom::el("div", &format!("notebook-item{}", if is_expanded_id(&format!("nb:{}", nb.name)) { " expanded" } else { "" }), None);

        let nb_header = dom::el("div", "notebook-header", None);
        {
            let nb_el = nb_el.clone();
            let id = format!("nb:{}", nb.name);
            dom::on(&nb_header, "click", move |_| {
                dom::toggle_class(&nb_el, "expanded", !dom::has_class(&nb_el, "expanded"));
                set_expanded(&id, dom::has_class(&nb_el, "expanded"));
            });
        }

        let arrow = dom::el("span", "notebook-arrow", Some("▸"));
        let name_span = dom::el("span", "notebook-name", Some(&nb.name));

        let nb_actions = dom::el("span", "notebook-actions", None);
        dom::on(&nb_actions, "click", |e: Event| e.stop_propagation());

        let open_btn = dom::el("button", "", Some("▶"));
        open_btn.set_title("Alle Dateien oeffnen");
        dom::on(&open_btn, "click", move |_| bus::fire("notebooks:open-all", args![ni as f64]));

        let add_file_btn = dom::el("button", "", Some("+"));
        add_file_btn.set_title("Datei oder Ordner hinzufuegen");
        {
            let anchor = add_file_btn.clone();
            dom::on(&add_file_btn, "click", move |_| {
                show_menu_at(
                    &anchor,
                    &[
                        MenuItem::new("Dateien hinzufuegen ...", move || prompt_add(ni, EntryKind::File)),
                        MenuItem::new("Ordner hinzufuegen ...", move || prompt_add(ni, EntryKind::Folder)),
                    ],
                );
            });
        }

        let del_nb_btn = dom::el("button", "", Some("×"));
        del_nb_btn.set_title("Notebook loeschen");
        {
            let name = nb.name.clone();
            dom::on(&del_nb_btn, "click", move |_| {
                let msg = format!("Notebook \"{name}\" loeschen? Die Dateien auf der Platte bleiben erhalten.");
                if dom::window().confirm_with_message(&msg).unwrap_or(false) {
                    bus::fire("notebooks:delete", args![ni as f64]);
                }
            });
        }

        let _ = nb_actions.append_child(&open_btn);
        let _ = nb_actions.append_child(&add_file_btn);
        let _ = nb_actions.append_child(&del_nb_btn);
        let _ = nb_header.append_child(&arrow);
        let _ = nb_header.append_child(&name_span);
        let _ = nb_header.append_child(&nb_actions);
        let _ = nb_el.append_child(&nb_header);

        let files_el = dom::el("div", "notebook-files", None);
        if nb.entries.is_empty() {
            let _ = files_el.append_child(&text_div("notebook-empty", "Leer – ueber + Dateien oder Ordner hinzufuegen."));
        }
        for entry in ordered_entries(nb) {
            let index = entry.index;
            let remove: Rc<dyn Fn()> = Rc::new(move || bus::fire("notebooks:remove-entry", args![ni as f64, index as f64]));
            if entry.kind == EntryKind::Folder {
                render_folder(files_el.clone(), entry.path.clone(), 0, watch_dirs.clone(), Some(remove)).await;
            } else {
                let _ = files_el.append_child(&file_row(&entry.path, 0, Some(remove)));
            }
            if !current(token) {
                return;
            }
        }
        let _ = nb_el.append_child(&files_el);
        let _ = frag.append_child(&nb_el);
    }

    if !current(token) {
        return;
    }
    list_el.replace_children_with_node_1(&frag);
    list_el.set_scroll_top(scroll_top);
    let dirs = watch_dirs.borrow().clone();
    sync_watchers(dirs);
}

fn indent(row: &HtmlElement, depth: u32) {
    dom::set_style(row, "padding-left", &format!("{}px", 8 + depth * 14));
}

fn file_row(path: &str, depth: u32, on_remove: Option<Rc<dyn Fn()>>) -> HtmlElement {
    let row = dom::el("div", "notebook-file", None);
    indent(&row, depth);
    let icon = dom::el("span", "notebook-icon", Some(file_icon(path)));
    let name = dom::el("span", "notebook-file-name", Some(base_name(path)));
    name.set_title(path);
    let _ = row.append_child(&icon);
    let _ = row.append_child(&name);
    if let Some(on_remove) = on_remove.clone() {
        let remove_btn = dom::el("button", "", Some("×"));
        remove_btn.set_title("Aus Notebook entfernen");
        dom::on(&remove_btn, "click", move |e: Event| {
            e.stop_propagation();
            on_remove();
        });
        let _ = row.append_child(&remove_btn);
    }
    {
        let path = path.to_string();
        dom::on(&row, "click", move |_| {
            // Ziehen endete hier: nichts oeffnen
            if let Some(api) = dock_api() {
                if (api.consume_drag_flag)() {
                    return;
                }
            }
            let path = path.clone();
            wasm_bindgen_futures::spawn_local(async move { open_file(&path).await });
        });
    }
    // Datei ziehen: in die Reiterleiste, die Mitte oder an einen Rand eines Bereichs
    {
        let path = path.to_string();
        dom::on(&row, "mousedown", move |e: Event| {
            if dom::closest(&e.target().map(JsValue::from).unwrap_or(JsValue::NULL), "button").is_some() {
                return;
            }
            if let Ok(me) = e.dyn_into::<MouseEvent>() {
                begin_file_drag(&me, &path);
            }
        });
    }
    {
        let path = path.to_string();
        dom::on(&row, "contextmenu", move |e: Event| {
            e.prevent_default();
            let (x, y) = e.dyn_ref::<MouseEvent>().map(|m| (m.client_x(), m.client_y())).unwrap_or((0, 0));
            let p1 = path.clone();
            let p2 = path.clone();
            let p3 = path.clone();
            let mut items = vec![
                MenuItem::new("Oeffnen", move || {
                    let p = p1.clone();
                    wasm_bindgen_futures::spawn_local(async move { open_file(&p).await });
                }),
                MenuItem::new("Oeffnen mit ...", move || bus::fire("files:open-with", args![p2.clone(), x as f64, y as f64])),
                MenuItem::new("Ordner im Dateimanager zeigen", move || bus::fire("files:reveal", args![p3.clone()])),
            ];
            if let Some(rm) = on_remove.clone() {
                items.push(MenuItem::Sep);
                items.push(MenuItem::new("Aus Notebook entfernen", move || rm()));
            }
            show_menu(&items, x as f64, y as f64);
        });
    }
    row
}

struct DirItem(ipc::DirEntry);
impl SortableEntry for DirItem {
    fn name(&self) -> &str {
        &self.0.name
    }
    fn is_directory(&self) -> bool {
        self.0.is_directory
    }
}

async fn read_dir_sorted(path: &str) -> Result<Vec<ipc::DirEntry>, String> {
    let entries = ipc::read_dir(path).await?;
    let visible: Vec<DirItem> = entries.into_iter().filter(|e| !is_hidden_entry(&e.name)).map(DirItem).collect();
    Ok(sort_entries(visible).into_iter().map(|d| d.0).collect())
}

/// Zeichnet einen Ordner wie im VS-Code-Explorer; aufgeklappte Unterordner werden gelesen und beobachtet.
fn render_folder(
    container: HtmlElement,
    path: String,
    depth: u32,
    watch_dirs: Shared<HashSet<String>>,
    on_remove: Option<Rc<dyn Fn()>>,
) -> LocalBoxFuture<'static, ()> {
    Box::pin(async move {
        let id = format!("dir:{path}");
        let open = is_expanded_id(&id);
        let row = dom::el("div", "notebook-file notebook-folder", None);
        indent(&row, depth);
        let arrow = dom::el("span", "notebook-icon", Some(if open { "▾" } else { "▸" }));
        let name = dom::el("span", "notebook-file-name", Some(base_name(&path)));
        name.set_title(&path);
        let _ = row.append_child(&arrow);
        let _ = row.append_child(&name);
        if let Some(on_remove) = on_remove.clone() {
            let remove_btn = dom::el("button", "", Some("×"));
            remove_btn.set_title("Ordner aus Notebook entfernen");
            dom::on(&remove_btn, "click", move |e: Event| {
                e.stop_propagation();
                on_remove();
            });
            let _ = row.append_child(&remove_btn);
        }
        {
            let id = id.clone();
            dom::on(&row, "click", move |_| {
                set_expanded(&id, !open);
                render_list();
            });
        }
        {
            let path = path.clone();
            dom::on(&row, "contextmenu", move |e: Event| {
                e.prevent_default();
                let (x, y) = e.dyn_ref::<MouseEvent>().map(|m| (m.client_x(), m.client_y())).unwrap_or((0, 0));
                let p = path.clone();
                let mut items = vec![
                    MenuItem::new("Im Dateimanager oeffnen", move || bus::fire("files:open-default", args![p.clone()])),
                    MenuItem::new("Aktualisieren", || render_list()),
                ];
                if let Some(rm) = on_remove.clone() {
                    items.push(MenuItem::Sep);
                    items.push(MenuItem::new("Ordner aus Notebook entfernen", move || rm()));
                }
                show_menu(&items, x as f64, y as f64);
            });
        }
        let _ = container.append_child(&row);

        if !ipc::is_tauri() {
            let t = name.text_content().unwrap_or_default();
            name.set_text_content(Some(&format!("{t} (nur Desktop-App)")));
            return;
        }
        if !open {
            if depth == 0 {
                watch_dirs.borrow_mut().insert(path.clone());
            }
            return;
        }
        let entries = match read_dir_sorted(&path).await {
            Ok(e) => e,
            Err(_) => {
                dom::add_class(&row, "missing");
                let t = name.text_content().unwrap_or_default();
                name.set_text_content(Some(&format!("{t} (nicht gefunden)")));
                return;
            }
        };
        watch_dirs.borrow_mut().insert(path.clone());
        let children = dom::div("");
        if entries.is_empty() {
            let empty = text_div("notebook-empty", "(leer)");
            indent(&empty, depth + 1);
            let _ = children.append_child(&empty);
        }
        for entry in entries {
            let child = join_path(&path, &entry.name);
            if entry.is_directory {
                render_folder(children.clone(), child, depth + 1, watch_dirs.clone(), None).await;
            } else {
                let _ = children.append_child(&file_row(&child, depth + 1, None));
            }
        }
        let _ = container.append_child(&children);
    })
}

// ---------- Live-Abgleich ----------

/// Beobachtet genau die angezeigten Ordner (nicht rekursiv) und zeichnet bei Aenderungen neu.
fn sync_watchers(dirs: HashSet<String>) {
    let removed: Vec<WatchHandle> = {
        let s = st();
        let mut s = s.borrow_mut();
        let gone: Vec<String> = s.watchers.keys().filter(|p| !dirs.contains(*p)).cloned().collect();
        gone.into_iter().filter_map(|p| s.watchers.remove(&p)).collect()
    };
    for h in removed {
        h.cancelled.set(true);
        if let Some(u) = h.unwatch.borrow_mut().take() {
            u.stop();
        }
    }
    if !ipc::is_tauri() {
        return;
    }
    for path in dirs {
        if st().borrow().watchers.contains_key(&path) {
            continue;
        }
        let handle = WatchHandle { cancelled: Rc::new(Cell::new(false)), unwatch: Rc::new(RefCell::new(None)) };
        let cancelled = handle.cancelled.clone();
        let slot = handle.unwatch.clone();
        st().borrow_mut().watchers.insert(path.clone(), handle);
        wasm_bindgen_futures::spawn_local(async move {
            let res = ipc::watch(&path, false, 300, |event| {
                let t = dom::get(&event, "type");
                if t.is_object() && js_sys::Reflect::has(&t, &JsValue::from_str("access")).unwrap_or(false) {
                    return;
                }
                schedule_refresh();
            })
            .await;
            if let Ok(u) = res {
                if cancelled.get() {
                    u.stop();
                } else {
                    *slot.borrow_mut() = Some(u);
                }
            }
        });
    }
}

fn schedule_refresh() {
    let old = st().borrow_mut().refresh_timer.take();
    if let Some(id) = old {
        dom::clear_timeout(id);
    }
    let id = dom::set_timeout(300, || {
        if visible() {
            render_list();
        }
    });
    st().borrow_mut().refresh_timer = Some(id);
}

async fn open_file(path: &str) {
    match bus::execute("files:open", args![path.to_string()]).await {
        Ok(_) => {
            // Ordner merken: "Neue Datei" schlaegt ihn beim ersten Speichern vor
            set_setting("notebookLastFolder", json!(dir_name(path)));
        }
        Err(err) => dom::log_err(&format!("Datei konnte nicht geoeffnet werden: {}", dom::err_text(&err))),
    }
}

// ---------- Dialoge ----------

async fn pick_paths(kind: EntryKind) -> Vec<String> {
    if !ipc::is_tauri() {
        return Vec::new();
    }
    let opts = ipc::OpenOptions { multiple: true, directory: kind == EntryKind::Folder, ..Default::default() };
    ipc::open_dialog(opts).await.unwrap_or_default()
}

fn prompt_add(nb_index: usize, kind: EntryKind) {
    wasm_bindgen_futures::spawn_local(async move {
        if !ipc::is_tauri() {
            if kind == EntryKind::Folder {
                show_message("Ordner hinzufuegen ist nur in der Desktop-App verfuegbar.", "info").await;
                return;
            }
            let tab = bus::execute("tabs:get-active", args![]).await.unwrap_or(JsValue::NULL);
            if tab.is_truthy() {
                let path = dom::get_str(&dom::get(&tab, "meta"), "path")
                    .filter(|p| !p.is_empty())
                    .or_else(|| dom::get_str(&tab, "name"))
                    .unwrap_or_default();
                let _ = bus::execute("notebooks:add-file", args![nb_index as f64, path]).await;
            }
            return;
        }
        for p in pick_paths(kind).await {
            add_to_notebook(nb_index, kind, &p);
        }
    });
}

fn render_pending(list: HtmlElement, pending: Shared<Vec<Entry>>) {
    list.set_text_content(Some(""));
    let items = pending.borrow().clone();
    for (i, p) in items.iter().enumerate() {
        let row = dom::el("div", "notebook-file", None);
        let icon = dom::el("span", "notebook-icon", Some(if p.kind == EntryKind::Folder { "▸" } else { file_icon(&p.path) }));
        let name = dom::el("span", "notebook-file-name", Some(base_name(&p.path)));
        name.set_title(&p.path);
        let rm = dom::el("button", "", Some("×"));
        {
            let (list, pending) = (list.clone(), pending.clone());
            dom::on(&rm, "click", move |_| {
                pending.borrow_mut().remove(i);
                render_pending(list.clone(), pending.clone());
            });
        }
        let _ = row.append_child(&icon);
        let _ = row.append_child(&name);
        let _ = row.append_child(&rm);
        let _ = list.append_child(&row);
    }
}

fn prompt_create_notebook() {
    let pending: Shared<Vec<Entry>> = shared(Vec::new());
    let overlay = dom::el("div", "modal-overlay", None);
    let modal = dom::el("div", "modal modal-medium", None);
    modal.set_inner_html("<h3>Neues Notebook</h3>");
    let input: web_sys::HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
    input.set_type("text");
    input.set_placeholder("Name des Notebooks");
    input.style().set_css_text("width:100%;padding:6px 8px;border:1px solid var(--border);border-radius:4px;background:var(--bg);color:var(--fg);font-size:14px;");
    let _ = modal.append_child(&input);

    let add_row = dom::el("div", "notebook-create-add", None);
    let add_files = dom::el("button", "", Some("Dateien hinzufuegen ..."));
    let add_folder = dom::el("button", "", Some("Ordner hinzufuegen ..."));
    let _ = add_row.append_child(&add_files);
    let _ = add_row.append_child(&add_folder);
    let _ = modal.append_child(&add_row);

    let pending_list = dom::el("div", "notebook-create-list", None);
    let _ = modal.append_child(&pending_list);

    let pick = {
        let pending_list = pending_list.clone();
        let pending = pending.clone();
        move |kind: EntryKind| {
            let pending_list = pending_list.clone();
            let pending = pending.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if !ipc::is_tauri() {
                    show_message("Nur in der Desktop-App verfuegbar.", "info").await;
                    return;
                }
                for path in pick_paths(kind).await {
                    push_pending(&mut pending.borrow_mut(), kind, &path);
                }
                render_pending(pending_list, pending);
            });
        }
    };
    {
        let pick = pick.clone();
        dom::on(&add_files, "click", move |_| pick(EntryKind::File));
    }
    dom::on(&add_folder, "click", move |_| pick(EntryKind::Folder));

    let actions = dom::el("div", "modal-actions", None);
    let cancel_btn = dom::el("button", "", Some("Abbrechen"));
    {
        let overlay = overlay.clone();
        dom::on(&cancel_btn, "click", move |_| overlay.remove());
    }
    let create_btn = dom::el("button", "primary", Some("Erstellen"));
    {
        let overlay = overlay.clone();
        let input = input.clone();
        let pending = pending.clone();
        dom::on(&create_btn, "click", move |_| {
            let name = input.value().trim().to_string();
            if name.is_empty() {
                let _ = input.focus();
                return;
            }
            let names: Vec<String> = get_notebooks().into_iter().map(|n| n.name).collect();
            let overlay = overlay.clone();
            let entries = dom::to_js(&*pending.borrow());
            wasm_bindgen_futures::spawn_local(async move {
                if name_taken(&names, &name) {
                    show_message("Ein Notebook mit diesem Namen gibt es bereits.", "info").await;
                    return;
                }
                let _ = bus::execute("notebooks:create", args![name, entries]).await;
                overlay.remove();
            });
        });
    }
    let _ = actions.append_child(&cancel_btn);
    let _ = actions.append_child(&create_btn);
    let _ = modal.append_child(&actions);
    let _ = overlay.append_child(&modal);
    {
        let overlay2 = overlay.clone();
        dom::on(&overlay, "click", move |e: Event| {
            if is_target(&e, &overlay2) {
                overlay2.remove();
            }
        });
    }
    let _ = dom::body().append_child(&overlay);
    let _ = input.focus();
    {
        let create_btn = create_btn.clone();
        dom::on(&input, "keydown", move |e: Event| {
            if e.dyn_ref::<KeyboardEvent>().map(|k| k.key() == "Enter").unwrap_or(false) {
                create_btn.click();
            }
        });
    }
}
