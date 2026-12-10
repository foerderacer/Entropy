//! Verzeichnis der Datei-Bereiche (entspricht src/modules/area-registry.js).
//!
//! Ein Bereich (Area) und ein Reiter (Tab) sind `Rc`-Objekte mit innerer
//! Veraenderbarkeit. Regel fuer alle Module: **nie** ein `borrow()`/`borrow_mut()`
//! ueber den Aufruf eines Hooks, eines Bus-Befehls, `emit` oder ein `.await`
//! hinweg halten (sonst Panik durch erneutes Ausleihen). Immer erst Werte
//! herauskopieren, Borrow beenden, dann aufrufen.
use crate::dom::{self, emit};
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

pub type AreaRef = Rc<Area>;
pub type TabRef = Rc<Tab>;
pub type TabId = u32;

// ---------------------------------------------------------------- Reiter

/// meta eines Reiters (JS: tab.meta). `path` = Datei auf der Platte,
/// `viewer` = "pdf" | "sheet" (Viewer-Reiter), `bytes` = Inhalt fuer Viewer ohne Pfad.
#[derive(Default, Clone, Debug)]
pub struct TabMeta {
    pub path: Option<String>,
    pub viewer: Option<String>,
    pub bytes: Option<Rc<Vec<u8>>>,
    /// Weitere Felder, die Module ablegen (JS erlaubt beliebige Felder in meta).
    pub extra: HashMap<String, serde_json::Value>,
}

/// Veraenderbare Daten eines Reiters (JS: { id, name, content, meta, areaId, pinned, group, dirty, disk, state, ... }).
#[derive(Default)]
pub struct TabData {
    pub name: String,
    /// Text, solange kein EditorState existiert
    pub content: Option<String>,
    pub meta: TabMeta,
    pub area_id: String,
    pub pinned: bool,
    pub group: Option<String>,
    pub dirty: bool,
    /// Stand auf der Platte (file-sync)
    pub disk: Option<String>,
    /// CodeMirror-EditorState (opak), None = noch keiner
    pub state: Option<JsValue>,
    pub scroll_top: Option<f64>,
    /// Zoom des Reiters in Prozent (zoom.js)
    pub zoom: Option<f64>,
    pub draft_id: Option<String>,
    pub conflict: bool,
    /// Zeitpunkt (Date.now()), bis zu dem eigene Schreibvorgaenge ignoriert werden (file-sync)
    pub ignore_until: f64,
    /// Weitere Felder (JS erlaubt beliebige)
    pub extra: HashMap<String, JsValue>,
}

pub struct Tab {
    pub id: TabId,
    pub d: RefCell<TabData>,
}
impl Tab {
    pub fn name(&self) -> String { self.d.borrow().name.clone() }
    pub fn path(&self) -> Option<String> { self.d.borrow().meta.path.clone() }
    pub fn viewer(&self) -> Option<String> { self.d.borrow().meta.viewer.clone() }
    pub fn dirty(&self) -> bool { self.d.borrow().dirty }
    pub fn area_id(&self) -> String { self.d.borrow().area_id.clone() }
}

// ---------------------------------------------------------------- Bereich

pub struct TabbarEls {
    pub el: HtmlElement,
    pub actions: HtmlElement,
    pub list: HtmlElement,
    pub controls: HtmlElement,
}

/// Zeilenanker der Vorschau (renderer.js buildAnchors): { el, start, end }
#[derive(Clone)]
pub struct Anchor {
    pub el: Option<HtmlElement>,
    pub start: f64,
    pub end: f64,
}

/// Veraenderbare Daten eines Bereichs.
pub struct AreaState {
    pub tabs: Vec<TabRef>,
    pub active_tab_id: Option<TabId>,
    pub selection: Vec<TabId>,
    pub anchor: Option<TabId>,
    pub zoom: f64,
    /// "split" | "editor" | "preview"
    pub view_mode: String,
    /// Anteil des Editors in Prozent (splitter.js), None = nicht gesetzt
    pub split: Option<f64>,
    pub viewer_shown: bool,
    pub viewer_active_id: Option<TabId>,
    pub suppress_change: bool,
    pub anchors: Vec<Anchor>,
    pub hold_sync_until: f64,
    pub refresh_timer: Option<i32>,
    /// CodeMirror-EditorView (opak)
    pub view: Option<JsValue>,
    pub cleanup: Vec<Box<dyn FnOnce()>>,
    pub extra: HashMap<String, JsValue>,
}

