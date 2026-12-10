//! Vorbild: src/modules/exit-guard.js
//!
//! Beenden mit Ungespeichertem: Fenster "Speichern / Nicht speichern / Abbrechen".
//! Entwuerfe werden laufend gesichert (file_sync.rs); "Nicht speichern" und ein Absturz
//! verlieren also nichts, die Entwuerfe kommen beim naechsten Start wieder.
use crate::area_registry::{all_tabs, is_viewer_tab, TabRef};
use crate::bus;
use crate::dom;
use crate::ipc;
use crate::modules::dialogs::ask_unsaved;
use crate::modules::dock::save_layout_now;
use crate::modules::file_sync::{flush_drafts, save_tab};
use crate::modules::viewer::viewer_instance;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// Reiter mit ungespeicherten Aenderungen (Markdown-Dateien und Tabellen).
pub fn unsaved_tabs() -> Vec<TabRef> {
    all_tabs()
        .into_iter()
        .filter(|t| if is_viewer_tab(t) { viewer_instance(t.id).map_or(false, |i| i.dirty()) } else { t.dirty() })
        .collect()
}

fn prepare_exit() {
    flush_drafts();
    save_layout_now();
}

/// Speichert alle; false, wenn etwas nicht gespeichert werden konnte (Konflikt, abgebrochen).
async fn save_all(tabs: &[TabRef]) -> bool {
    for tab in tabs {
        if is_viewer_tab(tab) {
            let _ = bus::execute("tabs:activate", crate::args![tab.id]).await;
            let _ = bus::execute("viewer:save", crate::args![]).await;
            if viewer_instance(tab.id).map_or(false, |i| i.dirty()) {
                return false;
            }
        } else if tab.path().map_or(false, |p| !p.is_empty()) {
            save_tab(Some(tab), false).await;
            if tab.dirty() {
                // zeigt den Hinweis bei Aenderung von aussen
                let _ = bus::execute("tabs:activate", crate::args![tab.id]).await;
                return false;
            }
        } else {
            let _ = bus::execute("tabs:activate", crate::args![tab.id]).await;
            let _ = bus::execute("file:save-as", crate::args![]).await;
            if tab.dirty() {
                return false;
            }
        }
    }
    true
}

/// Darf das Fenster geschlossen werden? Fragt bei Ungespeichertem nach.
pub async fn confirm_exit() -> bool {
    let dirty = unsaved_tabs();
    if !dirty.is_empty() {
        let names: Vec<String> = dirty.iter().map(|t| t.name()).collect();
        let choice = ask_unsaved(&names).await;
        if choice == "cancel" {
            return false;
        }
        if choice == "save" && !save_all(&dirty).await {
            return false;
        }
    }
    prepare_exit();
    true
}

fn call(obj: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: js_sys::Function = dom::get(obj, method).dyn_into().map_err(|_| JsValue::from_str(&format!("{method} fehlt")))?;
    let arr: js_sys::Array = args.iter().collect();
    f.apply(obj, &arr)
}

async fn await_value(v: JsValue) -> Result<JsValue, JsValue> {
    match v.dyn_into::<js_sys::Promise>() {
        Ok(p) => JsFuture::from(p).await,
        Err(v) => Ok(v),
    }
}

pub fn init_exit_guard() {
    if !ipc::is_tauri() {
        // Browser (Entwicklung): nur sichern, keine Rueckfrage
        dom::on(&dom::window(), "beforeunload", |_| prepare_exit()).forget();
        return;
    }
    // window.__TAURI__.window.getCurrentWindow() (withGlobalTauri)
    let setup = || -> Result<JsValue, JsValue> {
        let tauri = dom::get(&dom::window(), "__TAURI__");
        let wmod = dom::get(&tauri, "window");
        let win = call(&wmod, "getCurrentWindow", &[])?;
        let w2 = win.clone();
        let handler = Closure::<dyn FnMut(JsValue) -> js_sys::Promise>::new(move |event: JsValue| {
            let _ = call(&event, "preventDefault", &[]);
            let win = w2.clone();
            wasm_bindgen_futures::future_to_promise(async move {
                // ABWEICHUNG: JS faengt hier Ausnahmen von confirmExit ab; in Rust gibt es keine.
                let ok = confirm_exit().await;
                if ok {
                    if let Ok(p) = call(&win, "destroy", &[]) {
                        let _ = await_value(p).await;
                    }
                }
                Ok(JsValue::UNDEFINED)
            })
        });
        let p = call(&win, "onCloseRequested", &[handler.as_ref().clone()])?;
        handler.forget();
        Ok(p)
    };
    match setup() {
        Ok(p) => wasm_bindgen_futures::spawn_local(async move {
            if let Err(err) = await_value(p).await {
                web_sys::console::warn_2(&JsValue::from_str("Beenden-Abfrage nicht verfuegbar:"), &err);
            }
        }),
        Err(err) => web_sys::console::warn_2(&JsValue::from_str("Beenden-Abfrage nicht verfuegbar:"), &err),
    }
}
