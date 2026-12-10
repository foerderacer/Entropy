//! Vorbild: src/modules/viewer.js
//!
//! Viewer-Tabs fuer Dateien, die nicht im Markdown-Editor laufen (PDF, Tabellen).
//! Jeder Tab behaelt seine Instanz, damit ungespeicherte Aenderungen beim
//! Tab-Wechsel erhalten bleiben. Geoeffnete Dateien werden beobachtet und bei
//! Aenderung auf der Platte neu geladen.
//!
//! ABWEICHUNG: Tabellen werden nicht mehr im Browser (sheet-io.js) gelesen und geschrieben,
//! sondern ueber die Tauri-Befehle `sheet_load { path }` (liefert die Arbeitsmappe) und
//! `sheet_save { path, workbook }`. Die berechneten Formelwerte (JS: computeValue) werden
//! dabei nicht mitgegeben; das Backend muss sie selbst ermitteln.
use crate::area_registry::{find_tab, get_active_area, get_area, AreaRef, TabId, TabRef, ViewerCtl};
use crate::bus;
use crate::dom::{self, el};
use crate::ipc;
use crate::modules::bar_overflow::{setup_bar_overflow, OverflowItem};
use crate::modules::dialogs::show_message;
use crate::modules::file_open::show_open_with_menu;
use crate::modules::popup_menu::MenuItem;
use crate::modules::viewers::pdf_viewer::{PdfViewer, PdfViewerOpts};
use crate::modules::viewers::sheet_editor::{SheetEditor, SheetEditorHooks};
use entropy_core::file_types::{base_name, ext_of};
use entropy_core::sheet_model::Workbook;
use entropy_core::shell_logic::{copy_path_with_ext, save_loss_hint};
use serde::Serialize;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlElement;

#[derive(Clone)]
enum Impl {
    Pdf(PdfViewer),
    Sheet(SheetEditor),
}

/// Viewer-Instanz eines Reiters (JS: inst).
pub struct ViewerInstance {
    pub tab_id: TabId,
    /// Bereich, in dem die Instanz haengt (Id)
    area_id: RefCell<String>,
    path: RefCell<Option<String>>,
    name: RefCell<String>,
    kind: String,
    bytes: Option<Rc<Vec<u8>>>,
    dirty: Cell<bool>,
    save_choice: Cell<bool>,
    ignore_until: Cell<f64>,
    root: HtmlElement,
    title: HtmlElement,
    status: HtmlElement,
    banner: HtmlElement,
    body: HtmlElement,
    imp: RefCell<Option<Impl>>,
    unwatch: RefCell<Option<ipc::Unwatch>>,
}
impl ViewerInstance {
    /// Ungespeicherte Aenderungen (Tabellen)
    pub fn dirty(&self) -> bool {
        self.dirty.get()
    }
    pub fn name(&self) -> String {
        self.name.borrow().clone()
    }
    fn imp(&self) -> Option<Impl> {
        self.imp.borrow().clone()
    }
}
type Inst = Rc<ViewerInstance>;

thread_local! {
    static INSTANCES: RefCell<HashMap<TabId, Inst>> = RefCell::new(HashMap::new());
}

fn instance(id: TabId) -> Option<Inst> {
    INSTANCES.with(|m| m.borrow().get(&id).cloned())
}
fn all_instances() -> Vec<Inst> {
    INSTANCES.with(|m| m.borrow().values().cloned().collect())
}

fn tab_zoom(inst: &ViewerInstance) -> f64 {
    find_tab(inst.tab_id).and_then(|t| t.d.borrow().zoom).unwrap_or(100.0)
}

fn msg(text: String) {
    spawn_local(async move { show_message(&text, "info").await });
}

fn set_zoom_of(imp: &Impl, pct: f64) {
    match imp {
        Impl::Pdf(p) => p.set_zoom_percent(pct, true),
        Impl::Sheet(s) => s.set_zoom_percent(pct),
    }
}

