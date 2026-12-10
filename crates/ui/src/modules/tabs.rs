//! Vorbild: src/modules/tabs.js
//!
//! Reiter der Datei-Bereiche: Reiterleiste, Oeffnen/Aktivieren/Schliessen/Verschieben,
//! Anheften und Gruppieren, Verlauf (Zurueck/Vorwaerts) und der Aenderungs-Pfad (Tipp-Pause).
use crate::area_registry::{
    active_tab_of, all_areas, area_of_tab, dock_api, find_tab, get_active_area, get_area, is_viewer_tab,
    set_active_area, AreaRef, Tab, TabData, TabId, TabMeta, TabRef,
};
pub use crate::area_registry::get_tab_text;
use crate::bus;
use crate::dom::{self, emit};
use crate::modules::file_sync::{drop_draft, render_banner, save_tab, track_tab, untrack_tab};
use crate::modules::popup_menu::{show_menu, MenuItem};
use crate::settings::get_setting;
use crate::vendor::cm;
use entropy_core::session_model::{should_persist_tab, spec_from_tab, SessionTab, TabSnapshot};
use entropy_core::shell_logic::TabHistory;
use entropy_core::tab_model::{close_targets, group_color, next_active, order_tabs, select_range, toggle_id, CloseMode, TabItem, GROUP_COLORS};
use entropy_core::zoom_store::{recall_zoom, ZoomMap};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Event, MouseEvent};

const PIN_SVG: &str = "<svg viewBox=\"0 0 24 24\" width=\"12\" height=\"12\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" \
stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M9 4h6l-1 6 3 3H7l3-3z\"/><path d=\"M12 13v7\"/></svg>";

/// Tipp-Pause in ms, danach Vorschau, Zaehler und Content
const REFRESH_DELAY: i32 = 500;

thread_local! {
    static TAB_COUNTER: Cell<TabId> = Cell::new(0);
    static HISTORY: RefCell<TabHistory> = RefCell::new(TabHistory::new());
}

// ---------- Anbindung an entropy_core::tab_model ----------

/// Reiter fuer die reine Logik: { id, pinned, group }
struct Item {
    id: TabId,
    pinned: bool,
    group: Option<String>,
}
impl TabItem for Item {
    type Id = TabId;
    fn id(&self) -> TabId {
        self.id
    }
    fn pinned(&self) -> bool {
        self.pinned
    }
    fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }
}
fn items(tabs: &[TabRef]) -> Vec<Item> {
    tabs.iter()
        .map(|t| {
            let d = t.d.borrow();
            Item { id: t.id, pinned: d.pinned, group: d.group.clone() }
        })
        .collect()
}
/// Tab-Ids beginnen bei 1; 0 steht fuer "kein Reiter" (JS: null).
const NONE_ID: TabId = 0;

fn tab_in(area: &AreaRef, id: TabId) -> Option<TabRef> {
    area.s.borrow().tabs.iter().find(|t| t.id == id).cloned()
}

fn detail(pairs: &[(&str, JsValue)]) -> JsValue {
    let d = dom::obj();
    for (k, v) in pairs {
        dom::set(&d, k, v);
    }
    d
}

// ---------- Aufbau der Reiterleiste eines Bereichs ----------

/// Reiterleiste und Aenderungs-Pfad (Tipp-Pause) eines Datei-Bereichs.
pub fn create_tab_strip(area: &AreaRef) {
    let bar = area.tabbar.el.clone();
    dom::on(&bar, "contextmenu", |e: Event| {
        // Kein Browser-Menue (Zurueck, Vorwaerts, Stop) in der Reiterleiste
        e.prevent_default();
        e.stop_propagation();
    })
    .forget();

    let weak = Rc::downgrade(area);
    let on_doc_changed: Rc<dyn Fn()> = Rc::new(move || {
        let Some(area) = weak.upgrade() else { return };
        if area.s.borrow().suppress_change {
            return;
        }
        let Some(tab) = active_tab_of(&area) else { return };
        if is_viewer_tab(&tab) {
            return;
        }
        if !tab.dirty() {
            tab.d.borrow_mut().dirty = true;
            emit("entropy:tab-dirty", detail(&[("tabId", JsValue::from(tab.id)), ("dirty", JsValue::TRUE)]));
        }
        emit("entropy:tab-edited", detail(&[("tabId", JsValue::from(tab.id))]));
        let old = area.s.borrow_mut().refresh_timer.take();
        if let Some(t) = old {
            dom::clear_timeout(t);
        }
        let w = Rc::downgrade(&area);
        let t = dom::set_timeout(REFRESH_DELAY, move || {
            if let Some(a) = w.upgrade() {
                refresh_now(&a);
            }
        });
        area.s.borrow_mut().refresh_timer = Some(t);
    });
    let weak = Rc::downgrade(area);
    let refresh: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(a) = weak.upgrade() {
            refresh_now(&a);
        }
    });
    {
        let mut h = area.h.borrow_mut();
        h.on_doc_changed = Some(on_doc_changed);
        h.refresh_now = Some(refresh);
    }
    let mut s = area.s.borrow_mut();
    s.selection = Vec::new();
    s.anchor = None;
}

