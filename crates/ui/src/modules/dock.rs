//! Vorbild: src/modules/dock.js
//!
//! Andock-System: ordnet Datei-Bereiche (Baum), Notebooks und Content an.
//!
//!   #body
//!     #col-left | #center (#area-tree) | #col-right
//!
//! - Datei-Bereiche liegen im Baum #area-tree (dock_model), beliebig teilbar.
//! - Notebooks und Content (frueher Inhaltsverzeichnis) liegen nur links oder rechts, ganz
//!   aussen. Am selben Rand stehen sie untereinander: Notebooks oben, Content unten.
//!   Die Seite wird per Ziehen der Kopfzeile oder in den Einstellungen gewaehlt.
//! - Datei-Bereiche verschiebt man per Symbol (Reiterleiste) oder per Maus.
//! - Dateien lassen sich aus dem Notebook und von aussen (Dateimanager) in alle vier
//!   Richtungen ziehen.
//! - Der letzte Stand (alle Reiter, Layout) wird laufend gespeichert und beim Start
//!   wiederhergestellt.
use crate::area_registry::{
    active_tab_of, all_areas, all_tabs, get_active_area, get_area, is_viewer_tab, set_active_area, set_dock_api,
    AreaRef, DockApi, TabId,
};
use crate::bus;
use crate::dom::{self, document, el, emit, shared, Listener, Shared};
use crate::ipc;
use crate::modules::areas::{build_area, destroy_area, new_area_id, AreaOpts};
use crate::modules::drafts::drafts;
use crate::modules::tabs::{move_tabs, move_tabs_to_new_area, open_tab, snapshot_tabs, OpenOpts};
use crate::settings::{get_f64, get_setting, get_str, set_setting};
use entropy_core::dock_model::{
    insert_at, insert_at_root, leaf, leaves, move_leaf, remove_leaf, same_layout, set_sizes_at, Edge, Node, Place,
};
use entropy_core::file_types::{base_name, file_kind, is_editor_kind, FileKind};
use entropy_core::session_model::{normalize_session, Session, SessionTab, SESSION_VERSION};
use entropy_core::shell_logic::{
    area_edge, clamp, col_width, edge_overlay, root_edge, root_overlay, stack_split, tab_drag_label, tab_index_at,
    tab_line_overlay, unit_edge, unit_overlay, Rect,
};
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlButtonElement, HtmlElement, KeyboardEvent, MouseEvent};

const EDGES: [&str; 4] = ["left", "right", "top", "bottom"];

fn edge_title(edge: &str) -> &'static str {
    match edge {
        "left" => "Nach links",
        "right" => "Nach rechts",
        "top" => "Nach oben",
        _ => "Nach unten",
    }
}
fn arrow(edge: &str) -> &'static str {
    match edge {
        "left" => "M10 12h10M10 12l4 4M10 12l4-4M4 4v16",
        "right" => "M14 12H4M14 12l-4 4M14 12l-4-4M20 4v16",
        "top" => "M12 14V4M12 4l-4 4M12 4l4 4M4 20h16",
        _ => "M12 10v10M12 20l4-4M12 20l-4-4M4 4h16",
    }
}
fn svg(d: &str) -> String {
    format!(
        "<svg viewBox=\"0 0 24 24\" width=\"14\" height=\"14\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" \
stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{d}\"/></svg>"
    )
}

fn edge_str(e: Edge) -> &'static str {
    match e {
        Edge::Left => "left",
        Edge::Right => "right",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
}
fn parse_edge(s: &str) -> Option<Edge> {
    match s {
        "left" => Some(Edge::Left),
        "right" => Some(Edge::Right),
        "top" => Some(Edge::Top),
        "bottom" => Some(Edge::Bottom),
        _ => None,
    }
}

thread_local! {
    static TREE: RefCell<Option<Node>> = RefCell::new(None);
    static UNIT_NOTEBOOKS: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static UNIT_TOC: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static NB_BTN: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static TOC_BTN: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static SAVE_TIMER: Cell<Option<i32>> = Cell::new(None);
    static DRAG_FLAG: Cell<bool> = Cell::new(false);
    static OVERLAY: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static RESTORED: RefCell<Option<Session>> = RefCell::new(None);
    static RESTORING: Cell<bool> = Cell::new(false);
}

fn tree() -> Option<Node> {
    TREE.with(|t| t.borrow().clone())
}
fn set_tree(n: Node) {
    TREE.with(|t| *t.borrow_mut() = Some(n));
}
fn tree_leaves() -> Vec<String> {
    tree().map(|t| leaves(&t)).unwrap_or_default()
}
fn unit_notebooks() -> Option<HtmlElement> {
    UNIT_NOTEBOOKS.with(|u| u.borrow().clone())
}
fn unit_toc() -> Option<HtmlElement> {
    UNIT_TOC.with(|u| u.borrow().clone())
}

// ---------- Hilfen ----------

fn rect_of<E: AsRef<Element>>(e: &E) -> Rect {
    let r = e.as_ref().get_bounding_client_rect();
    Rect::new(r.left(), r.top(), r.width(), r.height())
}

/// view.requestMeasure() (EditorView, ueber Reflect)
fn request_measure(area: &AreaRef) {
    if let Some(view) = area.view() {
        if let Ok(f) = dom::get(&view, "requestMeasure").dyn_into::<js_sys::Function>() {
            let _ = f.call0(&view);
        }
    }
}
fn request_measure_all() {
    for a in all_areas() {
        request_measure(&a);
    }
}

/// Scrollpositionen merken, weil ein umgehaengtes Element sie verliert.
fn capture_scroll(root: &Element) -> Vec<(Element, i32, i32)> {
    let mut saved = Vec::new();
    if let Ok(list) = root.query_selector_all("*") {
        for i in 0..list.length() {
            if let Some(node) = list.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                let (t, l) = (node.scroll_top(), node.scroll_left());
                if t != 0 || l != 0 {
                    saved.push((node, t, l));
                }
            }
        }
    }
    saved
}
fn restore_scroll(saved: Vec<(Element, i32, i32)>) {
    for (node, top, left) in saved {
        node.set_scroll_top(top);
        node.set_scroll_left(left);
    }
}

fn body_style(cursor: &str, user_select: &str) {
    let b = dom::body();
    dom::set_style(&b, "cursor", cursor);
    dom::set_style(&b, "user-select", user_select);
}

/// Listener fuer die Dauer eines Ziehvorgangs; `stop` entfernt alle.
fn stop_listeners(ls: &Shared<Vec<Listener>>) {
    let list: Vec<Listener> = ls.borrow_mut().drain(..).collect();
    for l in list {
        l.remove();
    }
}

// ---------- Kopfzeilen-Symbole (Verschieben, Schliessen) ----------