/// Viewer-Teil eines Datei-Bereichs (PDF und Tabellen). Jeder Tab behaelt seine
/// Instanz; sichtbar ist je Bereich hoechstens eine. Die Instanzen gehoeren zum
/// Reiter und wandern mit ihm in einen anderen Bereich.
pub fn create_viewer(area: &AreaRef) {
    {
        let mut s = area.s.borrow_mut();
        s.viewer_shown = false;
        s.viewer_active_id = None;
    }
    let w = Rc::downgrade(area);
    let apply_zoom: Rc<dyn Fn()> = Rc::new(move || {
        let Some(area) = w.upgrade() else { return };
        for inst in all_instances() {
            if *inst.area_id.borrow() == area.id {
                if let Some(imp) = inst.imp() {
                    set_zoom_of(&imp, tab_zoom(&inst));
                }
            }
        }
    });
    let w = Rc::downgrade(area);
    let az = apply_zoom.clone();
    let show: Rc<dyn Fn(TabRef)> = Rc::new(move |tab: TabRef| {
        let Some(area) = w.upgrade() else { return };
        area.s.borrow_mut().viewer_shown = true;
        dom::add_class(&area.el, "viewer-active");
        for inst in all_instances() {
            if *inst.area_id.borrow() == area.id {
                dom::set_style(&inst.root, "display", "none");
            }
        }
        area.s.borrow_mut().viewer_active_id = Some(tab.id);
        let inst = match instance(tab.id) {
            Some(i) => i,
            None => {
                let i = create_instance(&tab, &area);
                INSTANCES.with(|m| m.borrow_mut().insert(tab.id, i.clone()));
                i
            }
        };
        dom::set_style(&inst.root, "display", "flex");
        az();
    });
    let w = Rc::downgrade(area);
    let hide: Rc<dyn Fn()> = Rc::new(move || {
        let Some(area) = w.upgrade() else { return };
        {
            let mut s = area.s.borrow_mut();
            s.viewer_shown = false;
            s.viewer_active_id = None;
        }
        dom::remove_class(&area.el, "viewer-active");
    });
    let w = Rc::downgrade(area);
    // Instanz eines Reiters, der in diesen Bereich verschoben wurde.
    let adopt: Rc<dyn Fn(TabId)> = Rc::new(move |tab_id: TabId| {
        let Some(area) = w.upgrade() else { return };
        let Some(inst) = instance(tab_id) else { return };
        if *inst.area_id.borrow() == area.id {
            return;
        }
        *inst.area_id.borrow_mut() = area.id.clone();
        dom::set_style(&inst.root, "display", "none");
        let _ = area.viewer_pane.append_child(&inst.root);
    });
    area.h.borrow_mut().viewer = Some(Rc::new(ViewerCtl { show, hide, adopt, apply_zoom }));
}

/// JS: viewerInstance(tabId)
pub fn viewer_instance(tab_id: TabId) -> Option<Rc<ViewerInstance>> {
    instance(tab_id)
}

fn active_instance() -> Option<Inst> {
    get_active_area().and_then(|a| a.s.borrow().viewer_active_id).and_then(instance)
}

pub fn init_viewer() {
    bus::register("viewer:can-close", |a| async move {
        let id = bus::arg_f64(&a, 0).map(|n| n as TabId).unwrap_or(0);
        let Some(inst) = instance(id) else { return Ok(JsValue::TRUE) };
        if !inst.dirty() {
            return Ok(JsValue::TRUE);
        }
        let ok = dom::window()
            .confirm_with_message(&format!("\"{}\" hat ungespeicherte Aenderungen. Trotzdem schliessen?", inst.name()))
            .unwrap_or(false);
        Ok(JsValue::from_bool(ok))
    });

    bus::register("viewer:close", |a| async move {
        let id = bus::arg_f64(&a, 0).map(|n| n as TabId).unwrap_or(0);
        let Some(inst) = instance(id) else { return bus::ok() };
        if let Some(u) = inst.unwatch.borrow_mut().take() {
            u.stop();
        }
        match inst.imp() {
            Some(Impl::Pdf(p)) => p.destroy(),
            Some(Impl::Sheet(s)) => s.destroy(),
            None => {}
        }
        inst.root.remove();
        INSTANCES.with(|m| m.borrow_mut().remove(&id));
        bus::ok()
    });

    bus::register("viewer:save", |_a| async move {
        if let Some(inst) = active_instance() {
            save(&inst).await;
        }
        bus::ok()
    });

    bus::register("viewer:save-as", |_a| async move {
        if let Some(inst) = active_instance() {
            save_as(&inst, None).await;
        }
        bus::ok()
    });

    bus::register("viewer:is-active", |_a| async move {
        Ok(JsValue::from_bool(get_active_area().map_or(false, |a| a.s.borrow().viewer_shown)))
    });
}