/// Vorschau, Zaehler und Content sofort aktualisieren.
fn refresh_now(area: &AreaRef) {
    let old = area.s.borrow_mut().refresh_timer.take();
    if let Some(t) = old {
        dom::clear_timeout(t);
    }
    let Some(tab) = active_tab_of(area) else { return };
    if is_viewer_tab(&tab) {
        return;
    }
    let Some(view) = area.view() else { return };
    let content = cm::doc_string(&view);
    tab.d.borrow_mut().content = Some(content.clone());
    if let Some(f) = area.hook_footer() {
        (f.set_content)(&content);
    }
    if let Some(render) = area.hook_render_preview() {
        let fut = render(content.clone(), Some(tab.clone()));
        let w = Rc::downgrade(area);
        spawn_local(async move {
            fut.await;
            if let Some(sync) = w.upgrade().and_then(|a| a.hook_sync_scroll()) {
                sync();
            }
        });
    }
    emit(
        "entropy:doc-changed",
        detail(&[
            ("areaId", JsValue::from_str(&area.id)),
            ("tabId", JsValue::from(tab.id)),
            ("content", JsValue::from_str(&content)),
        ]),
    );
}

fn empty_area(area: &AreaRef) {
    if let Some(v) = area.hook_viewer() {
        (v.hide)();
    }
    if let Some(view) = area.view() {
        area.s.borrow_mut().suppress_change = true;
        cm::set_state(&view, &cm::make_state("", None));
        area.s.borrow_mut().suppress_change = false;
    }
    if let Some(h) = area.hook_md_header() {
        (h.update)(None);
    }
    area.preview_pane.set_inner_html("");
    area.s.borrow_mut().anchors = Vec::new();
    if let Some(f) = area.hook_footer() {
        (f.set_content)("");
    }
    if let Some(f) = area.hook_apply_zoom() {
        f(100.0);
    }
}

// ---------- Reiter oeffnen, aktivieren, schliessen ----------

fn leave_tab(area: &AreaRef, tab: &TabRef) {
    if is_viewer_tab(tab) {
        return;
    }
    let Some(view) = area.view() else { return };
    let state = cm::get_state(&view);
    let top = cm::scroll_dom(&view).scroll_top() as f64;
    let mut d = tab.d.borrow_mut();
    d.state = Some(state);
    d.scroll_top = Some(top);
}

/// Aktiviert einen Reiter des Bereichs (JS: activateTab(areaOrId, id, fromHistory)).
pub async fn activate_tab(area: &AreaRef, id: TabId, from_history: bool) {
    let Some(tab) = tab_in(area, id) else { return };
    set_active_area(&area.id);
    if let Some(current) = active_tab_of(area) {
        if !Rc::ptr_eq(&current, &tab) {
            leave_tab(area, &current);
        }
    }
    area.s.borrow_mut().active_tab_id = Some(id);
    let zoom = tab.d.borrow().zoom.unwrap_or(100.0);
    if let Some(f) = area.hook_set_zoom() {
        f(zoom, false, None);
    }

    if is_viewer_tab(&tab) {
        if let Some(v) = area.hook_viewer() {
            (v.show)(tab.clone());
        }
        if let Some(h) = area.hook_md_header() {
            (h.update)(None);
        }
    } else {
        if let Some(v) = area.hook_viewer() {
            (v.hide)();
        }
        if let Some(view) = area.view() {
            let state = {
                let d = tab.d.borrow();
                d.state.clone().unwrap_or_else(|| cm::make_state(d.content.as_deref().unwrap_or(""), None))
            };
            area.s.borrow_mut().suppress_change = true;
            cm::set_state(&view, &state);
            area.s.borrow_mut().suppress_change = false;
            tab.d.borrow_mut().state = Some(cm::get_state(&view));
            let top = tab.d.borrow().scroll_top.unwrap_or(0.0);
            let v2 = view.clone();
            dom::request_animation_frame(move || {
                cm::scroll_dom(&v2).set_scroll_top(top as i32);
            });
        }
        if let Some(h) = area.hook_md_header() {
            (h.update)(Some(tab.clone()));
        }
        refresh_now(area);
    }
    if !from_history {
        HISTORY.with(|h| h.borrow_mut().record(id));
    }
    render_tabs(area);
    render_banner(area);
    emit(
        "entropy:tab-activated",
        detail(&[("areaId", JsValue::from_str(&area.id)), ("tabId", JsValue::from(id))]),
    );
}

/// Optionen von openTab (beim Wiederherstellen des letzten Standes):
/// { pinned, group, zoom, cursor, scroll, dirty, disk, draftId, conflict }
#[derive(Default, Clone, Debug)]
pub struct OpenOpts {
    pub pinned: bool,
    pub group: Option<String>,
    pub zoom: Option<f64>,
    pub cursor: Option<f64>,
    pub scroll: Option<f64>,
    pub dirty: bool,
    /// None = nicht angegeben (JS: undefined), Some(None) = null
    pub disk: Option<Option<String>>,
    pub draft_id: Option<String>,
    pub conflict: bool,
}

