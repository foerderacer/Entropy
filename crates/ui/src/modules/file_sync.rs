//! Vorbild: src/modules/file-sync.js
//!
//! Abgleich von Markdown-Dateien mit der Platte:
//!  - Auto-Speichern je Reiter (Verzoegerung aus den Einstellungen)
//!  - Beobachten der Datei: Aenderungen durch ein anderes Programm werden uebernommen
//!    (still ohne eigene Aenderungen, sonst Hinweis mit Wahl)
//!  - Speichern ueberschreibt nie eine fremde Aenderung, ohne dass der Nutzer es will
use crate::area_registry::{
    active_tab_of, all_tabs, area_of_tab, find_tab, get_active_area, get_area, get_tab_text, is_viewer_tab, Area, TabId,
    TabRef,
};
use crate::bus;
use crate::dom::{self, emit, el};
use crate::ipc;
use crate::modules::drafts::{drafts, new_draft_id};
use entropy_core::draft_store::DraftInput;
use entropy_core::external_change::{can_overwrite, decide_external_change, ExternalChangeAction};
use entropy_core::file_types::{base_name, ext_of};
use entropy_core::shell_logic::copy_path;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

const DRAFT_DELAY: i32 = 1000; // ms nach der letzten Eingabe

thread_local! {
    /// tabId -> Timeout (Auto-Speichern)
    static TIMERS: RefCell<HashMap<TabId, i32>> = RefCell::new(HashMap::new());
    /// tabId -> unwatch (None = Beobachtung wird gerade eingerichtet)
    static WATCHERS: RefCell<HashMap<TabId, Option<ipc::Unwatch>>> = RefCell::new(HashMap::new());
    /// tabId -> Timeout (Entwurf sichern)
    static DRAFT_TIMERS: RefCell<HashMap<TabId, i32>> = RefCell::new(HashMap::new());
}

fn clear_map_timer(map: &'static std::thread::LocalKey<RefCell<HashMap<TabId, i32>>>, id: TabId) {
    if let Some(t) = map.with(|m| m.borrow_mut().remove(&id)) {
        dom::clear_timeout(t);
    }
}

fn emit_dirty(tab_id: TabId, dirty: bool) {
    let d = dom::obj();
    dom::set(&d, "tabId", &JsValue::from(tab_id));
    dom::set(&d, "dirty", &JsValue::from_bool(dirty));
    emit("entropy:tab-dirty", d);
}

// ---------- Platte lesen und schreiben ----------

async fn read_disk(path: &str) -> Option<String> {
    // Datei fehlt oder ist nicht lesbar: None
    ipc::read_text_file(path).await.ok()
}

async fn write_disk(path: &str, text: &str) -> Result<(), String> {
    ipc::write_text_file(path, text).await
}

fn set_dirty(tab: &TabRef, dirty: bool) {
    if tab.dirty() == dirty {
        return;
    }
    tab.d.borrow_mut().dirty = dirty;
    if !dirty {
        drop_draft(Some(tab));
    }
    emit_dirty(tab.id, dirty);
}

// ---------- Entwuerfe ----------
// Ungespeicherte Reiter werden laufend im Hintergrund gesichert. Der Entwurf bleibt nach
// "Nicht speichern" und nach einem Absturz erhalten und kommt beim naechsten Start wieder.

/// Sichert den aktuellen Text eines ungespeicherten Reiters.
pub fn write_draft(tab: Option<&TabRef>) {
    let Some(tab) = tab else { return };
    if is_viewer_tab(tab) || !tab.dirty() {
        return;
    }
    let fresh = tab.d.borrow().draft_id.is_none();
    if fresh {
        tab.d.borrow_mut().draft_id = Some(new_draft_id());
    }
    let text = get_tab_text(tab);
    let (id, input) = {
        let d = tab.d.borrow();
        (
            d.draft_id.clone().unwrap_or_default(),
            DraftInput {
                name: Some(d.name.clone()),
                path: d.meta.path.clone().filter(|p| !p.is_empty()),
                text: Some(text),
                base: d.disk.clone(),
                ts: None,
            },
        )
    };
    let ok = drafts().save(&id, &input, js_sys::Date::now());
    if !ok {
        web_sys::console::warn_1(&JsValue::from_str("Entwurf konnte nicht gesichert werden (Speicher voll?)"));
    }
    // Neu angelegt: der gespeicherte Stand der Reiter muss die Kennung kennen
    if fresh {
        emit("entropy:layout-changed", JsValue::UNDEFINED);
    }
}

