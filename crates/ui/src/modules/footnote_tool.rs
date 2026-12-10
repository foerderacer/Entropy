//! Vorbild: src/modules/footnote-tool.js
//! Reine Logik (Quellen-Text, Nummerierung, Definitionen lesen): `entropy_core::footnote_tool`.
use super::insert_helpers::{button, close_on_escape, make_overlay};
use crate::dom::{self, el, on};
use crate::{args, bus};
use entropy_core::footnote_tool::{append_footnote_definition, build_footnote_text, next_footnote_number, parse_footnote_defs};
use entropy_core::wizard_text::js_trim;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlInputElement};

pub fn init_footnote_tool() {
    bus::register("footnote:insert", |_a| async move {
        show_footnote_dialog();
        bus::ok()
    });
    bus::register("footnote:manage", |_a| async move {
        show_manage_dialog().await;
        bus::ok()
    });
}

async fn get_content() -> String {
    bus::execute("editor:get-content", args![]).await.ok().and_then(|v| v.as_string()).unwrap_or_default()
}

/// `buildFootnoteText()` des Dialogs: liest die Felder per Id aus dem Dokument.
fn build_text_from_fields() -> String {
    let val = |id: &str| -> String {
        dom::by_id(id)
            .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
            .map(|i| js_trim(&i.value()).to_string())
            .unwrap_or_default()
    };
    build_footnote_text(&val("fn-author"), &val("fn-title"), &val("fn-year"), &val("fn-url"), &val("fn-note"))
}

fn show_footnote_dialog() {
    let overlay = make_overlay();
    let modal = dom::div("modal modal-medium");
    modal.set_inner_html("<h3>Fussnote / Quelle einfuegen</h3>");

    let form = dom::div("footnote-form");
    let fields = [
        ("fn-author", "Autor", "Max Mustermann"),
        ("fn-title", "Titel", "Titel des Werks"),
        ("fn-year", "Jahr", "2024"),
        ("fn-url", "URL", "https://..."),
        ("fn-note", "Anmerkung", "Zusaetzliche Notizen"),
    ];
    let mut inputs: Vec<HtmlInputElement> = Vec::new();
    for (id, label_text, placeholder) in fields {
        let row = dom::div("settings-row");
        let label = el("label", "", Some(label_text));
        let _ = label.set_attribute("for", id);
        let input: HtmlInputElement = el("input", "", None).unchecked_into();
        input.set_type("text");
        input.set_id(id);
        input.set_placeholder(placeholder);
        row.append_child(&label).ok();
        row.append_child(&input).ok();
        form.append_child(&row).ok();
        inputs.push(input);
    }
    modal.append_child(&form).ok();

    let preview = dom::div("footnote-preview");
    preview.set_inner_html("<em>Vorschau erscheint hier</em>");
    modal.append_child(&preview).ok();

    let update_preview: Rc<dyn Fn()> = {
        let preview = preview.clone();
        Rc::new(move || {
            let text = build_text_from_fields();
            preview.set_text_content(Some(if text.is_empty() { "Vorschau erscheint hier" } else { &text }));
        })
    };
    for inp in &inputs {
        let up = update_preview.clone();
        on(inp, "input", move |_e: Event| up()).forget();
    }

    let actions = dom::div("modal-actions");
    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();

    let manage_btn = button("Verwalten...", "");
    {
        let ov = overlay.clone();
        on(&manage_btn, "click", move |_e| {
            ov.remove();
            wasm_bindgen_futures::spawn_local(show_manage_dialog());
        })
        .forget();
    }
    actions.append_child(&manage_btn).ok();

    let insert_btn = button("Einfuegen", "primary");
    {
        let ov = overlay.clone();
        on(&insert_btn, "click", move |_e| {
            let text = build_text_from_fields();
            if text.is_empty() {
                return;
            }
            let ov = ov.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let content = get_content().await;
                let num = next_footnote_number(&content);
                let reference = format!("[^{num}]");
                let def = format!("{reference}: {text}");
                let _ = bus::execute("editor:insert-at-cursor", args![reference]).await;
                let content = get_content().await;
                let new_content = append_footnote_definition(&content, &def);
                let _ = bus::execute("editor:set-content", args![new_content]).await;
                ov.remove();
            });
        })
        .forget();
    }
    actions.append_child(&insert_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();
}

async fn show_manage_dialog() {
    let content = get_content().await;
    let footnotes = parse_footnote_defs(&content);

    let overlay = make_overlay();
    let modal = dom::div("modal modal-medium");
    modal.set_inner_html("<h3>Fussnoten verwalten</h3>");

    if footnotes.is_empty() {
        let empty = el("p", "", Some("Keine Fussnoten im Dokument."));
        dom::set_attr(&empty, "style", "font-size:13px;opacity:0.6;");
        modal.append_child(&empty).ok();
    } else {
        let list = dom::div("footnote-list");
        let content = Rc::new(content);
        for fn_ in footnotes {
            let row = dom::div("footnote-list-item");
            // Der Text wird wie im Original ungefiltert als HTML gesetzt.
            row.set_inner_html(&format!("<strong>[^{}]</strong> <span>{}</span>", fn_.num, fn_.text));
            let jump_btn = el("button", "", Some("Springen"));
            dom::set_attr(&jump_btn, "style", "font-size:11px;padding:2px 6px;margin-left:auto;");
            {
                let content = content.clone();
                let ov = overlay.clone();
                let full = fn_.full.clone();
                on(&jump_btn, "click", move |_e| {
                    let line_idx = content.split('\n').position(|l| l.contains(&full));
                    if let Some(idx) = line_idx {
                        let ov = ov.clone();
                        wasm_bindgen_futures::spawn_local(async move {
                            let _ = bus::execute("editor:goto-line", args![idx as f64]).await;
                            ov.remove();
                        });
                    }
                })
                .forget();
            }
            row.append_child(&jump_btn).ok();
            list.append_child(&row).ok();
        }
        modal.append_child(&list).ok();
    }

    let actions = dom::div("modal-actions");
    let close_btn = button("Schliessen", "");
    {
        let ov = overlay.clone();
        on(&close_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&close_btn).ok();
    let add_btn = button("Neue Fussnote", "primary");
    {
        let ov = overlay.clone();
        on(&add_btn, "click", move |_e| {
            ov.remove();
            show_footnote_dialog();
        })
        .forget();
    }
    actions.append_child(&add_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    dom::body().append_child(&overlay).ok();
}