impl OpenOpts {
    /// Aus einem JS-Objekt (Argument von tabs:open).
    pub fn from_js(v: &JsValue) -> Self {
        if !v.is_object() {
            return Self::default();
        }
        let num = |k: &str| dom::get(v, k).as_f64();
        let s = |k: &str| dom::get(v, k).as_string();
        let disk_v = dom::get(v, "disk");
        OpenOpts {
            pinned: dom::get(v, "pinned").is_truthy(),
            group: s("group"),
            zoom: num("zoom"),
            cursor: num("cursor"),
            scroll: num("scroll"),
            dirty: dom::get(v, "dirty").is_truthy(),
            disk: if disk_v.is_undefined() { None } else { Some(disk_v.as_string()) },
            draft_id: s("draftId"),
            conflict: dom::get(v, "conflict").is_truthy(),
        }
    }
}

/// meta aus einem JS-Objekt ({ path, viewer, bytes }).
pub fn meta_from_js(v: &JsValue) -> TabMeta {
    let mut m = TabMeta::default();
    if !v.is_object() {
        return m;
    }
    m.path = dom::get_str(v, "path");
    m.viewer = dom::get_str(v, "viewer");
    let bytes = dom::get(v, "bytes");
    if bytes.is_instance_of::<js_sys::Uint8Array>() {
        m.bytes = Some(Rc::new(js_sys::Uint8Array::new(&bytes).to_vec()));
    }
    m
}

fn recall_file_zoom(path: &str) -> f64 {
    let map: ZoomMap = match get_setting("fileZoom") {
        Value::Object(m) => m.iter().filter_map(|(k, v)| v.as_f64().map(|n| (k.clone(), n as i64))).collect(),
        _ => Vec::new(),
    };
    recall_zoom(&map, Some(path)) as f64
}

/// Oeffnet einen Reiter (JS: openTab(name, content, meta = {}, areaId, opts = {})).
/// Ist die Datei (Pfad) schon offen, wird ihr Reiter aktiviert. Gibt die Reiter-Id zurueck.
pub async fn open_tab(
    name: &str,
    content: Option<String>,
    meta: TabMeta,
    area_id: Option<String>,
    opts: OpenOpts,
) -> Result<TabId, JsValue> {
    let path = meta.path.clone().filter(|p| !p.is_empty());
    if let Some(p) = &path {
        let existing = crate::area_registry::all_tabs().into_iter().find(|t| t.path().as_deref() == Some(p.as_str()));
        if let Some(existing) = existing {
            if let Some(a) = area_of_tab(existing.id) {
                activate_tab(&a, existing.id, false).await;
            }
            return Ok(existing.id);
        }
    }
    let area = area_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .and_then(get_area)
        .or_else(get_active_area)
        .ok_or_else(|| JsValue::from_str("Kein Datei-Bereich"))?;
    let viewer = meta.viewer.as_deref().map_or(false, |v| !v.is_empty());
    let id = TAB_COUNTER.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let text = content.clone().unwrap_or_default();
    // Neuer Reiter 100 %; je Datei (Pfad) gemerkt. Ohne Pfad immer 100 %.
    let zoom = match &path {
        Some(p) => opts.zoom.unwrap_or_else(|| recall_file_zoom(p)),
        None => 100.0,
    };
    // Inhalt, den die Platte beim Oeffnen hatte (Grundlage fuer "von aussen geaendert")
    let disk = match opts.disk.clone() {
        Some(d) => d,
        None => {
            if path.is_some() && content.is_some() && !viewer {
                content.clone()
            } else {
                None
            }
        }
    };
    let state = if !viewer && opts.cursor.is_some() { Some(cm::make_state(&text, opts.cursor)) } else { None };
    let tab: TabRef = Rc::new(Tab {
        id,
        d: RefCell::new(TabData {
            name: name.to_string(),
            content: Some(text),
            meta,
            area_id: area.id.clone(),
            pinned: opts.pinned,
            group: opts.group.clone(),
            dirty: opts.dirty,
            disk,
            state,
            scroll_top: Some(opts.scroll.unwrap_or(0.0)),
            zoom: Some(zoom),
            draft_id: opts.draft_id.clone(),
            conflict: opts.conflict,
            ..Default::default()
        }),
    });
    area.s.borrow_mut().tabs.push(tab.clone());
    set_order(&area);
    activate_tab(&area, id, false).await;
    track_tab(Some(&tab));
    emit("entropy:layout-changed", JsValue::UNDEFINED);
    Ok(id)
}

fn set_order(area: &AreaRef) {
    let tabs = area.tabs();
    let its = items(&tabs);
    let order: Vec<TabId> = order_tabs(&its).into_iter().map(|t| t.id).collect();
    let ordered: Vec<TabRef> = order.iter().filter_map(|id| tabs.iter().find(|t| t.id == *id).cloned()).collect();
    area.s.borrow_mut().tabs = ordered;
}