fn schedule_draft(tab: &TabRef) {
    clear_map_timer(&DRAFT_TIMERS, tab.id);
    let id = tab.id;
    let t = dom::set_timeout(DRAFT_DELAY, move || {
        DRAFT_TIMERS.with(|m| m.borrow_mut().remove(&id));
        if let Some(t) = find_tab(id) {
            write_draft(Some(&t));
        }
    });
    DRAFT_TIMERS.with(|m| m.borrow_mut().insert(id, t));
}

/// Verwirft den Entwurf eines Reiters (gespeichert oder bewusst geschlossen).
pub fn drop_draft(tab: Option<&TabRef>) {
    let Some(tab) = tab else { return };
    clear_map_timer(&DRAFT_TIMERS, tab.id);
    let id = tab.d.borrow_mut().draft_id.take();
    if let Some(id) = id {
        drafts().remove(&id);
    }
}

/// Sichert sofort alle ungespeicherten Reiter (vor dem Beenden).
pub fn flush_drafts() {
    for tab in all_tabs() {
        if tab.dirty() && !is_viewer_tab(&tab) {
            clear_map_timer(&DRAFT_TIMERS, tab.id);
            write_draft(Some(&tab));
        }
    }
}

// ---------- Speichern ----------

/// Schreibt den Reiter auf die Platte. Ohne force wird nicht geschrieben, wenn die
/// Datei inzwischen von einem anderen Programm geaendert wurde; dann erscheint der
/// Hinweis im Bereich. Gibt true zurueck, wenn geschrieben wurde.
pub async fn save_tab(tab: Option<&TabRef>, force: bool) -> bool {
    let Some(tab) = tab else { return false };
    let Some(path) = tab.path().filter(|p| !p.is_empty()) else { return false };
    if is_viewer_tab(tab) || !ipc::is_tauri() {
        return false;
    }
    let text = get_tab_text(tab);
    if !force {
        let disk = read_disk(&path).await;
        let known = tab.d.borrow().disk.clone();
        if !can_overwrite(known.as_deref(), disk.as_deref()) {
            set_conflict(tab, true);
            return false;
        }
    }
    tab.d.borrow_mut().ignore_until = dom::now() + 2500.0;
    match write_disk(&path, &text).await {
        Ok(()) => {
            {
                let mut d = tab.d.borrow_mut();
                d.ignore_until = dom::now() + 1500.0;
                d.disk = Some(text.clone());
            }
            set_conflict(tab, false);
            // Waehrend des Schreibens weitergetippt? Dann bleibt der Reiter ungespeichert.
            set_dirty(tab, get_tab_text(tab) != text);
            true
        }
        Err(err) => {
            web_sys::console::error_2(&JsValue::from_str("Speichern fehlgeschlagen:"), &JsValue::from_str(&err));
            false
        }
    }
}

fn reset_timer(tab: &TabRef) {
    clear_map_timer(&TIMERS, tab.id);
    // (getSetting('autoSaveDelay') || 120) * 1000
    let secs = match crate::settings::get_f64("autoSaveDelay") {
        Some(n) if n != 0.0 && !n.is_nan() => n,
        _ => 120.0,
    };
    let id = tab.id;
    let t = dom::set_timeout((secs * 1000.0) as i32, move || {
        TIMERS.with(|m| m.borrow_mut().remove(&id));
        if let Some(t) = find_tab(id) {
            if t.dirty() {
                spawn_local(async move {
                    save_tab(Some(&t), false).await;
                });
            }
        }
    });
    TIMERS.with(|m| m.borrow_mut().insert(id, t));
}

// ---------- Beobachten ----------

