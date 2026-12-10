//! Vorbild: src/modules/new-file.js
//! Neue Datei, Neue Datei aus Vorlage, Speichern unter. Reine Hilfen: `entropy_core::new_file`.
use crate::dom::{self, shared, Shared};
use crate::modules::dialogs::show_message;
use crate::settings::get_str;
use crate::{args, bus, ipc};
use entropy_core::file_types::{base_name, ext_of, join_path};
use entropy_core::new_file::{filter_templates, last_segment, md_templates, save_as_default_path, save_as_filter, template_path};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, HtmlInputElement, KeyboardEvent};

pub fn init_new_file() {
    bus::register("file:new", |_| async move {
        bus::execute("tabs:open", args!["Unbenannt.md", "", dom::obj()]).await?;
        bus::ok()
    });

    bus::register("file:new-from-template", |_| async move {
        let folder = get_str("templateFolder");
        if folder.is_empty() {
            show_message("Kein Vorlagen-Ordner konfiguriert. Bitte unter Extras → Einstellungen festlegen.", "info").await;
            return bus::ok();
        }
        let Some(templates) = load_templates(&folder).await else { return bus::ok() };
        show_template_picker(templates, folder);
        bus::ok()
    });

    // Speichern unter: fuer jede offene Datei Ort und Namen neu waehlen.
    // Vorgeschlagen wird der bisherige Ort, bei neuen Dateien der Ordner der
    // zuletzt aus dem Notebook geoeffneten Datei.
    bus::register("file:save-as", |_| async move {
        if !ipc::is_tauri() {
            return bus::ok();
        }
        if bus::execute("viewer:is-active", args![]).await.map(|v| v.is_truthy()).unwrap_or(false) {
            bus::execute("viewer:save-as", args![]).await?;
            return bus::ok();
        }
        let tab = bus::execute("tabs:get-active", args![]).await?;
        if !tab.is_truthy() {
            return bus::ok();
        }
        let tab_name = dom::get_str(&tab, "name").unwrap_or_default();
        let ext = {
            let e = ext_of(&tab_name);
            if e.is_empty() { "md".to_string() } else { e }
        };
        let (fname, fexts) = save_as_filter(&ext);
        let folder = get_str("notebookLastFolder");
        let tab_path = dom::get_str(&dom::get(&tab, "meta"), "path");
        let default_path = save_as_default_path(
            tab_path.as_deref(),
            if folder.is_empty() { None } else { Some(folder.as_str()) },
            &tab_name,
            join_path,
        );

        let ext_refs: Vec<&str> = fexts.iter().map(|s| s.as_str()).collect();
        let opts = ipc::SaveOptions {
            filters: vec![ipc::DialogFilter::new(&fname, &ext_refs)],
            default_path: Some(default_path),
            title: None,
        };
        let path = match ipc::save_dialog(opts).await {
            Ok(Some(p)) if !p.is_empty() => p,
            _ => return bus::ok(),
        };
        let result: Result<(), String> = async {
            let content = bus::execute("editor:get-content", args![]).await.map_err(|e| dom::err_text(&e))?;
            ipc::write_text_file(&path, &content.as_string().unwrap_or_default()).await
        }
        .await;
        if let Err(err) = result {
            show_message(&format!("Speichern fehlgeschlagen: {err}"), "info").await;
            return bus::ok();
        }
        bus::execute("tabs:rename", args![dom::get(&tab, "id"), base_name(&path).to_string(), path.clone()]).await?;
        bus::execute("auto-save:mark-clean", args![]).await?;
        bus::ok()
    });
}

/// `None`: nicht in der Desktop-App; Fehler beim Lesen: leere Liste.
async fn load_templates(folder: &str) -> Option<Vec<String>> {
    if !ipc::is_tauri() {
        return None;
    }
    match ipc::read_dir(folder).await {
        Ok(entries) => {
            let names: Vec<String> = entries.into_iter().map(|e| e.name).collect();
            Some(md_templates(&names))
        }
        Err(_) => Some(Vec::new()),
    }
}

fn is_target(ev: &Event, el: &HtmlElement) -> bool {
    ev.target()
        .map(|t| {
            let a: &JsValue = t.as_ref();
            let b: &JsValue = el.as_ref();
            a == b
        })
        .unwrap_or(false)
}