/// Schliesst Reiter (alle im selben Bereich). Ungespeicherte Dateien werden vorher gespeichert.
pub async fn close_tabs(ids: Vec<TabId>) {
    let mut by_area: Vec<(AreaRef, Vec<TabId>)> = Vec::new();
    for id in ids {
        let Some(area) = area_of_tab(id) else { continue };
        match by_area.iter_mut().find(|(a, _)| Rc::ptr_eq(a, &area)) {
            Some((_, list)) => list.push(id),
            None => by_area.push((area, vec![id])),
        }
    }
    for (area, list) in by_area {
        let mut closing: Vec<TabId> = Vec::new();
        for id in list {
            let Some(tab) = tab_in(&area, id) else { continue };
            let viewer = is_viewer_tab(&tab);
            if viewer && bus::has("viewer:can-close") {
                let ok = bus::execute("viewer:can-close", crate::args![id]).await.map(|v| v.is_truthy()).unwrap_or(false);
                if !ok {
                    continue;
                }
            } else if !viewer && tab.dirty() && tab.path().map_or(false, |p| !p.is_empty()) {
                // Ungespeichert: erst sichern. Klappt das nicht (z. B. Datei wurde von aussen geaendert),
                // bleibt der Reiter offen, damit nichts verloren geht.
                let saved = save_tab(Some(&tab), false).await;
                if !saved && tab.dirty() {
                    activate_tab(&area, id, false).await;
                    continue;
                }
            }
            closing.push(id);
        }
        if closing.is_empty() {
            continue;
        }
        let active = area.active_tab_id();
        let next = next_active(&items(&area.tabs()), &closing, &active.unwrap_or(NONE_ID)).filter(|x| *x != NONE_ID);
        let was_active = active.map_or(false, |a| closing.contains(&a));
        for id in &closing {
            let Some(tab) = tab_in(&area, *id) else { continue };
            if is_viewer_tab(&tab) && bus::has("viewer:close") {
                let _ = bus::execute("viewer:close", crate::args![*id]).await;
            }
            untrack_tab(*id);
            drop_draft(Some(&tab));
            area.s.borrow_mut().tabs.retain(|t| t.id != *id);
        }
        area.s.borrow_mut().selection.retain(|x| !closing.contains(x));
        if area.s.borrow().tabs.is_empty() {
            area.s.borrow_mut().active_tab_id = None;
            if all_areas().len() > 1 {
                if let Some(api) = dock_api() {
                    (api.remove_area)(&area.id);
                }
            } else {
                empty_area(&area);
                render_tabs(&area);
                render_banner(&area);
            }
        } else if was_active {
            area.s.borrow_mut().active_tab_id = None;
            if let Some(n) = next {
                activate_tab(&area, n, false).await;
            }
        } else {
            render_tabs(&area);
        }
    }
    emit("entropy:layout-changed", JsValue::UNDEFINED);
    emit("entropy:tabs-changed", JsValue::UNDEFINED);
}

/// Verschiebt Reiter in einen anderen (oder denselben) Bereich, an Position index.
pub async fn move_tabs(tab_ids: Vec<TabId>, target_area: &AreaRef, index: Option<usize>) {
    let mut moving: Vec<(TabRef, AreaRef)> = Vec::new();
    for id in &tab_ids {
        let Some(src) = area_of_tab(*id) else { continue };
        if let Some(tab) = tab_in(&src, *id) {
            moving.push((tab, src));
        }
    }
    if moving.is_empty() {
        return;
    }

    let mut sources: Vec<AreaRef> = Vec::new();
    for (_, src) in &moving {
        if !sources.iter().any(|s| Rc::ptr_eq(s, src)) {
            sources.push(src.clone());
        }
    }
    for src in &sources {
        // Zustand des gerade angezeigten Reiters sichern (auch beim blossen Umsortieren im selben Bereich)
        if let Some(cur) = active_tab_of(src) {
            if moving.iter().any(|(t, _)| Rc::ptr_eq(t, &cur)) {
                leave_tab(src, &cur);
            }
        }
    }
    let moved_ids: Vec<TabId> = moving.iter().map(|(t, _)| t.id).collect();
    let mut next_for_source: Vec<(String, Option<TabId>)> = Vec::new();
    for src in &sources {
        if !Rc::ptr_eq(src, target_area) {
            let active = src.active_tab_id().unwrap_or(NONE_ID);
            let n = next_active(&items(&src.tabs()), &moved_ids, &active).filter(|x| *x != NONE_ID);
            next_for_source.push((src.id.clone(), n));
        }
    }

    for (tab, src) in &moving {
        let mut s = src.s.borrow_mut();
        s.tabs.retain(|t| t.id != tab.id);
        s.selection.retain(|x| *x != tab.id);
    }
    let len = target_area.s.borrow().tabs.len();
    let mut at = index.map_or(len, |i| i.min(len));
    for (tab, src) in &moving {
        tab.d.borrow_mut().area_id = target_area.id.clone();
        target_area.s.borrow_mut().tabs.insert(at, tab.clone());
        at += 1;
        if is_viewer_tab(tab) && !Rc::ptr_eq(src, target_area) {
            if let Some(v) = target_area.hook_viewer() {
                (v.adopt)(tab.id);
            }
        }
    }
    set_order(target_area);

    for src in &sources {
        if Rc::ptr_eq(src, target_area) {
            continue;
        }
        let (empty, active) = {
            let s = src.s.borrow();
            (s.tabs.is_empty(), s.active_tab_id)
        };
        if empty {
            src.s.borrow_mut().active_tab_id = None;
            if all_areas().len() > 1 {
                if let Some(api) = dock_api() {
                    (api.remove_area)(&src.id);
                }
            }
        } else if active.map_or(false, |a| moved_ids.contains(&a)) {
            src.s.borrow_mut().active_tab_id = None;
            let next = next_for_source.iter().find(|(id, _)| *id == src.id).and_then(|(_, n)| *n);
            if let Some(n) = next {
                activate_tab(src, n, false).await;
            }
        } else {
            render_tabs(src);
        }
    }
    {
        let mut s = target_area.s.borrow_mut();
        if s.active_tab_id.map_or(false, |a| moved_ids.contains(&a)) {
            s.active_tab_id = None;
        }
    }
    activate_tab(target_area, moved_ids[0], false).await;
    emit("entropy:layout-changed", JsValue::UNDEFINED);
    emit("entropy:tabs-changed", JsValue::UNDEFINED);
}