/// Beobachtet die Datei eines Markdown-Reiters; ohne Pfad oder ausserhalb der Desktop-App passiert nichts.
/// (JS: async, wird ueberall ohne await aufgerufen; hier laeuft die Einrichtung im Hintergrund.)
pub fn track_tab(tab: Option<&TabRef>) {
    let Some(tab) = tab else { return };
    let Some(path) = tab.path().filter(|p| !p.is_empty()) else { return };
    if is_viewer_tab(tab) || !ipc::is_tauri() {
        return;
    }
    if WATCHERS.with(|w| w.borrow().contains_key(&tab.id)) {
        return;
    }
    WATCHERS.with(|w| w.borrow_mut().insert(tab.id, None));
    let tab = tab.clone();
    spawn_local(async move {
        let t2 = tab.clone();
        let res = ipc::watch(&path, false, 400, move |event| {
            if dom::now() < t2.d.borrow().ignore_until {
                return;
            }
            let t = dom::get(&event, "type");
            if t.is_object() && js_sys::Reflect::has(&t, &JsValue::from_str("access")).unwrap_or(false) {
                return;
            }
            let t3 = t2.clone();
            spawn_local(async move { on_external_change(&t3).await });
        })
        .await;
        match res {
            Ok(unwatch) => {
                let keep = WATCHERS.with(|w| w.borrow().contains_key(&tab.id));
                if keep {
                    WATCHERS.with(|w| w.borrow_mut().insert(tab.id, Some(unwatch)));
                } else {
                    unwatch.stop();
                }
            }
            Err(err) => {
                WATCHERS.with(|w| w.borrow_mut().remove(&tab.id));
                web_sys::console::warn_2(&JsValue::from_str("Datei kann nicht beobachtet werden:"), &JsValue::from_str(&err));
            }
        }
    });
}

pub fn untrack_tab(tab_id: TabId) {
    let unwatch = WATCHERS.with(|w| w.borrow_mut().remove(&tab_id)).flatten();
    if let Some(u) = unwatch {
        u.stop();
    }
    clear_map_timer(&TIMERS, tab_id);
}

fn msg(text: String) {
    spawn_local(async move { crate::modules::dialogs::show_message(&text, "info").await });
}

/// Speichert die eigene Fassung als Kopie ("Speichern unter"). Das Original bleibt
/// unveraendert. Danach zeigt der Reiter die Kopie. Gibt true zurueck, wenn gespeichert wurde.
pub async fn save_copy_as(tab: Option<&TabRef>) -> bool {
    let Some(tab) = tab else { return false };
    let Some(original) = tab.path().filter(|p| !p.is_empty()) else { return false };
    if is_viewer_tab(tab) || !ipc::is_tauri() {
        return false;
    }
    let text = get_tab_text(tab);
    let ext = ext_of(&original);
    let filters = if ext == "md" || ext == "markdown" {
        vec![ipc::DialogFilter::new("Markdown", &["md", "markdown"])]
    } else if !ext.is_empty() {
        vec![ipc::DialogFilter::new(&ext.to_uppercase(), &[ext.as_str()])]
    } else {
        Vec::new()
    };
    let path = ipc::save_dialog(ipc::SaveOptions { filters, default_path: Some(copy_path(&original)), title: None })
        .await
        .ok()
        .flatten();
    let Some(path) = path.filter(|p| !p.is_empty()) else { return false };
    if path == original {
        msg("Bitte einen anderen Namen waehlen: Das Original wird nicht ueberschrieben.".into());
        return false;
    }
    if let Err(err) = write_disk(&path, &text).await {
        msg(format!("Speichern fehlgeschlagen: {err}"));
        return false;
    }
    let _ = bus::execute(
        "tabs:rename",
        crate::args![JsValue::from(tab.id), JsValue::from_str(base_name(&path)), JsValue::from_str(&path)],
    )
    .await;
    tab.d.borrow_mut().disk = Some(text.clone());
    set_conflict(tab, false);
    set_dirty(tab, get_tab_text(tab) != text);
    true
}

async fn on_external_change(tab: &TabRef) {
    let Some(live) = find_tab(tab.id) else { return };
    let Some(path) = live.path().filter(|p| !p.is_empty()) else { return };
    // geloescht oder gerade ersetzt: nichts tun
    let Some(disk) = read_disk(&path).await else { return };
    let (known, dirty) = {
        let d = live.d.borrow();
        (d.disk.clone(), d.dirty)
    };
    match decide_external_change(known.as_deref(), Some(&disk), dirty) {
        ExternalChangeAction::Reload => apply_disk_text(&live, &disk),
        ExternalChangeAction::Conflict => set_conflict(&live, true),
        ExternalChangeAction::Ignore => {}
    }
}