/// Fussleiste (status-bar.js: area.footer)
pub struct FooterApi {
    pub set_zoom: Rc<dyn Fn(f64)>,
    pub set_mode: Rc<dyn Fn(&str)>,
    pub set_stats: Rc<dyn Fn(entropy_core::stats::Stats)>,
    pub set_content: Rc<dyn Fn(&str)>,
}
/// Markdown-Kopfzeile (md-header.js: area.mdHeader)
pub struct MdHeaderApi {
    pub update: Rc<dyn Fn(Option<TabRef>)>,
    pub set_dirty: Rc<dyn Fn(bool)>,
}
/// Viewer-Steuerung (viewer.js: area.viewer)
pub struct ViewerCtl {
    pub show: Rc<dyn Fn(TabRef)>,
    pub hide: Rc<dyn Fn()>,
    pub adopt: Rc<dyn Fn(TabId)>,
    pub apply_zoom: Rc<dyn Fn()>,
}

type Fut = LocalBoxFuture<'static, ()>;

/// Funktionen, die Module am Bereich ablegen (JS: area.renderPreview = ... usw.).
#[derive(Default)]
pub struct AreaHooks {
    /// renderer.js: renderPreview(source, tab)
    pub render_preview: Option<Rc<dyn Fn(String, Option<TabRef>) -> Fut>>,
    /// areas.js: setViewMode(mode)
    pub set_view_mode: Option<Rc<dyn Fn(&str)>>,
    /// splitter.js: setSplit(pct, persist = true)
    pub set_split: Option<Rc<dyn Fn(f64, bool)>>,
    /// md-header.js: cycleSplit()
    pub cycle_split: Option<Rc<dyn Fn()>>,
    /// zoom.js: setZoom(percent, persist = true, tab = aktiver Reiter)
    pub set_zoom: Option<Rc<dyn Fn(f64, bool, Option<TabRef>)>>,
    /// zoom.js: applyZoom(percent)
    pub apply_zoom: Option<Rc<dyn Fn(f64)>>,
    /// sync-scroll.js: syncScroll()
    pub sync_scroll: Option<Rc<dyn Fn()>>,
    /// editor.js: toggleCheckbox(line)
    pub toggle_checkbox: Option<Rc<dyn Fn(f64)>>,
    /// editor.js: placeCursorAtLine(line)
    pub place_cursor_at_line: Option<Rc<dyn Fn(f64)>>,
    /// tabs.js: refreshNow()
    pub refresh_now: Option<Rc<dyn Fn()>>,
    /// tabs.js: onDocChanged() (vom Editor bei jeder Textaenderung)
    pub on_doc_changed: Option<Rc<dyn Fn()>>,
    pub footer: Option<Rc<FooterApi>>,
    pub md_header: Option<Rc<MdHeaderApi>>,
    pub viewer: Option<Rc<ViewerCtl>>,
}

pub struct Area {
    pub id: String,
    pub el: HtmlElement,
    pub tabbar: TabbarEls,
    pub banner: HtmlElement,
    pub header: HtmlElement,
    pub iconbar: HtmlElement,
    pub workspace: HtmlElement,
    pub editor_pane: HtmlElement,
    pub divider: HtmlElement,
    pub preview_pane: HtmlElement,
    pub viewer_pane: HtmlElement,
    pub foot: HtmlElement,
    pub s: RefCell<AreaState>,
    pub h: RefCell<AreaHooks>,
}