/// Optionen von buildUnitControls: { onMove(edge), onClose(), disabled, closeDisabled, closeTitle }
#[derive(Default, Clone)]
pub struct UnitControlsOpts {
    pub on_move: Option<Rc<dyn Fn(&str)>>,
    pub on_close: Option<Rc<dyn Fn()>>,
    pub disabled: bool,
    pub close_disabled: bool,
    pub close_title: Option<String>,
}

fn button(cls: &str) -> HtmlButtonElement {
    let b: HtmlButtonElement = el("button", cls, None).unchecked_into();
    b.set_type("button");
    b
}

/// Symbole links, rechts, oben, unten und × fuer eine Einheit.
pub fn build_unit_controls(opts: UnitControlsOpts) -> HtmlElement {
    let bx = el("div", "unit-controls", None);
    for edge in EDGES {
        let b = button("unit-btn");
        b.set_inner_html(&svg(arrow(edge)));
        b.set_title(edge_title(edge));
        dom::set_attr(&b, "data-edge", edge);
        b.set_disabled(opts.disabled);
        dom::on(&b, "mousedown", |e| e.stop_propagation()).forget();
        let on_move = opts.on_move.clone();
        dom::on(&b, "click", move |e| {
            e.stop_propagation();
            if let Some(f) = &on_move {
                f(edge);
            }
        })
        .forget();
        let _ = bx.append_child(&b);
    }
    let x = button("unit-btn unit-close");
    x.set_text_content(Some("×"));
    x.set_title(opts.close_title.as_deref().filter(|s| !s.is_empty()).unwrap_or("Schliessen"));
    x.set_disabled(opts.close_disabled);
    dom::on(&x, "mousedown", |e| e.stop_propagation()).forget();
    let on_close = opts.on_close.clone();
    dom::on(&x, "click", move |e| {
        e.stop_propagation();
        if let Some(f) = &on_close {
            f();
        }
    })
    .forget();
    let _ = bx.append_child(&x);
    bx
}

/// Nur das × (Content und Notebooks haben keine Pfeil-Symbole). JS-Standardtitel: 'Schliessen'.
pub fn build_close_button(on_close: Rc<dyn Fn()>, title: &str) -> HtmlElement {
    let x = button("unit-btn unit-close");
    x.set_text_content(Some("×"));
    x.set_title(if title.is_empty() { "Schliessen" } else { title });
    dom::on(&x, "mousedown", |e| e.stop_propagation()).forget();
    dom::on(&x, "click", move |e| {
        e.stop_propagation();
        on_close();
    })
    .forget();
    x.unchecked_into()
}

fn update_area_controls() {
    let many = all_areas().len() > 1;
    for area in all_areas() {
        let bx = &area.tabbar.controls;
        bx.set_text_content(Some(""));
        let id1 = area.id.clone();
        let id2 = area.id.clone();
        let _ = bx.append_child(&build_unit_controls(UnitControlsOpts {
            disabled: !many,
            close_disabled: !many,
            close_title: Some(
                if many {
                    "Bereich schliessen (Dateien wandern in den anderen Bereich)"
                } else {
                    "Der letzte Datei-Bereich laesst sich nicht schliessen"
                }
                .to_string(),
            ),
            on_move: Some(Rc::new(move |edge: &str| move_area(&id1, None, edge))),
            on_close: Some(Rc::new(move || {
                let id = id2.clone();
                spawn_local(async move { close_area(&id).await });
            })),
        }));
    }
}

// ---------- Baum der Datei-Bereiche ----------

fn build_node(node: &Node, path: Vec<usize>) -> HtmlElement {
    match node {
        Node::Leaf { id } => get_area(id).map(|a| a.el.clone()).unwrap_or_else(|| dom::div("")),
        Node::Split { dir, children, sizes } => {
            let dir_s = match dir {
                entropy_core::dock_model::Dir::Row => "row",
                entropy_core::dock_model::Dir::Col => "col",
            };
            let bx = dom::div(&format!("dock-split dock-dir-{dir_s}"));
            // JS: alle Griffe eines Knotens teilen node.sizes
            let node_sizes: Shared<Vec<f64>> = shared(sizes.clone());
            for (i, child) in children.iter().enumerate() {
                let cell = dom::div("dock-cell");
                dom::set_style(&cell, "flex", &format!("{} 1 0", sizes.get(i).copied().unwrap_or(1.0)));
                let mut p = path.clone();
                p.push(i);
                let _ = cell.append_child(&build_node(child, p));
                let _ = bx.append_child(&cell);
                if i + 1 < children.len() {
                    let _ = bx.append_child(&build_resizer(dir_s == "row", node_sizes.clone(), path.clone(), i, &bx));
                }
            }
            bx
        }
    }
}

fn build_resizer(row: bool, node_sizes: Shared<Vec<f64>>, path: Vec<usize>, i: usize, bx: &HtmlElement) -> HtmlElement {
    let grip = dom::div(&format!("dock-resizer dock-resizer-{}", if row { "row" } else { "col" }));
    let bx = bx.clone();
    dom::on(&grip, "mousedown", move |e: Event| {
        e.prevent_default();
        let cells: Vec<HtmlElement> = (0..bx.children().length())
            .filter_map(|k| bx.children().item(k))
            .filter(|c| dom::has_class(c, "dock-cell"))
            .filter_map(|c| c.dyn_into::<HtmlElement>().ok())
            .collect();
        let (Some(a), Some(b)) = (cells.get(i).cloned(), cells.get(i + 1).cloned()) else { return };
        let ra = rect_of(&a);
        let rb = rect_of(&b);
        let total = if row { ra.width + rb.width } else { ra.height + rb.height };
        let start = if row { ra.left } else { ra.top };
        let sizes: Shared<Vec<f64>> = shared(node_sizes.borrow().clone());
        let share = {
            let s = sizes.borrow();
            s.get(i).copied().unwrap_or(1.0) + s.get(i + 1).copied().unwrap_or(1.0)
        };
        {
            let mut s = sizes.borrow_mut();
            while s.len() < i + 2 {
                s.push(1.0);
            }
        }
        body_style(if row { "col-resize" } else { "row-resize" }, "none");
        let ls: Shared<Vec<Listener>> = shared(Vec::new());
        let s2 = sizes.clone();
        let mv = dom::on(&document(), "mousemove", move |ev: Event| {
            let Some(me) = ev.dyn_ref::<MouseEvent>() else { return };
            let pos = (if row { me.client_x() } else { me.client_y() }) as f64 - start;
            let frac = clamp(pos / total, 0.1, 0.9);
            let mut s = s2.borrow_mut();
            s[i] = share * frac;
            s[i + 1] = share * (1.0 - frac);
            dom::set_style(&a, "flex", &format!("{} 1 0", s[i]));
            dom::set_style(&b, "flex", &format!("{} 1 0", s[i + 1]));
        });
        let ls2 = ls.clone();
        let path = path.clone();
        let node_sizes = node_sizes.clone();
        let up = dom::on(&document(), "mouseup", move |_| {
            stop_listeners(&ls2);
            body_style("", "");
            let s = sizes.borrow().clone();
            if let Some(t) = tree() {
                set_tree(set_sizes_at(&t, &path, &s));
            }
            *node_sizes.borrow_mut() = s;
            schedule_save();
        });
        ls.borrow_mut().push(mv);
        ls.borrow_mut().push(up);
    })
    .forget();
    grip
}

