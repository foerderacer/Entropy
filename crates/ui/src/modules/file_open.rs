//! Vorbild: src/modules/file-open.js
//!
//! Gemeinsamer Einstieg zum Oeffnen von Dateien: waehlt anhand der Endung
//! Texteditor, PDF-Reader, Tabellen-Editor oder ein externes Programm.
//! Dazu das Menue "Oeffnen mit ...".
use crate::bus;
use crate::dom;
use crate::ipc;
use crate::modules::dialogs::show_message;
use crate::modules::popup_menu::{show_menu, MenuItem};
use entropy_core::file_types::{base_name, dir_name, file_kind, is_editor_kind, FileKind};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

#[derive(Serialize)]
struct PathArg<'a> {
    path: &'a str,
}

#[derive(Deserialize, Clone)]
struct AppEntry {
    id: String,
    name: String,
}

fn msg(text: String) {
    spawn_local(async move { show_message(&text, "info").await });
}

fn meta(path: &str, viewer: Option<&str>) -> JsValue {
    let m = dom::obj();
    dom::set(&m, "path", &JsValue::from_str(path));
    if let Some(v) = viewer {
        dom::set(&m, "viewer", &JsValue::from_str(v));
    }
    m
}

fn area_arg(v: &JsValue) -> JsValue {
    v.clone()
}

pub fn init_file_open() {
    // areaId (optional): Datei in diesem Datei-Bereich oeffnen, sonst im aktiven
    bus::register("files:open", |a| async move {
        let path = bus::arg_str(&a, 0).unwrap_or_default();
        let area_id = area_arg(&bus::arg(&a, 1));
        let kind = file_kind(&path);
        let name = base_name(&path).to_string();
        if is_editor_kind(kind) {
            if !ipc::is_tauri() {
                return bus::execute("tabs:open", vec![name.into(), "".into(), meta(&path, None), area_id]).await;
            }
            let content = ipc::read_text_file(&path).await.map_err(|e| JsValue::from_str(&e))?;
            return bus::execute("tabs:open", vec![name.into(), content.into(), meta(&path, None), area_id]).await;
        }
        if kind == FileKind::Pdf || kind == FileKind::Sheet {
            return bus::execute("tabs:open", vec![name.into(), "".into(), meta(&path, Some(kind.as_str())), area_id])
                .await;
        }
        bus::execute("files:open-default", crate::args![path.as_str()]).await
    });

    bus::register("files:open-default", |a| async move {
        if !ipc::is_tauri() {
            return bus::ok();
        }
        let path = bus::arg_str(&a, 0).unwrap_or_default();
        if let Err(err) = ipc::invoke::<()>("open_default", &PathArg { path: &path }).await {
            msg(format!("Datei konnte nicht geoeffnet werden: {err}"));
        }
        bus::ok()
    });

    bus::register("files:reveal", |a| async move {
        if ipc::is_tauri() {
            let path = bus::arg_str(&a, 0).unwrap_or_default();
            let _ = ipc::invoke::<()>("open_default", &PathArg { path: dir_name(&path) }).await;
        }
        bus::ok()
    });

    bus::register("files:open-with", |a| async move {
        let path = bus::arg_str(&a, 0).unwrap_or_default();
        let x = bus::arg_f64(&a, 1).unwrap_or(0.0);
        let y = bus::arg_f64(&a, 2).unwrap_or(0.0);
        show_open_with_menu(&path, x, y).await;
        bus::ok()
    });
}

pub async fn show_open_with_menu(path: &str, x: f64, y: f64) {
    if !ipc::is_tauri() {
        show_menu(&[MenuItem::label("Nur in der Desktop-App verfuegbar").disabled(true)], x, y);
        return;
    }
    let p = path.to_string();
    let mut items = vec![MenuItem::new("Standardprogramm", move || bus::fire("files:open-default", crate::args![p.as_str()]))];
    let apps: Vec<AppEntry> = ipc::invoke("list_open_with_apps", &PathArg { path }).await.unwrap_or_default();
    if !apps.is_empty() {
        items.push(MenuItem::Sep);
        for app in apps {
            let p = path.to_string();
            let id = app.id.clone();
            items.push(MenuItem::new(&app.name, move || {
                let p = p.clone();
                let id = id.clone();
                spawn_local(async move {
                    #[derive(Serialize)]
                    #[serde(rename_all = "camelCase")]
                    struct A<'a> {
                        path: &'a str,
                        app_id: &'a str,
                    }
                    if let Err(err) = ipc::invoke::<()>("open_with_app", &A { path: &p, app_id: &id }).await {
                        show_message(&format!("Programm konnte nicht gestartet werden: {err}"), "info").await;
                    }
                });
            }));
        }
    }
    let ua = dom::window().navigator().user_agent().unwrap_or_default();
    if ua.to_lowercase().contains("windows") {
        let p = path.to_string();
        items.push(MenuItem::Sep);
        items.push(MenuItem::new("Anderes Programm waehlen ...", move || {
            let p = p.clone();
            spawn_local(async move {
                let _ = ipc::invoke::<bool>("open_with_dialog", &PathArg { path: &p }).await;
            });
        }));
    }
    let p = path.to_string();
    items.push(MenuItem::Sep);
    items.push(MenuItem::new("Ordner im Dateimanager zeigen", move || bus::fire("files:reveal", crate::args![p.as_str()])));
    show_menu(&items, x, y);
}
