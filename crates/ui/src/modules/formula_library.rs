//! Vorbild: src/modules/formula-library.js
//! Reine Logik (Eintrag bauen, zusammenfuehren, suchen, exportieren): `entropy_core::formula_library`.
use super::insert_helpers::{button, close_on_escape, label, make_overlay, text_input};
use crate::dom::{self, el, on};
use crate::settings::{get_setting, set_setting};
use crate::{args, bus, vendor};
use entropy_core::formula_library::{build_library_entry, export_library_json, filter_library, merge_libraries, STORAGE_KEY};
use entropy_core::wizard_text::js_trim;
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, HtmlInputElement};

// --- Persistenz ---

fn load_library() -> Vec<Value> {
    match get_setting(STORAGE_KEY) {
        Value::Array(a) => a,
        _ => Vec::new(),
    }
}

fn save_library(entries: Vec<Value>) {
    set_setting(STORAGE_KEY, Value::Array(entries));
}

// --- DOM ---

pub fn init_formula_library() {
    bus::register("formula:library-open", |_a| async move {
        show_library_dialog();
        bus::ok()
    });

    bus::register("formula:library-save", |_a| async move {
        let latex = bus::execute("editor:get-selection", args![]).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
        prompt_save_formula(&latex);
        bus::ok()
    });

    bus::register("formula:library-save-latex", |a| async move {
        let latex = bus::arg_str(&a, 0).unwrap_or_default();
        prompt_save_formula(&latex);
        bus::ok()
    });

    bus::register("formula:library-export", |_a| async move {
        let entries = load_library();
        let json = export_library_json(&entries);
        let parts = js_sys::Array::new();
        parts.push(&JsValue::from_str(&json));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type("application/json");
        if let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts) {
            if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
                let a: web_sys::HtmlAnchorElement = el("a", "", None).unchecked_into();
                a.set_href(&url);
                a.set_download("formula-library.json");
                a.click();
                let _ = web_sys::Url::revoke_object_url(&url);
            }
        }
        bus::ok()
    });

    bus::register("formula:library-import", |_a| async move {
        let input: HtmlInputElement = el("input", "", None).unchecked_into();
        input.set_type("file");
        input.set_accept(".json,application/json");
        let i2 = input.clone();
        on(&input, "change", move |_e: Event| {
            let file = match i2.files().and_then(|f| f.item(0)) {
                Some(f) => f,
                None => return,
            };
            wasm_bindgen_futures::spawn_local(async move {
                let msg = match import_file(file).await {
                    Ok(n) => format!("{n} Formeln importiert."),
                    Err(e) => format!("Import fehlgeschlagen: {e}"),
                };
                crate::modules::dialogs::show_message(&msg, "info").await;
            });
        })
        .forget();
        input.click();
        bus::ok()
    });
}

/// Datei lesen, als Array parsen, mit der Bibliothek zusammenfuehren; Ergebnis: Anzahl importierter Eintraege.
async fn import_file(file: web_sys::File) -> Result<usize, String> {
    let blob: &web_sys::Blob = file.as_ref();
    let text = wasm_bindgen_futures::JsFuture::from(blob.text())
        .await
        .map_err(|e| dom::err_text(&e))?
        .as_string()
        .unwrap_or_default();
    // ABWEICHUNG: Text von Parse-Fehlern stammt von serde_json statt von JSON.parse.
    let imported: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let imported = match imported {
        Value::Array(a) => a,
        _ => return Err("Kein Array".to_string()),
    };
    let existing = load_library();
    save_library(merge_libraries(&existing, &imported));
    Ok(imported.len())
}