impl Area {
    /// EditorView des Bereichs (Kopie des opaken Handles).
    pub fn view(&self) -> Option<JsValue> {
        self.s.borrow().view.clone()
    }
    pub fn active_tab_id(&self) -> Option<TabId> {
        self.s.borrow().active_tab_id
    }
    pub fn tabs(&self) -> Vec<TabRef> {
        self.s.borrow().tabs.clone()
    }
    pub fn view_mode(&self) -> String {
        self.s.borrow().view_mode.clone()
    }
    // Hooks: liefern eine Kopie des Rc, damit kein Borrow gehalten wird.
    pub fn hook_footer(&self) -> Option<Rc<FooterApi>> { self.h.borrow().footer.clone() }
    pub fn hook_md_header(&self) -> Option<Rc<MdHeaderApi>> { self.h.borrow().md_header.clone() }
    pub fn hook_viewer(&self) -> Option<Rc<ViewerCtl>> { self.h.borrow().viewer.clone() }
    pub fn hook_render_preview(&self) -> Option<Rc<dyn Fn(String, Option<TabRef>) -> Fut>> { self.h.borrow().render_preview.clone() }
    pub fn hook_set_view_mode(&self) -> Option<Rc<dyn Fn(&str)>> { self.h.borrow().set_view_mode.clone() }
    pub fn hook_set_split(&self) -> Option<Rc<dyn Fn(f64, bool)>> { self.h.borrow().set_split.clone() }
    pub fn hook_cycle_split(&self) -> Option<Rc<dyn Fn()>> { self.h.borrow().cycle_split.clone() }
    pub fn hook_set_zoom(&self) -> Option<Rc<dyn Fn(f64, bool, Option<TabRef>)>> { self.h.borrow().set_zoom.clone() }
    pub fn hook_apply_zoom(&self) -> Option<Rc<dyn Fn(f64)>> { self.h.borrow().apply_zoom.clone() }
    pub fn hook_sync_scroll(&self) -> Option<Rc<dyn Fn()>> { self.h.borrow().sync_scroll.clone() }
    pub fn hook_toggle_checkbox(&self) -> Option<Rc<dyn Fn(f64)>> { self.h.borrow().toggle_checkbox.clone() }
    pub fn hook_place_cursor_at_line(&self) -> Option<Rc<dyn Fn(f64)>> { self.h.borrow().place_cursor_at_line.clone() }
    pub fn hook_refresh_now(&self) -> Option<Rc<dyn Fn()>> { self.h.borrow().refresh_now.clone() }
    pub fn hook_on_doc_changed(&self) -> Option<Rc<dyn Fn()>> { self.h.borrow().on_doc_changed.clone() }
}

// ---------------------------------------------------------------- Verzeichnis

thread_local! {
    static AREAS: RefCell<Vec<AreaRef>> = RefCell::new(Vec::new());
    static ACTIVE_ID: RefCell<Option<String>> = RefCell::new(None);
    static DOCK_API: RefCell<Option<Rc<DockApi>>> = RefCell::new(None);
}

/// Schnittstelle des Andock-Systems; dock.rs traegt sie beim Start ein (JS: dockApi).
pub struct DockApi {
    /// beginTabDrag(e, area, ids)
    pub begin_tab_drag: Rc<dyn Fn(&web_sys::MouseEvent, AreaRef, Vec<TabId>)>,
    /// closeArea(id)
    pub close_area: Rc<dyn Fn(&str)>,
    /// liefert true, wenn gerade ein Ziehvorgang endete (Klick danach ignorieren)
    pub consume_drag_flag: Rc<dyn Fn() -> bool>,
    pub create_area_at: Rc<dyn Fn(Option<String>, &str) -> AreaRef>,
    /// dropPaths(paths, area): Dateien in diesem Bereich oeffnen (Mitte)
    pub drop_paths: Rc<dyn Fn(Vec<String>, AreaRef) -> LocalBoxFuture<'static, ()>>,
    pub move_area: Rc<dyn Fn(&str, Option<String>, &str)>,
    /// removeArea(id)
    pub remove_area: Rc<dyn Fn(&str)>,
}
pub fn set_dock_api(api: DockApi) {
    DOCK_API.with(|d| *d.borrow_mut() = Some(Rc::new(api)));
}
pub fn dock_api() -> Option<Rc<DockApi>> {
    DOCK_API.with(|d| d.borrow().clone())
}