pub async fn move_tabs_to_new_area(tab_ids: Vec<TabId>, target_area_id: Option<String>, edge: &str) {
    let Some(first) = tab_ids.first() else { return };
    let Some(src) = area_of_tab(*first) else { return };
    let all = tab_ids.len() == src.s.borrow().tabs.len();
    if all {
        // Alle Reiter des Bereichs: den ganzen Bereich verschieben statt zu leeren
        if all_areas().len() > 1 {
            if let Some(api) = dock_api() {
                let target = target_area_id.filter(|t| *t != src.id);
                (api.move_area)(&src.id, target, edge);
            }
        }
        return;
    }
    let Some(api) = dock_api() else { return };
    let area = (api.create_area_at)(target_area_id, edge);
    move_tabs(tab_ids, &area, None).await;
}

// ---------- Anheften und Gruppieren ----------

fn areas_of(ids: &[TabId], f: impl Fn(&TabRef)) -> Vec<AreaRef> {
    let mut areas: Vec<AreaRef> = Vec::new();
    for id in ids {
        let Some(tab) = find_tab(*id) else { continue };
        f(&tab);
        if let Some(a) = area_of_tab(*id) {
            if !areas.iter().any(|x| Rc::ptr_eq(x, &a)) {
                areas.push(a);
            }
        }
    }
    areas
}

pub fn set_pinned(ids: &[TabId], pinned: bool) {
    for a in areas_of(ids, |t| t.d.borrow_mut().pinned = pinned) {
        set_order(&a);
        render_tabs(&a);
    }
    emit("entropy:layout-changed", JsValue::UNDEFINED);
}

fn set_group(ids: &[TabId], color: Option<String>) {
    for a in areas_of(ids, |t| t.d.borrow_mut().group = color.clone()) {
        set_order(&a);
        render_tabs(&a);
    }
}

// ---------- Darstellung ----------