fn render_tree() {
    let Some(root) = dom::by_id("area-tree") else { return };
    let Some(t) = tree() else { return };
    let saved = capture_scroll(&root);
    let node = build_node(&t, Vec::new());
    root.replace_children_with_node_1(&node);
    restore_scroll(saved);
    request_measure_all();
    update_area_controls();
    mount_toggle_buttons();
    bus::fire("theme:apply-panels", crate::args![]);
    schedule_save();
}

// ---------- Bereiche anlegen, verschieben, schliessen ----------

fn create_area_at(target_id: Option<String>, edge: &str) -> AreaRef {
    let edge = parse_edge(edge).unwrap_or(Edge::Right);
    let split = get_active_area().and_then(|a| a.s.borrow().split);
    let area = build_area(AreaOpts { id: None, view_mode: None, split });
    let t = tree().unwrap_or_else(|| leaf(&area.id));
    let target = target_id.filter(|id| get_area(id).is_some() && leaves(&t).contains(id));
    let nt = match target {
        Some(tid) => insert_at(&t, &tid, &area.id, edge),
        None => insert_at_root(&t, &area.id, edge),
    };
    set_tree(nt);
    render_tree();
    area
}

fn move_area(id: &str, target_id: Option<String>, edge: &str) {
    if all_areas().len() < 2 || target_id.as_deref() == Some(id) {
        return;
    }
    let (Some(t), Some(e)) = (tree(), parse_edge(edge)) else { return };
    set_tree(move_leaf(&t, id, target_id.as_deref(), e));
    render_tree();
}

fn remove_area(id: &str) {
    let Some(area) = get_area(id) else { return };
    if all_areas().len() < 2 {
        return;
    }
    let was_active = get_active_area().map_or(false, |a| Rc::ptr_eq(&a, &area));
    if let Some(t) = tree() {
        if let Some(nt) = remove_leaf(&t, id) {
            set_tree(nt);
        }
    }
    destroy_area(&area);
    render_tree();
    if was_active {
        if let Some(first) = tree_leaves().first() {
            set_active_area(first);
        }
    }
    emit("entropy:tabs-changed", JsValue::UNDEFINED);
}

/// × am Bereich: die Dateien wandern in den benachbarten Bereich, nichts geht verloren.
async fn close_area(id: &str) {
    let Some(area) = get_area(id) else { return };
    if all_areas().len() < 2 {
        return;
    }
    let order = tree_leaves();
    let idx = order.iter().position(|x| x == id);
    let neighbour = idx.and_then(|i| order.get(i + 1).cloned().or_else(|| if i > 0 { order.get(i - 1).cloned() } else { None }));
    let target = neighbour.and_then(|n| get_area(&n));
    let ids: Vec<TabId> = area.tabs().iter().map(|t| t.id).collect();
    match target {
        Some(target) if !ids.is_empty() => move_tabs(ids, &target, None).await,
        _ => remove_area(id),
    }
}

// ---------- Einheiten am Rand (Notebooks, Content) ----------

fn col_width_of(side: &str) -> f64 {
    col_width(get_f64(if side == "left" { "colWidthLeft" } else { "colWidthRight" }))
}

/// Content liegt nur links oder rechts; Altwerte (oben, unten) werden zu rechts.
fn toc_edge() -> &'static str {
    if get_str("tocSide") == "left" {
        "left"
    } else {
        "right"
    }
}

fn notebook_side() -> &'static str {
    if get_str("notebookSide") == "right" {
        "right"
    } else {
        "left"
    }
}

fn layout_units() {
    let saved = dom::by_id("body").map(|b| capture_scroll(&b)).unwrap_or_default();
    for side in ["left", "right"] {
        let mut members: Vec<HtmlElement> = Vec::new();
        if let Some(nb) = unit_notebooks() {
            if notebook_side() == side {
                members.push(nb);
            }
        }
        if let Some(toc) = unit_toc() {
            if toc_edge() == side {
                members.push(toc);
            }
        }
        if let Some(col) = dom::by_id(&format!("col-{side}")) {
            fill_column(&col, side, &members);
        }
    }
    restore_scroll(saved);
    request_measure_all();
}

fn fill_column(col: &HtmlElement, side: &'static str, members: &[HtmlElement]) {
    col.set_text_content(Some(""));
    if members.is_empty() {
        dom::set_style(col, "display", "none");
        return;
    }
    dom::set_style(col, "display", "flex");
    dom::set_style(col, "width", &format!("{}px", col_width_of(side)));
    let split = stack_split(get_f64("stackSplit"));
    for (i, unit) in members.iter().enumerate() {
        let wrap = dom::div("dock-unit");
        let flex = if members.len() == 1 {
            "1 1 0".to_string()
        } else {
            format!("{} 1 0", if i == 0 { split } else { 1.0 - split })
        };
        dom::set_style(&wrap, "flex", &flex);
        let _ = wrap.append_child(unit);
        let _ = col.append_child(&wrap);
        if i == 0 && members.len() > 1 {
            let grip = dom::div("stack-resizer");
            let c = col.clone();
            dom::on(&grip, "mousedown", move |e| start_stack_resize(&e, &c)).forget();
            let _ = col.append_child(&grip);
        }
    }
    let grip = dom::div(&format!("panel-resizer panel-resizer-{}", if side == "left" { "left" } else { "right" }));
    grip.set_title("Breite ziehen");
    let c = col.clone();
    dom::on(&grip, "mousedown", move |e| start_col_resize(&e, &c, side)).forget();
    let _ = col.append_child(&grip);
}

fn start_col_resize(e: &Event, col: &HtmlElement, side: &'static str) {
    e.prevent_default();
    body_style("col-resize", "none");
    let ls: Shared<Vec<Listener>> = shared(Vec::new());
    let c = col.clone();
    let mv = dom::on(&document(), "mousemove", move |ev: Event| {
        let Some(me) = ev.dyn_ref::<MouseEvent>() else { return };
        let r = rect_of(&c);
        let x = me.client_x() as f64;
        let w = if side == "left" { x - r.left } else { r.right() - x };
        dom::set_style(&c, "width", &format!("{}px", clamp(w.round(), 160.0, 700.0)));
    });
    let ls2 = ls.clone();
    let c = col.clone();
    let up = dom::on(&document(), "mouseup", move |_| {
        stop_listeners(&ls2);
        body_style("", "");
        // parseInt(col.style.width, 10)
        let w = c.style().get_property_value("width").unwrap_or_default();
        let n: String = w.chars().take_while(|ch| ch.is_ascii_digit()).collect();
        let v = n.parse::<i64>().map(Value::from).unwrap_or(Value::Null);
        set_setting(if side == "left" { "colWidthLeft" } else { "colWidthRight" }, v);
        request_measure_all();
    });
    ls.borrow_mut().push(mv);
    ls.borrow_mut().push(up);
}