fn prompt_save_formula(prefill_latex: &str) {
    let overlay = make_overlay();
    let modal = dom::div("modal");

    modal.append_child(&el("h3", "", Some("Formel in Bibliothek speichern"))).ok();

    modal.append_child(&label("Name:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let name_input = text_input("formula-input", "z.B. Quadratische Formel", "");
    modal.append_child(&name_input).ok();

    modal.append_child(&label("LaTeX:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let latex_input = text_input("formula-input", "", prefill_latex);
    modal.append_child(&latex_input).ok();

    modal.append_child(&label("Kategorie:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let cat_input = text_input("formula-input", "z.B. Mathematik", "");
    modal.append_child(&cat_input).ok();

    let actions = dom::div("modal-actions");
    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();

    let save_btn = button("Speichern", "primary");
    {
        let ov = overlay.clone();
        let (n, l, c) = (name_input.clone(), latex_input.clone(), cat_input.clone());
        on(&save_btn, "click", move |_e: Event| {
            let name = js_trim(&n.value()).to_string();
            let latex = js_trim(&l.value()).to_string();
            let cat = js_trim(&c.value()).to_string();
            if name.is_empty() || latex.is_empty() {
                wasm_bindgen_futures::spawn_local(async {
                    crate::modules::dialogs::show_message("Name und LaTeX sind Pflichtfelder.", "info").await;
                });
                return;
            }
            let created = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
            let entry = build_library_entry(&name, &latex, &cat, dom::now(), js_sys::Math::random(), &created);
            let mut existing = load_library();
            existing.push(entry);
            save_library(existing);
            ov.remove();
        })
        .forget();
    }
    actions.append_child(&save_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();
    let _ = name_input.focus();
}

struct Lib {
    search_input: HtmlInputElement,
    table_container: HtmlElement,
}

fn show_library_dialog() {
    let overlay = make_overlay();
    let modal = dom::div("modal modal-large");
    modal.set_id("formula-library");

    modal.append_child(&el("h3", "", Some("Formel-Bibliothek"))).ok();

    let search_row = dom::div("");
    dom::set_attr(&search_row, "style", "display:flex;gap:8px;margin-bottom:10px;");

    let search_input = text_input("formula-input", "Suchen...", "");
    dom::set_style(&search_input, "flex", "1");
    search_row.append_child(&search_input).ok();
    modal.append_child(&search_row).ok();

    let table_container = dom::div("");
    dom::set_attr(
        &table_container,
        "style",
        "overflow-y:auto;max-height:320px;border:1px solid var(--border);border-radius:4px;",
    );
    modal.append_child(&table_container).ok();

    let lib = Rc::new(Lib { search_input: search_input.clone(), table_container });
    {
        let lib = lib.clone();
        on(&search_input, "input", move |_e: Event| render_table(&lib)).forget();
    }

    let footer = dom::div("modal-actions");
    dom::set_style(&footer, "margin-top", "10px");

    let import_btn = button("Importieren", "");
    {
        let lib = lib.clone();
        on(&import_btn, "click", move |_e: Event| {
            let lib = lib.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = bus::execute("formula:library-import", args![]).await;
                render_table(&lib);
            });
        })
        .forget();
    }
    footer.append_child(&import_btn).ok();

    let export_btn = button("Exportieren", "");
    on(&export_btn, "click", move |_e: Event| bus::fire("formula:library-export", args![])).forget();
    footer.append_child(&export_btn).ok();

    let close_btn = button("Schliessen", "");
    {
        let ov = overlay.clone();
        on(&close_btn, "click", move |_e| ov.remove()).forget();
    }
    footer.append_child(&close_btn).ok();
    modal.append_child(&footer).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();

    render_table(&lib);
}

fn render_table(lib: &Rc<Lib>) {
    let query = js_trim(&lib.search_input.value()).to_string();
    let entries = filter_library(&load_library(), &query);

    lib.table_container.set_inner_html("");
    if entries.is_empty() {
        let empty = dom::div("");
        dom::set_attr(&empty, "style", "padding:20px;text-align:center;opacity:0.5;font-size:13px;");
        empty.set_text_content(Some("Keine Eintraege."));
        lib.table_container.append_child(&empty).ok();
        return;
    }

    let table = el("table", "", None);
    dom::set_attr(&table, "style", "width:100%;border-collapse:collapse;font-size:13px;");

    let thead = el("thead", "", None);
    thead.set_inner_html("<tr><th style=\"padding:6px 10px;text-align:left;border-bottom:1px solid var(--border);\">Name</th><th style=\"padding:6px 10px;text-align:left;border-bottom:1px solid var(--border);\">Kategorie</th><th style=\"padding:6px 10px;border-bottom:1px solid var(--border);\">Vorschau</th><th style=\"padding:6px 10px;border-bottom:1px solid var(--border);\">Aktionen</th></tr>");
    table.append_child(&thead).ok();

    let tbody = el("tbody", "", None);
    for entry in entries {
        let lib2 = lib.clone();
        let tr = build_entry_row(entry, Rc::new(move || render_table(&lib2)));
        tbody.append_child(&tr).ok();
    }
    table.append_child(&tbody).ok();
    lib.table_container.append_child(&table).ok();
}

fn str_field(e: &Value, key: &str) -> String {
    e.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn build_entry_row(entry: Value, refresh: Rc<dyn Fn()>) -> HtmlElement {
    let tr = el("tr", "", None);
    dom::set_style(&tr, "border-bottom", "1px solid var(--border)");

    let edit_mode = Rc::new(Cell::new(false));
    let name = str_field(&entry, "name");
    let latex = str_field(&entry, "latex");

    let name_td = el("td", "", None);
    dom::set_style(&name_td, "padding", "6px 10px");
    name_td.set_text_content(Some(&name));
    tr.append_child(&name_td).ok();

    let cat_td = el("td", "", None);
    dom::set_style(&cat_td, "padding", "6px 10px");
    cat_td.set_text_content(Some(&str_field(&entry, "category")));
    tr.append_child(&cat_td).ok();

    let prev_td = el("td", "", None);
    dom::set_style(&prev_td, "padding", "6px 10px");
    prev_td.set_inner_html(&vendor::katex(&latex, false));
    tr.append_child(&prev_td).ok();

    let action_td = el("td", "", None);
    dom::set_attr(&action_td, "style", "padding:4px 10px;white-space:nowrap;");

    let insert_btn = button("Einfuegen", "");
    dom::set_style(&insert_btn, "margin-right", "4px");
    {
        let latex = latex.clone();
        on(&insert_btn, "click", move |_e: Event| {
            bus::fire("editor:insert-at-cursor", args![format!("${latex}$")]);
        })
        .forget();
    }
    action_td.append_child(&insert_btn).ok();

    let copy_btn = button("LaTeX", "");
    dom::set_style(&copy_btn, "margin-right", "4px");
    {
        let latex = latex.clone();
        on(&copy_btn, "click", move |_e: Event| {
            // navigator.clipboard?.writeText(entry.latex).catch(() => {})
            let nav = JsValue::from(dom::window().navigator());
            let clipboard = dom::get(&nav, "clipboard");
            if clipboard.is_undefined() || clipboard.is_null() {
                return;
            }
            if let Ok(f) = dom::get(&clipboard, "writeText").dyn_into::<js_sys::Function>() {
                if let Ok(p) = f.call1(&clipboard, &JsValue::from_str(&latex)) {
                    if let Ok(p) = p.dyn_into::<js_sys::Promise>() {
                        wasm_bindgen_futures::spawn_local(async move {
                            let _ = wasm_bindgen_futures::JsFuture::from(p).await;
                        });
                    }
                }
            }
        })
        .forget();
    }
    action_td.append_child(&copy_btn).ok();

    let edit_btn = button("Bearbeiten", "");
    dom::set_style(&edit_btn, "margin-right", "4px");
    {
        let entry = entry.clone();
        let (name_td, prev_td, action_td2, edit_btn2) = (name_td.clone(), prev_td.clone(), action_td.clone(), edit_btn.clone());
        let refresh = refresh.clone();
        let edit_mode = edit_mode.clone();
        on(&edit_btn, "click", move |_e: Event| {
            if edit_mode.get() {
                return;
            }
            edit_mode.set(true);
            let cur_name = str_field(&entry, "name");
            let cur_latex = str_field(&entry, "latex");

            let name_input = el("input", "", None).unchecked_into::<HtmlInputElement>();
            name_input.set_type("text");
            name_input.set_value(&cur_name);
            dom::set_attr(&name_input, "style", "width:100%;font-size:12px;padding:2px;");
            name_td.set_inner_html("");
            name_td.append_child(&name_input).ok();

            let latex_input = el("input", "", None).unchecked_into::<HtmlInputElement>();
            latex_input.set_type("text");
            latex_input.set_value(&cur_latex);
            dom::set_attr(&latex_input, "style", "width:100%;font-size:12px;padding:2px;");
            prev_td.set_inner_html("");
            prev_td.append_child(&latex_input).ok();

            let save_edit = button("OK", "");
            {
                let entry = entry.clone();
                let refresh = refresh.clone();
                let (ni, li) = (name_input.clone(), latex_input.clone());
                on(&save_edit, "click", move |_e: Event| {
                    let mut entries = load_library();
                    if let Some(idx) = entries.iter().position(|e| e.get("id") == entry.get("id")) {
                        let n = js_trim(&ni.value()).to_string();
                        let l = js_trim(&li.value()).to_string();
                        entries[idx]["name"] = Value::String(if n.is_empty() { str_field(&entry, "name") } else { n });
                        entries[idx]["latex"] = Value::String(if l.is_empty() { str_field(&entry, "latex") } else { l });
                        save_library(entries);
                    }
                    refresh();
                })
                .forget();
            }
            action_td2.insert_before(&save_edit, Some(&edit_btn2)).ok();
            dom::set_style(&edit_btn2, "display", "none");
        })
        .forget();
    }
    action_td.append_child(&edit_btn).ok();

    let del_btn = button("Loeschen", "");
    {
        let entry = entry.clone();
        let refresh = refresh.clone();
        on(&del_btn, "click", move |_e: Event| {
            let entries: Vec<Value> = load_library().into_iter().filter(|e| e.get("id") != entry.get("id")).collect();
            save_library(entries);
            refresh();
        })
        .forget();
    }
    action_td.append_child(&del_btn).ok();

    tr.append_child(&action_td).ok();
    tr
}