pub fn render_tabs(area: &AreaRef) {
    let list = &area.tabbar.list;
    list.set_text_content(Some(""));
    let (tabs, active, selection) = {
        let s = area.s.borrow();
        (s.tabs.clone(), s.active_tab_id, s.selection.clone())
    };
    for tab in tabs {
        let (name, path, pinned, dirty, group) = {
            let d = tab.d.borrow();
            (d.name.clone(), d.meta.path.clone(), d.pinned, d.dirty, d.group.clone())
        };
        let mut cls = String::from("tab");
        if Some(tab.id) == active {
            cls.push_str(" active");
        }
        if selection.contains(&tab.id) {
            cls.push_str(" selected");
        }
        if pinned {
            cls.push_str(" pinned");
        }
        if dirty {
            cls.push_str(" dirty");
        }
        let el = dom::div(&cls);
        dom::set_attr(&el, "data-tab-id", &tab.id.to_string());
        el.set_title(&path.filter(|p| !p.is_empty()).unwrap_or_else(|| name.clone()));
        if let Some(g) = group.as_deref() {
            if let Some(color) = group_color(g) {
                dom::set_attr(&el, "data-group", g);
                dom::set_style(&el, "--tab-group", color);
            }
        }

        let label = dom::el("span", "tab-label", Some(&name));
        let _ = el.append_child(&label);

        // Punkt "ungespeichert": eigenes rundes Element, auch bei schmalen (angehefteten) Reitern sichtbar
        let dot = dom::el("span", "tab-dot", None);
        dot.set_title("Ungespeichert");
        let _ = el.append_child(&dot);

        let tid = tab.id;
        if pinned {
            let pin = dom::el("span", "tab-pin", None);
            pin.set_title("Loesen");
            pin.set_inner_html(PIN_SVG);
            dom::on(&pin, "mousedown", |e| e.stop_propagation()).forget();
            dom::on(&pin, "click", move |e| {
                e.stop_propagation();
                set_pinned(&[tid], false);
            })
            .forget();
            let _ = el.append_child(&pin);
        }

        let close = dom::el("span", "tab-close", Some("×"));
        close.set_title("Schliessen");
        dom::on(&close, "mousedown", |e| e.stop_propagation()).forget();
        dom::on(&close, "click", move |e| {
            e.stop_propagation();
            spawn_local(close_tabs(vec![tid]));
        })
        .forget();
        let _ = el.append_child(&close);

        let weak = Rc::downgrade(area);
        dom::on(&el, "mousedown", move |e: Event| {
            let Some(me) = e.dyn_ref::<MouseEvent>() else { return };
            if me.button() != 0 {
                return;
            }
            let Some(area) = weak.upgrade() else { return };
            let sel = area.s.borrow().selection.clone();
            let ids = if sel.contains(&tid) { sel } else { vec![tid] };
            if let Some(api) = dock_api() {
                (api.begin_tab_drag)(me, area, ids);
            }
        })
        .forget();
        let weak = Rc::downgrade(area);
        dom::on(&el, "click", move |e: Event| {
            if let Some(api) = dock_api() {
                if (api.consume_drag_flag)() {
                    return;
                }
            }
            let Some(area) = weak.upgrade() else { return };
            let Some(me) = e.dyn_ref::<MouseEvent>() else { return };
            if me.ctrl_key() || me.meta_key() {
                {
                    let mut s = area.s.borrow_mut();
                    let base = if !s.selection.is_empty() {
                        s.selection.clone()
                    } else {
                        s.active_tab_id.map(|a| vec![a]).unwrap_or_default()
                    };
                    s.selection = toggle_id(&base, tid);
                    s.anchor = Some(tid);
                }
                render_tabs(&area);
                return;
            }
            if me.shift_key() {
                let anchor = {
                    let s = area.s.borrow();
                    s.anchor.or(s.active_tab_id).unwrap_or(NONE_ID)
                };
                let range = select_range(&items(&area.tabs()), &anchor, &tid);
                area.s.borrow_mut().selection = range;
                render_tabs(&area);
                return;
            }
            {
                let mut s = area.s.borrow_mut();
                s.selection = Vec::new();
                s.anchor = Some(tid);
            }
            spawn_local(async move { activate_tab(&area, tid, false).await });
        })
        .forget();
        dom::on(&el, "auxclick", move |e: Event| {
            let Some(me) = e.dyn_ref::<MouseEvent>() else { return };
            let pinned_now = find_tab(tid).map_or(pinned, |t| t.d.borrow().pinned);
            if me.button() == 1 && !pinned_now {
                e.prevent_default();
                spawn_local(close_tabs(vec![tid]));
            }
        })
        .forget();
        let weak = Rc::downgrade(area);
        dom::on(&el, "contextmenu", move |e: Event| {
            e.prevent_default();
            e.stop_propagation();
            let Some(area) = weak.upgrade() else { return };
            let Some(me) = e.dyn_ref::<MouseEvent>() else { return };
            if let Some(tab) = find_tab(tid) {
                show_tab_menu(me, &area, &tab);
            }
        })
        .forget();
        let _ = list.append_child(&el);
    }
}

fn write_clipboard(text: &str) {
    let nav = dom::window().navigator();
    let clip = dom::get(&nav, "clipboard");
    if clip.is_undefined() || clip.is_null() {
        return;
    }
    if let Ok(f) = dom::get(&clip, "writeText").dyn_into::<js_sys::Function>() {
        if let Ok(p) = f.call1(&clip, &JsValue::from_str(text)) {
            if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
                });
            }
        }
    }
}

fn show_tab_menu(e: &MouseEvent, area: &AreaRef, tab: &TabRef) {
    if !area.s.borrow().selection.contains(&tab.id) {
        area.s.borrow_mut().selection = Vec::new();
        render_tabs(area);
    }
    let selection = area.s.borrow().selection.clone();
    let targets: Vec<TabId> = if selection.contains(&tab.id) { selection.clone() } else { vec![tab.id] };
    let many = targets.len() > 1;
    let tabs: Vec<TabRef> = targets.iter().filter_map(|id| find_tab(*id)).collect();
    let all_pinned = !tabs.is_empty() && tabs.iter().all(|t| t.d.borrow().pinned);
    let only_area = all_areas().len() == 1;
    let whole_area = targets.len() == area.s.borrow().tabs.len();
    let no_move = only_area && whole_area;
    let path: Option<String> = if many { None } else { tabs.first().and_then(|t| t.path()).filter(|p| !p.is_empty()) };
    let tab_id = tab.id;
    let area_id = area.id.clone();

    let close_item = |label: &str, mode: CloseMode| {
        let area = area.clone();
        MenuItem::new(label, move || {
            let sel = area.s.borrow().selection.clone();
            let ids = close_targets(&items(&area.tabs()), mode, &tab_id, &sel);
            spawn_local(close_tabs(ids));
        })
    };
    let move_item = |label: &str, edge: &'static str| {
        let targets = targets.clone();
        let area_id = area_id.clone();
        MenuItem::new(label, move || {
            let targets = targets.clone();
            let area_id = area_id.clone();
            spawn_local(async move { move_tabs_to_new_area(targets, Some(area_id), edge).await });
        })
        .disabled(no_move)
    };

    let mut group_items: Vec<MenuItem> = GROUP_COLORS
        .iter()
        .map(|g| {
            let targets = targets.clone();
            let gid = g.id.to_string();
            MenuItem::new(g.label, move || set_group(&targets, Some(gid.clone()))).color(g.color)
        })
        .collect();
    group_items.push(MenuItem::Sep);
    {
        let targets = targets.clone();
        let any_group = tabs.iter().any(|t| t.d.borrow().group.as_deref().map_or(false, |g| !g.is_empty()));
        group_items.push(MenuItem::new("Gruppe aufheben", move || set_group(&targets, None)).disabled(!any_group));
    }

    let close_label = if many { format!("Schliessen ({})", targets.len()) } else { "Schliessen".to_string() };
    let pin_targets = targets.clone();
    let copy_path = path.clone();
    let reveal_path = path.clone();
    let items_list = vec![
        close_item(&close_label, CloseMode::SelfTab),
        close_item("Andere schliessen", CloseMode::Others),
        close_item("Alle schliessen", CloseMode::All),
        MenuItem::Sep,
        MenuItem::new(if all_pinned { "Loesen" } else { "Anheften" }, move || set_pinned(&pin_targets, !all_pinned)),
        MenuItem::with_submenu("Gruppieren", group_items),
        MenuItem::Sep,
        move_item("Nach links verschieben", "left"),
        move_item("Nach rechts verschieben", "right"),
        move_item("Nach oben verschieben", "top"),
        move_item("Nach unten verschieben", "bottom"),
        MenuItem::Sep,
        MenuItem::new("Pfad kopieren", move || {
            if let Some(p) = &copy_path {
                write_clipboard(p);
            }
        })
        .disabled(path.is_none()),
        MenuItem::new("Im Ordner zeigen", move || {
            if let Some(p) = &reveal_path {
                bus::fire("files:reveal", crate::args![p.as_str()]);
            }
        })
        .disabled(path.is_none() || !bus::has("files:reveal")),
    ];
    show_menu(&items_list, e.client_x() as f64, e.client_y() as f64);
}