fn start_stack_resize(e: &Event, col: &HtmlElement) {
    e.prevent_default();
    body_style("row-resize", "none");
    let wraps = dom::query_all(col, ":scope > .dock-unit");
    let ls: Shared<Vec<Listener>> = shared(Vec::new());
    let c = col.clone();
    let mv = dom::on(&document(), "mousemove", move |ev: Event| {
        let Some(me) = ev.dyn_ref::<MouseEvent>() else { return };
        let r = rect_of(&c);
        let frac = clamp((me.client_y() as f64 - r.top) / r.height, 0.15, 0.85);
        if wraps.len() >= 2 {
            dom::set_style(&wraps[0], "flex", &format!("{} 1 0", frac));
            dom::set_style(&wraps[1], "flex", &format!("{} 1 0", 1.0 - frac));
        }
        dom::set_attr(&c, "data-split", &frac.to_string());
    });
    let ls2 = ls.clone();
    let c = col.clone();
    let up = dom::on(&document(), "mouseup", move |_| {
        stop_listeners(&ls2);
        body_style("", "");
        if let Some(s) = c.get_attribute("data-split").filter(|s| !s.is_empty()) {
            if let Ok(n) = s.parse::<f64>() {
                set_setting("stackSplit", json!(n));
            }
        }
    });
    ls.borrow_mut().push(mv);
    ls.borrow_mut().push(up);
}

fn unit_detail(unit: &str, visible: bool) -> JsValue {
    let d = dom::obj();
    dom::set(&d, "unit", &JsValue::from_str(unit));
    dom::set(&d, "visible", &JsValue::from_bool(visible));
    d
}

/// Notebooks oder Content ein- (Element) oder ausblenden (None). name: "notebooks" | "toc"
pub fn set_unit(name: &str, element: Option<HtmlElement>) {
    let visible = element.is_some();
    match name {
        "notebooks" => UNIT_NOTEBOOKS.with(|u| *u.borrow_mut() = element),
        "toc" => UNIT_TOC.with(|u| *u.borrow_mut() = element),
        _ => return,
    }
    layout_units();
    emit("entropy:unit-visibility", unit_detail(name, visible));
    update_toggle_buttons();
}

pub fn refresh_units() {
    layout_units();
}

/// Die Seite, an der Content haengt (links oder rechts), hat sich geaendert.
pub fn set_toc_edge(edge: &str) {
    if edge != "left" && edge != "right" {
        return;
    }
    set_setting("tocSide", json!(edge));
    layout_units();
    emit("entropy:unit-visibility", unit_detail("toc", unit_toc().is_some()));
}

// ---------- Knoepfe fuer Notebooks und Content (Reiterleiste) ----------

const NOTEBOOK_ICON: &str = "<svg viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" aria-hidden=\"true\">\
<path d=\"M3 6.5A1.5 1.5 0 0 1 4.5 5h4.6l2 2h8.4A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z\" \
fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linejoin=\"round\"/>\
<path d=\"M3 10h18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\"/></svg>";
const TOC_ICON: &str = "<svg viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" \
stroke-width=\"1.6\" stroke-linecap=\"round\"><path d=\"M4 6h2M9 6h11M4 12h2M9 12h11M4 18h2M9 18h11\"/></svg>";

fn create_toggle_buttons() {
    let nb = el("button", "tab-bar-btn", None);
    nb.set_title("Notebooks ein-/ausblenden");
    nb.set_inner_html(NOTEBOOK_ICON);
    dom::on(&nb, "click", |_| bus::fire("notebooks:toggle", crate::args![])).forget();

    let toc = el("button", "tab-bar-btn", None);
    toc.set_title("Content ein-/ausblenden");
    toc.set_inner_html(TOC_ICON);
    let t2 = toc.clone();
    dom::on(&toc, "click", move |_| {
        if dom::has_class(&t2, "unavailable") {
            return;
        }
        bus::fire("toc:toggle", crate::args![]);
    })
    .forget();
    NB_BTN.with(|b| *b.borrow_mut() = Some(nb));
    TOC_BTN.with(|b| *b.borrow_mut() = Some(toc));
}

fn mount_toggle_buttons() {
    let first_id = tree_leaves().first().cloned().unwrap_or_default();
    let Some(first) = get_area(&first_id) else { return };
    let (Some(nb), Some(toc)) = (NB_BTN.with(|b| b.borrow().clone()), TOC_BTN.with(|b| b.borrow().clone())) else {
        return;
    };
    let _ = first.tabbar.actions.append_with_node_2(&nb, &toc);
    update_toggle_buttons();
}

pub fn update_toggle_buttons() {
    let (Some(nb), Some(toc)) = (NB_BTN.with(|b| b.borrow().clone()), TOC_BTN.with(|b| b.borrow().clone())) else {
        return;
    };
    dom::toggle_class(&nb, "active", unit_notebooks().is_some());
    let tab = get_active_area().and_then(|a| active_tab_of(&a));
    let md_active = tab.map_or(true, |t| !is_viewer_tab(&t));
    dom::toggle_class(&toc, "unavailable", !md_active);
    dom::toggle_class(&toc, "active", unit_toc().is_some() && md_active);
    toc.set_title(if md_active { "Content ein-/ausblenden" } else { "Content gibt es nur fuer Markdown-Dateien" });
}

// ---------- Ziehen ----------

fn consume_drag_flag() -> bool {
    DRAG_FLAG.with(|f| f.replace(false))
}

#[derive(Clone, Debug)]
enum Payload {
    Tabs { area_id: String, tab_ids: Vec<TabId> },
    File { paths: Vec<String> },
    External { paths: Vec<String> },
    Toc,
    Notebooks,
    Area { area_id: String },
}

#[derive(Clone)]
enum Target {
    UnitEdge(Edge),
    Root(Edge),
    Edge { area: AreaRef, edge: Edge, rect: Rect },
    Tabs { area: AreaRef, index: usize, rect: Rect },
    Merge { area: AreaRef, rect: Rect },
}

fn tab_rects(area: &AreaRef) -> Vec<Rect> {
    dom::query_all(&area.tabbar.list, ".tab").iter().map(|t| rect_of(t)).collect()
}

/// Reiter, Dateien aus dem Notebook und Dateien von aussen werden gleich behandelt.
fn is_tab_like(p: &Payload) -> bool {
    matches!(p, Payload::Tabs { .. } | Payload::File { .. } | Payload::External { .. })
}