// ---------- Instanz ----------

fn create_instance(tab: &TabRef, area: &AreaRef) -> Inst {
    let (path, name, kind, bytes) = {
        let d = tab.d.borrow();
        (
            d.meta.path.clone().filter(|p| !p.is_empty()),
            d.name.clone(),
            d.meta.viewer.clone().unwrap_or_default(),
            d.meta.bytes.clone(),
        )
    };
    let root = dom::div("viewer-instance");
    let bar = dom::div("viewer-bar");
    let title = el("span", "viewer-title", Some(&name));
    title.set_title(path.as_deref().unwrap_or(&name));
    let _ = bar.append_child(&title);
    let status = el("span", "viewer-status", None);
    let _ = bar.append_child(&status);
    let spacer = el("span", "viewer-spacer", None);
    let _ = bar.append_child(&spacer);
    let banner = dom::div("viewer-banner");
    dom::set_style(&banner, "display", "none");
    let body = dom::div("viewer-body");

    let inst: Inst = Rc::new(ViewerInstance {
        tab_id: tab.id,
        area_id: RefCell::new(area.id.clone()),
        path: RefCell::new(path),
        name: RefCell::new(name),
        kind,
        bytes,
        dirty: Cell::new(false),
        save_choice: Cell::new(false),
        ignore_until: Cell::new(0.0),
        root: root.clone(),
        title,
        status,
        banner: banner.clone(),
        body: body.clone(),
        imp: RefCell::new(None),
        unwatch: RefCell::new(None),
    });

    let mut overflow: Vec<OverflowItem> = Vec::new();
    let mut button = |label: &str, title_text: &str, f: Rc<dyn Fn(HtmlElement)>| {
        let b = el("button", "sheet-btn", Some(label));
        b.set_title(title_text);
        let f2 = f.clone();
        let b2 = b.clone();
        dom::on(&b, "click", move |_| f2(b2.clone())).forget();
        let _ = bar.append_child(&b);
        let menu_label = label.strip_suffix(" ▾").unwrap_or(label).to_string();
        overflow.push(OverflowItem {
            el: b.clone(),
            menu_item: Rc::new(move |anchor: &HtmlElement| {
                let f = f.clone();
                let anchor = anchor.clone();
                MenuItem::new(&menu_label, move || f(anchor.clone()))
            }),
        });
        b
    };
    if inst.kind == "sheet" {
        let i = Rc::downgrade(&inst);
        button(
            "Speichern",
            "Speichern (Strg+S)",
            Rc::new(move |_: HtmlElement| {
                if let Some(i) = i.upgrade() {
                    spawn_local(async move { save(&i).await });
                }
            }),
        );
    }
    let i = Rc::downgrade(&inst);
    button(
        "Neu laden",
        "Datei neu von der Platte laden",
        Rc::new(move |_: HtmlElement| {
            if let Some(i) = i.upgrade() {
                spawn_local(async move { reload(&i, true).await });
            }
        }),
    );
    let i = Rc::downgrade(&inst);
    button(
        "Oeffnen mit ▾",
        "In einem anderen Programm oeffnen",
        Rc::new(move |anchor: HtmlElement| {
            let Some(i) = i.upgrade() else { return };
            let Some(path) = i.path.borrow().clone() else { return };
            let r = anchor.get_bounding_client_rect();
            spawn_local(async move { show_open_with_menu(&path, r.left(), r.bottom() + 2.0).await });
        }),
    );
    let _ = root.append_child(&bar);
    // JS: inst.fitBar (die Leiste muss so lange leben wie die Instanz)
    std::mem::forget(setup_bar_overflow(&bar, overflow));

    let _ = root.append_child(&banner);
    let _ = root.append_child(&body);
    let _ = area.viewer_pane.append_child(&root);

    let i = inst.clone();
    spawn_local(async move {
        if let Err(err) = open(&i).await {
            show_error(&i, &err);
        }
    });
    inst
}

fn show_error(inst: &ViewerInstance, err: &str) {
    inst.body.set_text_content(Some(""));
    let b = dom::div("viewer-error");
    b.set_text_content(Some(&format!("Datei konnte nicht geladen werden: {err}")));
    let _ = inst.body.append_child(&b);
}