// ---------- Anfangszustand und Befehle ----------

fn meta_to_js(meta: &TabMeta) -> JsValue {
    let m = dom::obj();
    if let Some(p) = &meta.path {
        dom::set(&m, "path", &JsValue::from_str(p));
    }
    if let Some(v) = &meta.viewer {
        dom::set(&m, "viewer", &JsValue::from_str(v));
    }
    m
}

/// Reiter als JS-Objekt (fuer Bus-Ergebnisse).
/// ABWEICHUNG: JS gibt das lebende Reiter-Objekt zurueck; hier eine Momentaufnahme
/// { id, name, content, meta: { path, viewer }, areaId, pinned, group, dirty }.
pub fn tab_to_js(tab: &TabRef) -> JsValue {
    let d = tab.d.borrow();
    let o = dom::obj();
    dom::set(&o, "id", &JsValue::from(tab.id));
    dom::set(&o, "name", &JsValue::from_str(&d.name));
    if let Some(c) = &d.content {
        dom::set(&o, "content", &JsValue::from_str(c));
    }
    dom::set(&o, "meta", &meta_to_js(&d.meta));
    dom::set(&o, "areaId", &JsValue::from_str(&d.area_id));
    dom::set(&o, "pinned", &JsValue::from_bool(d.pinned));
    dom::set(&o, "group", &d.group.as_deref().map_or(JsValue::NULL, JsValue::from_str));
    dom::set(&o, "dirty", &JsValue::from_bool(d.dirty));
    o
}

fn list_all() -> JsValue {
    let active_area = get_active_area();
    let arr = js_sys::Array::new();
    for a in all_areas() {
        let is_active_area = active_area.as_ref().map_or(false, |x| Rc::ptr_eq(x, &a));
        let active_id = a.active_tab_id();
        for t in a.tabs() {
            let o = dom::obj();
            let d = t.d.borrow();
            dom::set(&o, "id", &JsValue::from(t.id));
            dom::set(&o, "name", &JsValue::from_str(&d.name));
            dom::set(&o, "active", &JsValue::from_bool(is_active_area && Some(t.id) == active_id));
            dom::set(&o, "meta", &meta_to_js(&d.meta));
            dom::set(&o, "areaId", &JsValue::from_str(&a.id));
            arr.push(&o);
        }
    }
    arr.into()
}

fn arg_id(a: &bus::Args, i: usize) -> Option<TabId> {
    bus::arg_f64(a, i).map(|n| n as TabId)
}