/// Welche Kennung bekommt der Bereich, der beim Ablegen entsteht oder wandert?
fn moving_id_of(p: &Payload) -> String {
    match p {
        Payload::Area { area_id } => area_id.clone(),
        Payload::Tabs { area_id, tab_ids } => {
            if let Some(src) = get_area(area_id) {
                if tab_ids.len() == src.s.borrow().tabs.len() {
                    return src.id.clone();
                }
            }
            "__neu__".into()
        }
        _ => "__neu__".into(),
    }
}

fn is_same_area(p: &Payload, area: &AreaRef) -> bool {
    matches!(p, Payload::Area { area_id } if *area_id == area.id)
}

/// Ablegen am Rand eines Bereichs (aeussere Viertel); sonst None.
fn area_edge_at(area: &AreaRef, x: f64, y: f64, p: &Payload) -> Option<Target> {
    if is_same_area(p, area) {
        return None;
    }
    let rect = rect_of(&area.el);
    let edge = area_edge((x - rect.left) / rect.width, (y - rect.top) / rect.height)?;
    Some(Target::Edge { area: area.clone(), edge, rect })
}

fn compute_target(x: f64, y: f64, p: &Payload) -> Option<Target> {
    let body = rect_of(&dom::by_id("body")?);

    // Notebooks und Content: linker oder rechter Rand (stehen dort untereinander)
    if matches!(p, Payload::Toc | Payload::Notebooks) {
        return unit_edge((x - body.left) / body.width).map(Target::UnitEdge);
    }

    let tree_rect = rect_of(&dom::by_id("area-tree")?);
    if !tree_rect.contains(x, y) {
        return None;
    }

    let hit = document().element_from_point(x as f32, y as f32)?.closest(".area").ok().flatten()?;
    let area = get_area(&hit.get_attribute("data-area-id").unwrap_or_default())?;
    let rect = rect_of(&area.el);
    let bar = rect_of(&area.tabbar.el);

    // Reiterleiste eines Bereichs hat Vorrang (einsortieren)
    if is_tab_like(p) && y >= bar.top && y <= bar.bottom() {
        return Some(Target::Tabs { area: area.clone(), index: tab_index_at(&tab_rects(&area), x), rect: bar });
    }

    // Schmale Randstreifen: an den Rand des ganzen Baums andocken (oben ist die Reiterleiste)
    let m = 22.0;
    if all_areas().len() > 1 || is_tab_like(p) {
        if let Some(root) = root_edge(x, y, &tree_rect, m) {
            // Gleiches Ergebnis wie am Rand des Bereichs: nur den Vorschlag am Bereich zeigen
            if !is_same_area(p, &area) {
                if let Some(t) = tree() {
                    if same_layout(
                        &t,
                        &moving_id_of(p),
                        &Place { target_id: Some(area.id.clone()), edge: root },
                        &Place { target_id: None, edge: root },
                    ) {
                        return Some(Target::Edge { area, edge: root, rect });
                    }
                }
            }
            return Some(Target::Root(root));
        }
    }

    if let Some(t) = area_edge_at(&area, x, y, p) {
        return Some(t);
    }
    if is_tab_like(p) {
        return Some(Target::Merge { area, rect });
    }
    None
}

fn overlay_rect(t: &Target) -> Option<Rect> {
    Some(match t {
        Target::UnitEdge(edge) => unit_overlay(&rect_of(&dom::by_id("body")?), *edge),
        Target::Root(edge) => root_overlay(&rect_of(&dom::by_id("area-tree")?), *edge),
        Target::Edge { edge, rect, .. } => edge_overlay(rect, *edge),
        Target::Tabs { area, index, rect } => tab_line_overlay(&tab_rects(area), *index, rect),
        Target::Merge { rect, .. } => *rect,
    })
}

// Vorschau der Zielzone (beim Ziehen mit der Maus und beim Ziehen von aussen)
fn show_overlay(target: Option<&Target>) {
    let Some(target) = target else {
        hide_overlay();
        return;
    };
    let ov = OVERLAY.with(|o| o.borrow().clone()).unwrap_or_else(|| {
        let e = dom::div("dock-overlay");
        let _ = dom::body().append_child(&e);
        OVERLAY.with(|o| *o.borrow_mut() = Some(e.clone()));
        e
    });
    let Some(r) = overlay_rect(target) else { return };
    dom::set_style(&ov, "display", "block");
    dom::set_style(&ov, "left", &format!("{}px", r.left));
    dom::set_style(&ov, "top", &format!("{}px", r.top));
    dom::set_style(&ov, "width", &format!("{}px", r.width));
    dom::set_style(&ov, "height", &format!("{}px", r.height));
    dom::toggle_class(&ov, "dock-overlay-line", matches!(target, Target::Tabs { .. }));
}

fn hide_overlay() {
    if let Some(o) = OVERLAY.with(|o| o.borrow_mut().take()) {
        o.remove();
    }
}

struct DragState {
    started: bool,
    ghost: Option<HtmlElement>,
    target: Option<Target>,
}

fn begin_drag(e: &MouseEvent, payload: Payload, label: String) {
    if e.button() != 0 {
        return;
    }
    // Keine Textmarkierung beim Ziehen: schon beim Druecken unterdruecken, bei Ziehbeginn loeschen
    e.prevent_default();
    dom::add_class(&dom::body(), "dock-pressing");
    let start_x = e.client_x() as f64;
    let start_y = e.client_y() as f64;
    let st: Shared<DragState> = shared(DragState { started: false, ghost: None, target: None });
    let ls: Shared<Vec<Listener>> = shared(Vec::new());

    let cleanup: Rc<dyn Fn()> = {
        let ls = ls.clone();
        let st = st.clone();
        Rc::new(move || {
            stop_listeners(&ls);
            let b = dom::body();
            dom::remove_class(&b, "dock-dragging");
            dom::remove_class(&b, "dock-pressing");
            if let Some(g) = st.borrow_mut().ghost.take() {
                g.remove();
            }
            hide_overlay();
        })
    };

    let payload = Rc::new(payload);
    let (st1, p1) = (st.clone(), payload.clone());
    let on_move = dom::on_capture(&document(), "mousemove", move |ev: Event| {
        let Some(me) = ev.dyn_ref::<MouseEvent>() else { return };
        let (x, y) = (me.client_x() as f64, me.client_y() as f64);
        if !st1.borrow().started {
            if (x - start_x).hypot(y - start_y) < 6.0 {
                return;
            }
            if let Ok(Some(sel)) = dom::window().get_selection() {
                let _ = sel.remove_all_ranges();
            }
            dom::add_class(&dom::body(), "dock-dragging");
            let ghost = el("div", "dock-ghost", Some(&label));
            let _ = dom::body().append_child(&ghost);
            let mut s = st1.borrow_mut();
            s.started = true;
            s.ghost = Some(ghost);
        }
        ev.prevent_default();
        if let Some(g) = st1.borrow().ghost.as_ref() {
            dom::set_style(g, "left", &format!("{}px", x + 12.0));
            dom::set_style(g, "top", &format!("{}px", y + 8.0));
        }
        let target = compute_target(x, y, &p1);
        show_overlay(target.as_ref());
        st1.borrow_mut().target = target;
    });

    let (st2, c2, p2) = (st.clone(), cleanup.clone(), payload.clone());
    let on_up = dom::on_capture(&document(), "mouseup", move |_| {
        let (was_started, drop) = {
            let s = st2.borrow();
            (s.started, if s.started { s.target.clone() } else { None })
        };
        c2();
        if !was_started {
            return;
        }
        DRAG_FLAG.with(|f| f.set(true));
        dom::set_timeout(60, || DRAG_FLAG.with(|f| f.set(false)));
        if let Some(t) = drop {
            let p = (*p2).clone();
            spawn_local(async move { apply_drop(&p, t).await });
        }
    });

    let (st3, c3) = (st.clone(), cleanup.clone());
    let on_key = dom::on_capture(&document(), "keydown", move |ev: Event| {
        if ev.dyn_ref::<KeyboardEvent>().map_or(false, |k| k.key() == "Escape") {
            {
                let mut s = st3.borrow_mut();
                s.target = None;
                s.started = true;
            }
            c3();
        }
    });
    let mut l = ls.borrow_mut();
    l.push(on_move);
    l.push(on_up);
    l.push(on_key);
}