async fn read_bytes(inst: &ViewerInstance) -> Result<Vec<u8>, String> {
    let path = inst.path.borrow().clone();
    if let (Some(b), None) = (&inst.bytes, &path) {
        return Ok(b.as_ref().clone());
    }
    match path {
        Some(p) if ipc::is_tauri() => ipc::read_file(&p).await,
        _ => Err("Nur in der Desktop-App verfuegbar".into()),
    }
}

/// Arbeitsmappe ueber das Backend laden (ersetzt sheet-io.js loadWorkbook).
async fn load_workbook(inst: &ViewerInstance) -> Result<Workbook, String> {
    let path = inst.path.borrow().clone();
    match path {
        Some(p) if ipc::is_tauri() => {
            #[derive(Serialize)]
            struct A<'a> {
                path: &'a str,
            }
            ipc::invoke("sheet_load", &A { path: &p }).await
        }
        _ => Err("Nur in der Desktop-App verfuegbar".into()),
    }
}

async fn open(inst: &Inst) -> Result<(), String> {
    inst.status.set_text_content(Some("Laedt ..."));
    if inst.kind == "pdf" {
        let bytes = read_bytes(inst).await?;
        let tab_id = inst.tab_id;
        let w = Rc::downgrade(inst);
        let opts = PdfViewerOpts {
            on_fit_zoom: Some(Rc::new(move |pct: f64| {
                let Some(i) = w.upgrade() else { return };
                let area_id = i.area_id.borrow().clone();
                if let Some(f) = get_area(&area_id).and_then(|a| a.hook_set_zoom()) {
                    f(pct, true, find_tab(tab_id));
                }
            })),
        };
        let pdf = PdfViewer::new(&inst.body, opts);
        pdf.set_zoom_percent(tab_zoom(inst), false);
        *inst.imp.borrow_mut() = Some(Impl::Pdf(pdf.clone()));
        pdf.load(&bytes).await.map_err(|e| dom::err_text(&e))?;
    } else {
        let wb = load_workbook(inst).await?;
        let w1 = Rc::downgrade(inst);
        let w2 = Rc::downgrade(inst);
        let hooks = SheetEditorHooks {
            on_dirty: Some(Rc::new(move || {
                if let Some(i) = w1.upgrade() {
                    set_dirty(&i, true);
                }
            })),
            on_save: Some(Rc::new(move || {
                if let Some(i) = w2.upgrade() {
                    spawn_local(async move { save(&i).await });
                }
            })),
        };
        let ed = SheetEditor::new(&inst.body, wb, hooks);
        ed.set_zoom_percent(tab_zoom(inst));
        *inst.imp.borrow_mut() = Some(Impl::Sheet(ed));
    }
    inst.status.set_text_content(Some(""));
    watch_file(inst).await;
    Ok(())
}

async fn reload(inst: &Inst, ask_if_dirty: bool) {
    if inst.dirty()
        && ask_if_dirty
        && !dom::window().confirm_with_message("Ungespeicherte Aenderungen verwerfen und neu laden?").unwrap_or(false)
    {
        return;
    }
    let res: Result<(), String> = async {
        match inst.imp() {
            Some(Impl::Pdf(p)) => {
                let bytes = read_bytes(inst).await?;
                p.load(&bytes).await.map_err(|e| dom::err_text(&e))?;
            }
            Some(Impl::Sheet(s)) => {
                let wb = load_workbook(inst).await?;
                s.replace_workbook(wb);
                s.set_zoom_percent(tab_zoom(inst));
            }
            None => return Err("kein Viewer".into()),
        }
        Ok(())
    }
    .await;
    match res {
        Ok(()) => {
            set_dirty(inst, false);
            dom::set_style(&inst.banner, "display", "none");
        }
        Err(err) => {
            inst.status.set_text_content(Some("Neu laden fehlgeschlagen"));
            dom::log_err(&err);
        }
    }
}

fn set_dirty(inst: &ViewerInstance, dirty: bool) {
    inst.dirty.set(dirty);
    inst.status.set_text_content(Some(if dirty { "geaendert" } else { "" }));
    dom::toggle_class(&inst.title, "dirty", dirty);
}