pub fn init_tabs() {
    bus::register("tabs:open", |a| async move {
        let name = bus::arg_str(&a, 0).unwrap_or_default();
        let content = bus::arg_str(&a, 1);
        let meta = meta_from_js(&bus::arg(&a, 2));
        let area_id = bus::arg_str(&a, 3);
        let opts = OpenOpts::from_js(&bus::arg(&a, 4));
        let id = open_tab(&name, content, meta, area_id, opts).await?;
        Ok(JsValue::from(id))
    });

    bus::register("tabs:close", |a| async move {
        if let Some(id) = arg_id(&a, 0) {
            close_tabs(vec![id]).await;
        }
        bus::ok()
    });

    bus::register("tabs:activate", |a| async move {
        if let Some(id) = arg_id(&a, 0) {
            if let Some(area) = area_of_tab(id) {
                activate_tab(&area, id, false).await;
            }
        }
        bus::ok()
    });

    bus::register("tabs:rename", |a| async move {
        let Some(id) = arg_id(&a, 0) else { return bus::ok() };
        let name = bus::arg_str(&a, 1).unwrap_or_default();
        let path = bus::arg_str(&a, 2).filter(|p| !p.is_empty());
        let (Some(tab), Some(area)) = (find_tab(id), area_of_tab(id)) else { return bus::ok() };
        tab.d.borrow_mut().name = name;
        if let Some(path) = path {
            tab.d.borrow_mut().meta.path = Some(path);
            untrack_tab(id);
            track_tab(Some(&tab));
            crate::modules::zoom::persist_file_zoom(Some(&tab));
        }
        if Some(id) == area.active_tab_id() && !is_viewer_tab(&tab) {
            if let Some(h) = area.hook_md_header() {
                (h.update)(Some(tab.clone()));
            }
        }
        render_tabs(&area);
        emit("entropy:layout-changed", JsValue::UNDEFINED);
        bus::ok()
    });

    bus::register("tabs:get-active", |_a| async move {
        Ok(get_active_area().and_then(|a| active_tab_of(&a)).map_or(JsValue::NULL, |t| tab_to_js(&t)))
    });

    bus::register("tabs:save-content", |a| async move {
        if let Some(tab) = get_active_area().and_then(|x| active_tab_of(&x)) {
            // JS: tab.content = content (auch undefined)
            tab.d.borrow_mut().content = bus::arg_str(&a, 0);
        }
        bus::ok()
    });

    bus::register("tabs:list", |_a| async move { Ok(list_all()) });

    bus::register("tabs:pin", |a| async move {
        let Some(id) = arg_id(&a, 0) else { return bus::ok() };
        let v = bus::arg(&a, 1);
        let pinned = if v.is_undefined() { true } else { v.is_truthy() };
        set_pinned(&[id], pinned);
        bus::ok()
    });

    bus::register("history:back", |_a| async move {
        let target = HISTORY.with(|h| h.borrow_mut().back());
        if let Some(tab) = target.and_then(find_tab) {
            if let Some(area) = area_of_tab(tab.id) {
                activate_tab(&area, tab.id, true).await;
            }
        }
        bus::ok()
    });

    bus::register("history:forward", |_a| async move {
        let target = HISTORY.with(|h| h.borrow_mut().forward());
        if let Some(tab) = target.and_then(find_tab) {
            if let Some(area) = area_of_tab(tab.id) {
                activate_tab(&area, tab.id, true).await;
            }
        }
        bus::ok()
    });

    // Angezeigte Markierung "ungespeichert" am Reiter und in der Kopfzeile
    dom::listen_doc("entropy:tab-dirty", |d| {
        let Some(id) = dom::get_f64(&d, "tabId").map(|n| n as TabId) else { return };
        let dirty = dom::get(&d, "dirty").is_truthy();
        let Some(area) = area_of_tab(id) else { return };
        if let Some(el) = dom::query(&area.tabbar.list, &format!("[data-tab-id=\"{id}\"]")) {
            dom::toggle_class(&el, "dirty", dirty);
        }
        if Some(id) == area.active_tab_id() {
            if let Some(h) = area.hook_md_header() {
                (h.set_dirty)(dirty);
            }
        }
    })
    .forget();
}

/// Cursor und Scrollposition eines Reiters (beim aktiven Reiter live, sonst vom letzten Verlassen).
fn tab_view_state(tab: &TabRef) -> (Option<f64>, Option<f64>) {
    if is_viewer_tab(tab) {
        return (None, None);
    }
    if let Some(area) = area_of_tab(tab.id) {
        let view = {
            let s = area.s.borrow();
            if s.active_tab_id == Some(tab.id) {
                s.view.clone()
            } else {
                None
            }
        };
        if let Some(view) = view {
            return (Some(cm::selection(&view).head), Some(cm::scroll_dom(&view).scroll_top() as f64));
        }
    }
    let d = tab.d.borrow();
    (d.state.as_ref().map(|s| cm::selection(s).head), d.scroll_top)
}

fn snapshot_of(tab: &TabRef) -> TabSnapshot {
    let d = tab.d.borrow();
    TabSnapshot {
        path: d.meta.path.clone(),
        viewer: d.meta.viewer.clone(),
        name: Some(d.name.clone()),
        draft_id: d.draft_id.clone(),
        dirty: d.dirty,
        pinned: d.pinned,
        group: d.group.clone(),
        zoom: d.zoom,
    }
}

/// Ergebnis von snapshotTabs: { tabs, active (Index in tabs oder -1) }
#[derive(Debug, Clone)]
pub struct TabsSnapshot {
    pub tabs: Vec<SessionTab>,
    pub active: i64,
}

/// Reiter eines Bereichs fuer den gespeicherten Stand.
pub fn snapshot_tabs(area: &AreaRef) -> TabsSnapshot {
    let list: Vec<TabRef> = area.tabs().into_iter().filter(|t| should_persist_tab(Some(&snapshot_of(t)))).collect();
    let active_id = area.active_tab_id();
    let tabs = list
        .iter()
        .map(|t| {
            let (cursor, scroll) = tab_view_state(t);
            spec_from_tab(&snapshot_of(t), cursor, scroll)
        })
        .collect();
    let active = list.iter().position(|t| Some(t.id) == active_id).map_or(-1, |i| i as i64);
    TabsSnapshot { tabs, active }
}