/// Uebernimmt Text von der Platte in den Reiter (ohne ihn als geaendert zu markieren).
pub fn apply_disk_text(tab: &TabRef, text: &str) {
    tab.d.borrow_mut().disk = Some(text.to_string());
    let area = area_of_tab(tab.id);
    let shown = area.as_ref().and_then(|a| {
        let s = a.s.borrow();
        if s.active_tab_id == Some(tab.id) {
            s.view.clone()
        } else {
            None
        }
    });
    match (area, shown) {
        (Some(area), Some(view)) => {
            let head = crate::vendor::cm::selection(&view).head.min(crate::vendor::utf16_len(text));
            area.s.borrow_mut().suppress_change = true;
            let len = crate::vendor::cm::doc_length(&view);
            crate::vendor::cm::dispatch(
                &view,
                &crate::vendor::cm::Spec {
                    changes: Some(crate::vendor::cm::Change { from: 0.0, to: Some(len), insert: text.to_string() }),
                    selection: Some(crate::vendor::cm::SelSpec { anchor: head, head: None }),
                    ..Default::default()
                },
            );
            area.s.borrow_mut().suppress_change = false;
            if let Some(f) = area.hook_refresh_now() {
                f();
            }
        }
        _ => {
            let mut d = tab.d.borrow_mut();
            d.state = None;
            d.content = Some(text.to_string());
        }
    }
    set_conflict(tab, false);
    set_dirty(tab, false);
}

// ---------- Hinweis bei Aenderung von aussen ----------

fn set_conflict(tab: &TabRef, on: bool) {
    if tab.d.borrow().conflict == on {
        return;
    }
    tab.d.borrow_mut().conflict = on;
    if let Some(area) = area_of_tab(tab.id) {
        render_banner(&area);
    }
}

/// Zeigt oder versteckt den Hinweis des Bereichs fuer seinen aktiven Reiter.
pub fn render_banner(area: &Area) {
    let banner = &area.banner;
    let tab = active_tab_of(area);
    let tab = match tab {
        Some(t) if t.d.borrow().conflict && !is_viewer_tab(&t) => t,
        _ => {
            dom::set_style(banner, "display", "none");
            banner.set_text_content(Some(""));
            return;
        }
    };
    banner.set_text_content(Some(""));
    let msg_el = el("span", "", Some(&format!("\"{}\" wurde ausserhalb von Entropy geaendert. ", tab.name())));
    let reload = el("button", "sheet-btn", Some("Neu laden (eigene Aenderungen verwerfen)"));
    let t = tab.clone();
    dom::on(&reload, "click", move |_| {
        let t = t.clone();
        spawn_local(async move {
            let path = t.path().unwrap_or_default();
            match read_disk(&path).await {
                Some(disk) => apply_disk_text(&t, &disk),
                None => set_conflict(&t, false),
            }
        });
    })
    .forget();
    let copy = el("button", "sheet-btn", Some("Meine Version als Kopie speichern ..."));
    let t = tab.clone();
    dom::on(&copy, "click", move |_| {
        let t = t.clone();
        spawn_local(async move {
            save_copy_as(Some(&t)).await;
        });
    })
    .forget();
    let _ = banner.append_with_node_3(&msg_el, &reload, &copy);
    dom::set_style(banner, "display", "flex");
}

// ---------- Befehle und Ereignisse ----------

pub fn init_file_sync() {
    bus::register("auto-save:save-now", |_a| async move {
        let tab = get_active_area().and_then(|a| active_tab_of(&a));
        if let Some(tab) = tab {
            if !is_viewer_tab(&tab) {
                save_tab(Some(&tab), false).await;
            }
        }
        bus::ok()
    });

    // Nach "Speichern unter": Datei ist geschrieben, der aktuelle Text ist der Stand der Platte
    bus::register("auto-save:mark-clean", |_a| async move {
        let Some(tab) = get_active_area().and_then(|a| active_tab_of(&a)) else { return bus::ok() };
        let text = get_tab_text(&tab);
        tab.d.borrow_mut().disk = Some(text);
        clear_map_timer(&TIMERS, tab.id);
        set_conflict(&tab, false);
        set_dirty(&tab, false);
        track_tab(Some(&tab));
        bus::ok()
    });

    dom::listen_doc("entropy:tab-edited", |detail| {
        let Some(id) = dom::get_f64(&detail, "tabId") else { return };
        let Some(tab) = find_tab(id as TabId) else { return };
        if tab.path().map_or(false, |p| !p.is_empty()) {
            reset_timer(&tab);
        }
        schedule_draft(&tab);
    })
    .forget();

    // Fenster wird geschlossen oder verliert den Fokus: Entwuerfe nicht verlieren
    dom::on(&dom::window(), "pagehide", |_| flush_drafts()).forget();
    dom::on(&dom::window(), "blur", |_| flush_drafts()).forget();

    dom::listen_doc("entropy:tab-activated", |detail| {
        let id = dom::get_str(&detail, "areaId").unwrap_or_default();
        if let Some(area) = get_area(&id) {
            render_banner(&area);
        }
    })
    .forget();

}