// ---------- Beobachten ----------

async fn watch_file(inst: &Inst) {
    let Some(path) = inst.path.borrow().clone() else { return };
    if !ipc::is_tauri() {
        return;
    }
    if let Some(u) = inst.unwatch.borrow_mut().take() {
        u.stop();
    }
    let w = Rc::downgrade(inst);
    let res = ipc::watch(&path, false, 400, move |event| {
        let Some(i) = w.upgrade() else { return };
        if dom::now() < i.ignore_until.get() {
            return;
        }
        let t = dom::get(&event, "type");
        if t.is_object() && js_sys::Reflect::has(&t, &JsValue::from_str("access")).unwrap_or(false) {
            return;
        }
        on_external_change(&i);
    })
    .await;
    match res {
        Ok(u) => *inst.unwatch.borrow_mut() = Some(u),
        Err(err) => web_sys::console::warn_2(&JsValue::from_str("Datei kann nicht beobachtet werden:"), &JsValue::from_str(&err)),
    }
}

fn on_external_change(inst: &Inst) {
    if !inst.dirty() {
        let i = inst.clone();
        spawn_local(async move { reload(&i, false).await });
        return;
    }
    inst.banner.set_text_content(Some("Die Datei wurde ausserhalb von Entropy geaendert. "));
    let btn_reload = el("button", "sheet-btn", Some("Neu laden (eigene Aenderungen verwerfen)"));
    let w = Rc::downgrade(inst);
    dom::on(&btn_reload, "click", move |_| {
        if let Some(i) = w.upgrade() {
            spawn_local(async move { reload(&i, false).await });
        }
    })
    .forget();
    let btn_ignore = el("button", "sheet-btn", Some("Ignorieren"));
    let banner = inst.banner.clone();
    dom::on(&btn_ignore, "click", move |_| dom::set_style(&banner, "display", "none")).forget();
    let _ = inst.banner.append_with_node_2(&btn_reload, &btn_ignore);
    dom::set_style(&inst.banner, "display", "flex");
}

// ---------- Speichern (Variante A: Warnung beim ersten Speichern) ----------

/// 'copy' | 'overwrite' | None (abgebrochen)
async fn ask_save_mode(inst: &ViewerInstance) -> Option<String> {
    let source_type = match inst.imp() {
        Some(Impl::Sheet(s)) => s.wb().source.as_ref().map(|x| x.kind.clone()).unwrap_or_default(),
        _ => String::new(),
    };
    let overlay = dom::div("modal-overlay");
    let modal = dom::div("modal modal-medium");
    let _ = modal.append_child(&el("h3", "", Some("Speichern")));
    let p = el("p", "viewer-save-hint", None);
    p.set_text_content(Some(&format!(
        "Entropy bearbeitet nur die Grundfunktionen. {} Soll die Originaldatei ueberschrieben oder eine Kopie gespeichert werden?",
        save_loss_hint(&source_type)
    )));
    let _ = modal.append_child(&p);
    let actions = dom::div("modal-actions");
    let cancel = el("button", "", Some("Abbrechen"));
    let copy = el("button", "", Some("Als Kopie speichern ..."));
    let over = el("button", "primary", Some("Ueberschreiben"));
    let _ = actions.append_with_node_3(&cancel, &copy, &over);
    let _ = modal.append_child(&actions);
    let _ = overlay.append_child(&modal);

    let ov = overlay.clone();
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let done: Rc<dyn Fn(JsValue)> = {
            let ov = ov.clone();
            Rc::new(move |v: JsValue| {
                ov.remove();
                let _ = resolve.call1(&JsValue::NULL, &v);
            })
        };
        let d = done.clone();
        dom::on(&cancel, "click", move |_| d(JsValue::NULL)).forget();
        let d = done.clone();
        dom::on(&copy, "click", move |_| d(JsValue::from_str("copy"))).forget();
        let d = done.clone();
        dom::on(&over, "click", move |_| d(JsValue::from_str("overwrite"))).forget();
        let d = done.clone();
        let ov2 = ov.clone();
        dom::on(&ov, "click", move |e| {
            let is_overlay = e.target().map_or(false, |t| {
                t.dyn_ref::<web_sys::Node>().map_or(false, |n| n.is_same_node(Some(&ov2)))
            });
            if is_overlay {
                d(JsValue::NULL);
            }
        })
        .forget();
    });
    let _ = dom::body().append_child(&overlay);
    let _ = over.focus();
    wasm_bindgen_futures::JsFuture::from(promise).await.ok().and_then(|v| v.as_string())
}