fn show_template_picker(templates: Vec<String>, folder: String) {
    if let Some(existing) = dom::by_id("template-picker") {
        existing.remove();
    }

    let overlay = dom::el("div", "modal-overlay", None);
    overlay.set_id("template-picker");

    let modal = dom::el("div", "modal modal-medium", None);

    let title = dom::el("h3", "", Some("Vorlage auswaehlen"));
    let _ = modal.append_child(&title);

    let search_input: HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
    search_input.set_type("text");
    search_input.set_placeholder("Suchen...");
    search_input.set_class_name("side-panel-filter");
    dom::set_style(&search_input, "margin-bottom", "8px");
    let _ = modal.append_child(&search_input);

    let list = dom::el("ul", "template-list", None);
    let _ = modal.append_child(&list);

    let templates: Shared<Vec<String>> = shared(templates);

    let render_list = {
        let list = list.clone();
        let overlay = overlay.clone();
        let templates = templates.clone();
        let folder = folder.clone();
        move |query: &str| {
            list.set_inner_html("");
            let filtered = filter_templates(&templates.borrow(), query);
            if filtered.is_empty() {
                let li = dom::el("li", "toc-empty", Some("Keine Vorlagen gefunden."));
                let _ = list.append_child(&li);
                return;
            }
            for tpl in filtered {
                let li = dom::el("li", "template-item", Some(&tpl));
                let overlay = overlay.clone();
                let folder = folder.clone();
                dom::on(&li, "click", move |_| {
                    overlay.remove();
                    let (folder, tpl) = (folder.clone(), tpl.clone());
                    wasm_bindgen_futures::spawn_local(async move { open_from_template(&folder, &tpl).await });
                });
                let _ = list.append_child(&li);
            }
        }
    };

    {
        let render_list = render_list.clone();
        let input = search_input.clone();
        dom::on(&search_input, "input", move |_| render_list(&input.value()));
    }
    render_list("");

    let actions = dom::el("div", "modal-actions", None);
    let cancel_btn = dom::el("button", "", Some("Abbrechen"));
    {
        let overlay = overlay.clone();
        dom::on(&cancel_btn, "click", move |_| overlay.remove());
    }
    let _ = actions.append_child(&cancel_btn);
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
    // Escape schliesst und entfernt den Listener wieder
    {
        let slot: Shared<Option<dom::Listener>> = shared(None);
        let slot2 = slot.clone();
        let overlay = overlay.clone();
        let l = dom::on(&dom::document(), "keydown", move |e: Event| {
            if e.dyn_ref::<KeyboardEvent>().map(|k| k.key() == "Escape").unwrap_or(false) {
                overlay.remove();
                // Entfernen erst nach dem Aufruf (die Closure laeuft gerade)
                let slot3 = slot2.clone();
                dom::set_timeout(0, move || {
                    if let Some(l) = slot3.borrow_mut().take() {
                        l.remove();
                    }
                });
            }
        });
        *slot.borrow_mut() = Some(l);
    }
    let _ = dom::body().append_child(&overlay);
    let _ = search_input.focus();
}

async fn open_from_template(folder: &str, file_name: &str) {
    if !ipc::is_tauri() {
        return;
    }
    // Abgebrochen / Fehler: nichts tun
    let _: Result<(), String> = async {
        let template = template_path(folder, file_name);
        let content = ipc::read_text_file(&template).await?;

        let opts = ipc::SaveOptions {
            filters: vec![ipc::DialogFilter::new("Markdown", &["md", "markdown"])],
            default_path: Some(file_name.to_string()),
            title: None,
        };
        let dest = match ipc::save_dialog(opts).await? {
            Some(d) if !d.is_empty() => d,
            _ => return Ok(()),
        };

        ipc::write_text_file(&dest, &content).await?;
        let name = last_segment(&dest);
        let meta = dom::obj();
        dom::set(&meta, "path", &JsValue::from_str(&dest));
        bus::execute("tabs:open", args![name, content, meta]).await.map_err(|e| dom::err_text(&e))?;
        Ok(())
    }
    .await;
}