pub fn register_area(area: AreaRef) {
    let id = area.id.clone();
    AREAS.with(|a| a.borrow_mut().push(area));
    ACTIVE_ID.with(|a| {
        if a.borrow().is_none() {
            *a.borrow_mut() = Some(id);
        }
    });
}

pub fn unregister_area(id: &str) {
    AREAS.with(|a| a.borrow_mut().retain(|x| x.id != id));
    let first = AREAS.with(|a| a.borrow().first().map(|x| x.id.clone()));
    ACTIVE_ID.with(|a| {
        let mut a = a.borrow_mut();
        if a.as_deref() == Some(id) {
            *a = first;
        }
    });
}

pub fn get_area(id: &str) -> Option<AreaRef> {
    AREAS.with(|a| a.borrow().iter().find(|x| x.id == id).cloned())
}
pub fn all_areas() -> Vec<AreaRef> {
    AREAS.with(|a| a.borrow().clone())
}
pub fn get_active_area() -> Option<AreaRef> {
    let id = ACTIVE_ID.with(|a| a.borrow().clone())?;
    get_area(&id)
}
pub fn active_area_id() -> Option<String> {
    ACTIVE_ID.with(|a| a.borrow().clone())
}

pub fn set_active_area(id: &str) {
    if get_area(id).is_none() {
        return;
    }
    let changed = ACTIVE_ID.with(|a| a.borrow().as_deref() != Some(id));
    ACTIVE_ID.with(|a| *a.borrow_mut() = Some(id.to_string()));
    for a in all_areas() {
        dom::toggle_class(&a.el, "area-active", a.id == id);
    }
    if changed {
        let d = dom::obj();
        dom::set(&d, "areaId", &JsValue::from_str(id));
        emit("entropy:area-active", d);
    }
}

pub fn area_of_element(el: &Element) -> Option<AreaRef> {
    let a = el.closest(".area").ok().flatten()?;
    let id = a.get_attribute("data-area-id")?;
    get_area(&id)
}

pub fn active_tab_of(area: &Area) -> Option<TabRef> {
    let s = area.s.borrow();
    let id = s.active_tab_id?;
    s.tabs.iter().find(|t| t.id == id).cloned()
}
pub fn active_tab() -> Option<TabRef> {
    let a = get_active_area()?;
    active_tab_of(&a)
}
pub fn area_of_tab(tab_id: TabId) -> Option<AreaRef> {
    all_areas().into_iter().find(|a| a.s.borrow().tabs.iter().any(|t| t.id == tab_id))
}
pub fn find_tab(tab_id: TabId) -> Option<TabRef> {
    for a in all_areas() {
        if let Some(t) = a.s.borrow().tabs.iter().find(|t| t.id == tab_id) {
            return Some(t.clone());
        }
    }
    None
}
pub fn all_tabs() -> Vec<TabRef> {
    all_areas().iter().flat_map(|a| a.s.borrow().tabs.clone()).collect()
}
pub fn is_viewer_tab(tab: &Tab) -> bool {
    tab.d.borrow().meta.viewer.is_some()
}

/// Aktueller Text eines Markdown-Reiters (auch wenn er gerade nicht angezeigt wird).
pub fn get_tab_text(tab: &Tab) -> String {
    if let Some(area) = area_of_tab(tab.id) {
        let (active, view) = {
            let s = area.s.borrow();
            (s.active_tab_id == Some(tab.id), s.view.clone())
        };
        if active && !is_viewer_tab(tab) {
            if let Some(v) = view {
                return crate::vendor::cm::doc_string(&v);
            }
        }
    }
    let d = tab.d.borrow();
    if let Some(st) = &d.state {
        return crate::vendor::cm::doc_string(st);
    }
    d.content.clone().unwrap_or_default()
}

/// Kleine Hilfe: Element-Referenz aus einem Event-Ziel.
pub fn as_html(e: &JsValue) -> Option<HtmlElement> {
    e.dyn_ref::<HtmlElement>().cloned()
}