async fn apply_drop(p: &Payload, t: Target) {
    match p {
        Payload::Toc => {
            if let Target::UnitEdge(e) | Target::Root(e) | Target::Edge { edge: e, .. } = &t {
                set_toc_edge(edge_str(*e));
            }
        }
        Payload::Notebooks => {
            if let Target::UnitEdge(e) = &t {
                let _ = bus::execute("notebooks:set-side", crate::args![edge_str(*e)]).await;
            }
        }
        Payload::Area { area_id } => match &t {
            Target::Edge { area, edge, .. } => move_area(area_id, Some(area.id.clone()), edge_str(*edge)),
            Target::Root(edge) => move_area(area_id, None, edge_str(*edge)),
            _ => {}
        },
        Payload::File { paths } | Payload::External { paths } => drop_paths(paths.clone(), t).await,
        Payload::Tabs { tab_ids, .. } => {
            let ids = tab_ids.clone();
            match t {
                Target::Tabs { area, index, .. } => move_tabs(ids, &area, Some(index)).await,
                Target::Merge { area, .. } => move_tabs(ids, &area, None).await,
                Target::Edge { area, edge, .. } => move_tabs_to_new_area(ids, Some(area.id.clone()), edge_str(edge)).await,
                Target::Root(edge) => move_tabs_to_new_area(ids, None, edge_str(edge)).await,
                Target::UnitEdge(_) => {}
            }
        }
    }
}

/// Oeffnet Dateien an der Zielzone (Reiterleiste, Mitte eines Bereichs oder Rand = neuer Bereich).
/// Ist eine Datei schon offen, wird ihr Reiter dorthin verschoben.
async fn drop_paths(paths: Vec<String>, t: Target) {
    let open = |path: &str| all_tabs().into_iter().find(|x| x.path().as_deref() == Some(path));
    let usable: Vec<String> =
        paths.into_iter().filter(|p| open(p).is_some() || file_kind(p) != FileKind::External).collect();
    if usable.is_empty() {
        return;
    }

    let (area, mut index, new_area) = match &t {
        Target::Edge { area, edge, .. } => {
            let a = create_area_at_api(Some(area.id.clone()), edge_str(*edge));
            (Some(a.clone()), None, Some(a))
        }
        Target::Root(edge) => {
            let a = create_area_at_api(None, edge_str(*edge));
            (Some(a.clone()), None, Some(a))
        }
        Target::Tabs { area, index, .. } => (Some(area.clone()), Some(*index), None),
        Target::Merge { area, .. } => (Some(area.clone()), None, None),
        Target::UnitEdge(_) => (None, None, None),
    };
    let Some(area) = area else { return };
    let mut opened = 0;
    for path in &usable {
        let id: Option<TabId> = if let Some(existing) = open(path) {
            move_tabs(vec![existing.id], &area, index).await;
            Some(existing.id)
        } else {
            let r = bus::execute("files:open", crate::args![path.as_str(), area.id.as_str()]).await;
            let id = r.ok().and_then(|v| v.as_f64()).map(|n| n as TabId);
            if let (Some(id), Some(_)) = (id, index) {
                move_tabs(vec![id], &area, index).await;
            }
            id
        };
        if id.is_some() {
            opened += 1;
            if let Some(i) = index.as_mut() {
                *i += 1;
            }
        }
    }
    if let Some(na) = new_area {
        if opened == 0 && na.tabs().is_empty() {
            remove_area(&na.id);
        }
    }
}

fn create_area_at_api(target_id: Option<String>, edge: &str) -> AreaRef {
    let a = create_area_at(target_id, edge);
    attach_area_drag(&a);
    a
}

/// Datei aus dem Notebook ziehen (aus notebooks.rs).
pub fn begin_file_drag(e: &MouseEvent, path: &str) {
    begin_drag(e, Payload::File { paths: vec![path.to_string()] }, base_name(path).to_string());
}

/// Kopfzeile von Content ziehen (aus toc.rs).
pub fn begin_toc_drag(e: &MouseEvent) {
    begin_drag(e, Payload::Toc, "Content".into());
}

/// Kopfzeile der Notebooks ziehen (aus notebooks.rs).
pub fn begin_notebooks_drag(e: &MouseEvent) {
    begin_drag(e, Payload::Notebooks, "Notebooks".into());
}

fn attach_area_drag(area: &AreaRef) {
    let bar = area.tabbar.el.clone();
    let w = Rc::downgrade(area);
    dom::on(&area.tabbar.el, "mousedown", move |e: Event| {
        let Some(area) = w.upgrade() else { return };
        let Some(target) = e.target() else { return };
        let is = |x: &HtmlElement| {
            target.dyn_ref::<web_sys::Node>().map_or(false, |n| n.is_same_node(Some(x)))
        };
        if !is(&bar) && !is(&area.tabbar.list) && !is(&area.tabbar.controls) {
            return;
        }
        if let Some(me) = e.dyn_ref::<MouseEvent>() {
            begin_drag(me, Payload::Area { area_id: area.id.clone() }, "Datei-Bereich".into());
        }
    })
    .forget();
}

// ---------- Dateien von aussen (Dateimanager) ----------
// Tauri faengt Datei-Drops ab; das Fenster bekommt eigene Ereignisse mit Pfaden und Position.
// ABWEICHUNG: statt getCurrentWebview().onDragDropEvent werden die vier Tauri-Ereignisse
// tauri://drag-enter, -over, -drop und -leave einzeln abonniert (gleiche Daten).