async fn save(inst: &Inst) {
    if inst.kind != "sheet" {
        return;
    }
    let Some(Impl::Sheet(ed)) = inst.imp() else { return };
    if !ipc::is_tauri() {
        msg("Speichern ist nur in der Desktop-App verfuegbar.".into());
        return;
    }
    ed.commit_edit();
    let path = inst.path.borrow().clone().unwrap_or_default();
    if !inst.save_choice.get() {
        let Some(choice) = ask_save_mode(inst).await else { return };
        if choice == "copy" {
            if !save_as(inst, Some(copy_path_with_ext(&path))).await {
                return;
            }
        } else {
            write_out(inst, &path).await;
        }
        inst.save_choice.set(true);
        return;
    }
    write_out(inst, &path).await;
}

/// Speichern unter: Ort und Namen neu waehlen. Tabellen werden im selben Format
/// geschrieben, PDF wird als Kopie abgelegt. Danach zeigt der Tab auf die neue Datei.
/// Gibt true zurueck, wenn gespeichert wurde.
async fn save_as(inst: &Inst, default_path: Option<String>) -> bool {
    if !ipc::is_tauri() {
        msg("Speichern ist nur in der Desktop-App verfuegbar.".into());
        return false;
    }
    let path = inst.path.borrow().clone();
    let name = inst.name();
    let ext = ext_of(path.as_deref().unwrap_or(&name));
    let filters = if ext.is_empty() { Vec::new() } else { vec![ipc::DialogFilter::new(&ext.to_uppercase(), &[ext.as_str()])] };
    let default = default_path.filter(|d| !d.is_empty()).or(path.clone()).unwrap_or(name);
    let target = ipc::save_dialog(ipc::SaveOptions { filters, default_path: Some(default), title: None }).await.ok().flatten();
    let Some(target) = target.filter(|t| !t.is_empty()) else { return false };
    match inst.imp() {
        Some(Impl::Sheet(ed)) if inst.kind == "sheet" => {
            ed.commit_edit();
            if !write_out(inst, &target).await {
                return false;
            }
        }
        _ => {
            let res = match read_bytes(inst).await {
                Ok(bytes) => ipc::write_file(&target, &bytes).await,
                Err(e) => Err(e),
            };
            if let Err(err) = res {
                msg(format!("Speichern fehlgeschlagen: {err}"));
                return false;
            }
        }
    }
    let new_name = base_name(&target).to_string();
    *inst.path.borrow_mut() = Some(target.clone());
    *inst.name.borrow_mut() = new_name.clone();
    inst.title.set_text_content(Some(&new_name));
    inst.title.set_title(&target);
    inst.save_choice.set(true);
    let _ = bus::execute(
        "tabs:rename",
        crate::args![JsValue::from(inst.tab_id), JsValue::from_str(&new_name), JsValue::from_str(&target)],
    )
    .await;
    watch_file(inst).await;
    true
}

async fn write_out(inst: &Inst, path: &str) -> bool {
    let Some(Impl::Sheet(ed)) = inst.imp() else { return false };
    inst.status.set_text_content(Some("Speichert ..."));
    #[derive(Serialize)]
    struct A<'a> {
        path: &'a str,
        workbook: &'a Workbook,
    }
    let wb = ed.workbook();
    inst.ignore_until.set(dom::now() + 2000.0);
    match ipc::invoke::<()>("sheet_save", &A { path, workbook: &wb }).await {
        Ok(()) => {
            inst.ignore_until.set(dom::now() + 1500.0);
            set_dirty(inst, false);
            inst.status.set_text_content(Some("Gespeichert"));
            let w = Rc::downgrade(inst);
            dom::set_timeout(2000, move || {
                if let Some(i) = w.upgrade() {
                    if !i.dirty() {
                        i.status.set_text_content(Some(""));
                    }
                }
            });
            true
        }
        Err(err) => {
            inst.status.set_text_content(Some("Speichern fehlgeschlagen"));
            msg(format!("Speichern fehlgeschlagen: {err}"));
            false
        }
    }
}