fn point(p: &JsValue) -> Option<(f64, f64)> {
    let pos = dom::get(p, "position");
    if !pos.is_object() {
        return None;
    }
    let k = {
        let r = dom::window().device_pixel_ratio();
        if r == 0.0 || r.is_nan() {
            1.0
        } else {
            r
        }
    };
    Some((dom::get_f64(&pos, "x")? / k, dom::get_f64(&pos, "y")? / k))
}

fn paths_of(p: &JsValue) -> Vec<String> {
    dom::from_js::<Vec<String>>(&dom::get(p, "paths")).unwrap_or_default()
}

async fn init_external_drop() {
    if !ipc::is_tauri() {
        return;
    }
    let paths: Shared<Vec<String>> = shared(Vec::new());
    let res: Result<(), String> = async {
        let p1 = paths.clone();
        ipc::listen("tauri://drag-enter", move |p| {
            *p1.borrow_mut() = paths_of(&p);
            let list = p1.borrow().clone();
            let t = point(&p).and_then(|(x, y)| compute_target(x, y, &Payload::External { paths: list }));
            show_overlay(t.as_ref());
        })
        .await?;
        let p2 = paths.clone();
        ipc::listen("tauri://drag-over", move |p| {
            let list = p2.borrow().clone();
            let t = point(&p).and_then(|(x, y)| compute_target(x, y, &Payload::External { paths: list }));
            show_overlay(t.as_ref());
        })
        .await?;
        ipc::listen("tauri://drag-leave", move |_| hide_overlay()).await?;
        let p3 = paths.clone();
        ipc::listen("tauri://drag-drop", move |p| {
            hide_overlay();
            let given = paths_of(&p);
            let dropped = if !given.is_empty() { given } else { p3.borrow().clone() };
            p3.borrow_mut().clear();
            let t = point(&p).and_then(|(x, y)| compute_target(x, y, &Payload::External { paths: dropped.clone() }));
            let Some(t) = t else { return };
            if dropped.is_empty() {
                return;
            }
            spawn_local(async move {
                // Mitte eines Bereichs mit offener Markdown-Datei: erst fragen (Oeffnen oder Einfuegen)
                let choose_area = match &t {
                    Target::Merge { area, .. } => match active_tab_of(area) {
                        Some(tab) if !is_viewer_tab(&tab) => Some(area.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(area) = choose_area {
                    set_active_area(&area.id);
                    let list = dom::to_js(&dropped);
                    let _ = bus::execute("drop:choose", vec![list, JsValue::from_str(&area.id)]).await;
                } else {
                    drop_paths(dropped, t).await;
                }
            });
        })
        .await?;
        Ok(())
    }
    .await;
    if let Err(err) = res {
        web_sys::console::warn_2(&JsValue::from_str("Ziehen von Dateien von aussen nicht verfuegbar:"), &JsValue::from_str(&err));
    }
}

// ---------- Speichern und Wiederherstellen des letzten Standes ----------

fn schedule_save() {
    if let Some(t) = SAVE_TIMER.with(|s| s.take()) {
        dom::clear_timeout(t);
    }
    let t = dom::set_timeout(300, save_layout);
    SAVE_TIMER.with(|s| s.set(Some(t)));
}

/// Speichert sofort (beim Beenden).
pub fn save_layout_now() {
    if let Some(t) = SAVE_TIMER.with(|s| s.take()) {
        dom::clear_timeout(t);
    }
    save_layout();
}

fn save_layout() {
    // Solange der letzte Stand noch wiederhergestellt wird, darf er nicht ueberschrieben werden
    let Some(t) = tree() else { return };
    if RESTORING.with(|r| r.get()) {
        return;
    }
    let mut areas = Map::new();
    for a in all_areas() {
        let snap = snapshot_tabs(&a);
        let (view_mode, split) = {
            let s = a.s.borrow();
            (s.view_mode.clone(), s.split)
        };
        let mut o = Map::new();
        o.insert("viewMode".into(), json!(view_mode));
        if let Some(sp) = split {
            o.insert("split".into(), json!(sp));
        }
        o.insert("active".into(), json!(snap.active));
        o.insert("tabs".into(), serde_json::to_value(&snap.tabs).unwrap_or(Value::Array(Vec::new())));
        areas.insert(a.id.clone(), Value::Object(o));
    }
    let mut layout = Map::new();
    layout.insert("v".into(), json!(SESSION_VERSION));
    layout.insert("tree".into(), serde_json::to_value(&t).unwrap_or(Value::Null));
    layout.insert("areas".into(), Value::Object(areas));
    if let Some(a) = get_active_area() {
        layout.insert("active".into(), json!(a.id));
    }
    set_setting("dockLayout", Value::Object(layout));
}

/// Baut die Datei-Bereiche aus dem gespeicherten Stand (oder einen einzelnen Bereich).
pub fn init_dock() {
    let session = normalize_session(&get_setting("dockLayout"));
    if let Some(session) = session {
        for id in leaves(&session.tree) {
            let s = session.areas.get(&id);
            build_area(AreaOpts {
                id: Some(id.clone()),
                view_mode: s.map(|s| s.view_mode.clone()),
                split: s.and_then(|s| s.split),
            });
        }
        set_tree(session.tree.clone());
        RESTORED.with(|r| *r.borrow_mut() = Some(session));
        RESTORING.with(|r| r.set(true));
    } else {
        let area = build_area(AreaOpts { id: Some(new_area_id()), ..Default::default() });
        set_tree(leaf(&area.id));
    }
    for area in all_areas() {
        attach_area_drag(&area);
    }

    set_dock_api(DockApi {
        begin_tab_drag: Rc::new(|e: &MouseEvent, area: AreaRef, ids: Vec<TabId>| {
            let name = ids.first().and_then(|id| area.tabs().into_iter().find(|t| t.id == *id)).map(|t| t.name());
            let label = tab_drag_label(ids.len(), &name.unwrap_or_default());
            begin_drag(e, Payload::Tabs { area_id: area.id.clone(), tab_ids: ids }, label);
        }),
        close_area: Rc::new(|id: &str| {
            let id = id.to_string();
            spawn_local(async move { close_area(&id).await });
        }),
        consume_drag_flag: Rc::new(consume_drag_flag),
        create_area_at: Rc::new(|target: Option<String>, edge: &str| create_area_at_api(target, edge)),
        drop_paths: Rc::new(|paths: Vec<String>, area: AreaRef| -> futures::future::LocalBoxFuture<'static, ()> {
            let rect = rect_of(&area.el);
            Box::pin(drop_paths(paths, Target::Merge { area, rect }))
        }),
        move_area: Rc::new(|id: &str, target: Option<String>, edge: &str| move_area(id, target, edge)),
        remove_area: Rc::new(|id: &str| remove_area(id)),
    });

    create_toggle_buttons();
    render_tree();
    let restored_active = RESTORED.with(|r| r.borrow().as_ref().map(|s| s.active.clone()));
    match restored_active.filter(|id| get_area(id).is_some()) {
        Some(id) => set_active_area(&id),
        None => {
            if let Some(first) = tree_leaves().first() {
                set_active_area(first);
            }
        }
    }

    dom::listen_doc("entropy:layout-changed", |_| schedule_save()).forget();
    dom::listen_doc("entropy:area-active", |_| {
        update_toggle_buttons();
        schedule_save();
    })
    .forget();
    dom::listen_doc("entropy:tab-activated", |_| {
        update_toggle_buttons();
        schedule_save();
    })
    .forget();
    dom::listen_doc("entropy:tab-edited", |_| schedule_save()).forget();
    dom::listen_doc("entropy:tabs-changed", |_| schedule_save()).forget();
    dom::on(&dom::window(), "resize", |_| request_measure_all()).forget();
    dom::on(&dom::window(), "blur", |_| save_layout_now()).forget();
    dom::on(&dom::window(), "pagehide", |_| save_layout_now()).forget();
    spawn_local(init_external_drop());
}

/// Oeffnet einen gespeicherten Reiter wieder. Gibt die Reiter-Id zurueck oder None (Datei fehlt).
async fn restore_tab(spec: &SessionTab, area: &AreaRef) -> Option<TabId> {
    let in_tauri = ipc::is_tauri();
    let opts = OpenOpts {
        pinned: spec.pinned,
        group: spec.group.clone(),
        zoom: Some(spec.zoom),
        cursor: spec.cursor,
        scroll: spec.scroll,
        ..Default::default()
    };
    let store = drafts();
    let draft = spec.draft_id.as_deref().and_then(|id| store.load(id));
    let meta = |viewer: Option<&str>| crate::area_registry::TabMeta {
        path: spec.path.clone(),
        viewer: viewer.map(str::to_string),
        ..Default::default()
    };
    let result: Result<Option<TabId>, JsValue> = async {
        if let Some(path) = spec.path.as_deref() {
            let kind = file_kind(path);
            let name = base_name(path).to_string();
            if kind == FileKind::Pdf || kind == FileKind::Sheet {
                if !in_tauri {
                    return Ok(None);
                }
                if !ipc::exists(path).await.map_err(|e| JsValue::from_str(&e))? {
                    return Ok(None);
                }
                return open_tab(&name, Some(String::new()), meta(Some(kind.as_str())), Some(area.id.clone()), opts.clone())
                    .await
                    .map(Some);
            }
            if !is_editor_kind(kind) {
                return Ok(None);
            }
            let disk = if in_tauri { ipc::read_text_file(path).await.ok() } else { None };
            // Entwurf mit anderem Text als die Platte: ungespeicherte Aenderungen kehren zurueck
            if let Some(d) = &draft {
                if Some(&d.text) != disk.as_ref() {
                    let known = d.base.clone().or_else(|| disk.clone());
                    let conflict = matches!((&disk, &known), (Some(a), Some(b)) if a != b);
                    let o = OpenOpts {
                        dirty: true,
                        disk: Some(known),
                        draft_id: spec.draft_id.clone(),
                        // Die Datei hat sich seit dem Entwurf von aussen geaendert: gelber Hinweis
                        conflict,
                        ..opts.clone()
                    };
                    return open_tab(&name, Some(d.text.clone()), meta(None), Some(area.id.clone()), o).await.map(Some);
                }
            }
            if let Some(id) = &spec.draft_id {
                store.remove(id);
            }
            // Datei fehlt oder ist nicht lesbar
            let Some(disk) = disk else { return Ok(None) };
            return open_tab(&name, Some(disk), meta(None), Some(area.id.clone()), opts.clone()).await.map(Some);
        }
        // Neue, nie gespeicherte Datei: nur als Entwurf
        let Some(d) = &draft else { return Ok(None) };
        let name = if !spec.name.is_empty() {
            spec.name.clone()
        } else if !d.name.is_empty() {
            d.name.clone()
        } else {
            "Unbenannt.md".to_string()
        };
        let o = OpenOpts { dirty: true, disk: Some(None), draft_id: spec.draft_id.clone(), ..opts.clone() };
        open_tab(&name, Some(d.text.clone()), crate::area_registry::TabMeta::default(), Some(area.id.clone()), o)
            .await
            .map(Some)
    }
    .await;
    match result {
        Ok(id) => id,
        Err(err) => {
            let what = spec.path.clone().unwrap_or_else(|| spec.name.clone());
            web_sys::console::warn_3(&JsValue::from_str("Reiter konnte nicht wiederhergestellt werden:"), &JsValue::from_str(&what), &err);
            None
        }
    }
}

/// Stellt den letzten Stand wieder her: alle Reiter in ihren Bereichen, Reihenfolge, aktiver
/// Reiter je Bereich, angeheftet, Gruppen, Zoom, Cursor und Scrollposition. Fehlende Dateien
/// werden uebersprungen; ungespeicherte Entwuerfe kommen zurueck.
pub async fn restore_session() {
    let Some(session) = RESTORED.with(|r| r.borrow().clone()) else {
        RESTORING.with(|r| r.set(false));
        return;
    };
    let original = get_active_area();
    let mut active_ids: Vec<(String, Option<TabId>)> = Vec::new();
    for id in tree_leaves() {
        let (Some(spec), Some(area)) = (session.areas.get(&id), get_area(&id)) else { continue };
        set_active_area(&area.id);
        let mut ids: Vec<Option<TabId>> = Vec::new();
        for tab_spec in &spec.tabs {
            ids.push(restore_tab(tab_spec, &area).await);
        }
        let chosen = if spec.active >= 0 && ids.get(spec.active as usize).copied().flatten().is_some() {
            ids[spec.active as usize]
        } else {
            ids.iter().filter_map(|x| *x).last()
        };
        active_ids.push((id.clone(), chosen));
    }
    for (_, tab_id) in &active_ids {
        if let Some(tid) = tab_id {
            let _ = bus::execute("tabs:activate", crate::args![*tid]).await;
        }
    }
    // Bereiche ohne einen wiederhergestellten Reiter entfallen (der letzte bleibt)
    for id in tree_leaves() {
        if let Some(area) = get_area(&id) {
            if area.tabs().is_empty() && all_areas().len() > 1 {
                remove_area(&id);
            }
        }
    }
    RESTORING.with(|r| r.set(false));
    let target = get_area(&session.active).or(original).map(|a| a.id.clone()).or_else(|| tree_leaves().first().cloned());
    if let Some(t) = target {
        set_active_area(&t);
    }
    // Entwuerfe, die zu keinem Reiter mehr gehoeren, aufraeumen
    let keep: Vec<String> = all_tabs().iter().filter_map(|t| t.d.borrow().draft_id.clone()).filter(|d| !d.is_empty()).collect();
    drafts().prune(&keep);
    save_layout();
}
