//! Vorbild: src/modules/formula-editor.js
//! Symbol-Kategorien und Standard-Formeln: `entropy_core::formula_editor` (Daten 1:1 aus dem Original).
use super::insert_helpers::{button, close_on_escape, label, make_overlay, text_input};
use crate::dom::{self, el, on};
use crate::{args, bus, vendor};
use entropy_core::formula_editor::{CATEGORIES, STANDARD_FORMULAS};
use entropy_core::wizard_text::js_trim;
use std::cell::RefCell;
use std::rc::Rc;
use web_sys::{Event, HtmlElement, HtmlInputElement};

pub fn init_formula_editor() {
    bus::register("formula:open", |_a| async move {
        show_formula_dialog();
        bus::ok()
    });
}

fn show_formula_dialog() {
    let overlay = make_overlay();
    let modal = dom::div("modal modal-large");

    modal.append_child(&el("h3", "", Some("Formel-Editor"))).ok();

    let tab_bar = dom::div("formula-tabs");

    let symbol_grid = dom::div("formula-grid");
    symbol_grid.set_id("formula-symbols");

    let latex_input: HtmlInputElement = text_input("formula-input", "z.B. \\frac{a}{b} + \\sqrt{c}", "");
    let preview_div = dom::div("formula-preview");

    let update_preview: Rc<dyn Fn()> = {
        let latex_input = latex_input.clone();
        let preview_div = preview_div.clone();
        Rc::new(move || {
            let latex = js_trim(&latex_input.value()).to_string();
            if latex.is_empty() {
                preview_div.set_inner_html("<span style=\"opacity:0.5\">Formel eingeben...</span>");
                return;
            }
            preview_div.set_inner_html(&vendor::katex(&latex, true));
        })
    };

    let show_category: Rc<dyn Fn(&str)> = {
        let symbol_grid = symbol_grid.clone();
        let latex_input = latex_input.clone();
        let up = update_preview.clone();
        Rc::new(move |cat_id: &str| {
            let cat = match CATEGORIES.iter().find(|c| c.id == cat_id) {
                Some(c) => c,
                None => return,
            };
            symbol_grid.set_inner_html("");
            for sym in cat.symbols {
                let btn = el("button", "formula-symbol", Some(sym.d));
                btn.set_title(sym.l);
                let latex_input = latex_input.clone();
                let up = up.clone();
                let l = sym.l;
                on(&btn, "click", move |_e: Event| {
                    // Positionen von selectionStart sind UTF-16-Einheiten
                    let units: Vec<u16> = latex_input.value().encode_utf16().collect();
                    let sel = latex_input.selection_start().ok().flatten().unwrap_or(0) as usize;
                    let pos = if sel == 0 { units.len() } else { sel.min(units.len()) };
                    let before = String::from_utf16_lossy(&units[..pos]);
                    let after = String::from_utf16_lossy(&units[pos..]);
                    latex_input.set_value(&format!("{before}{l}{after}"));
                    let _ = latex_input.focus();
                    let end = (pos + l.encode_utf16().count()) as u32;
                    let _ = latex_input.set_selection_start(Some(end));
                    let _ = latex_input.set_selection_end(Some(end));
                    up();
                })
                .forget();
                symbol_grid.append_child(&btn).ok();
            }
        })
    };

    let clear_active = {
        let tab_bar = tab_bar.clone();
        move || {
            for b in dom::query_all(&tab_bar, ".formula-tab") {
                dom::remove_class(&b, "active");
            }
        }
    };

    for (i, cat) in CATEGORIES.iter().enumerate() {
        let btn = el("button", if i == 0 { "formula-tab active" } else { "formula-tab" }, Some(cat.label));
        let clear = clear_active.clone();
        let b2 = btn.clone();
        let sg = symbol_grid.clone();
        let sc = show_category.clone();
        let id = cat.id;
        on(&btn, "click", move |_e: Event| {
            clear();
            dom::add_class(&b2, "active");
            dom::set_style(&sg, "display", "");
            sc(id);
        })
        .forget();
        tab_bar.append_child(&btn).ok();
    }

    let std_btn = button("Formeln", "formula-tab");
    {
        let clear = clear_active.clone();
        let b2 = std_btn.clone();
        let sg = symbol_grid.clone();
        let li = latex_input.clone();
        let up = update_preview.clone();
        on(&std_btn, "click", move |_e: Event| {
            clear();
            dom::add_class(&b2, "active");
            show_standard_formulas(&sg, &li, &up);
        })
        .forget();
    }
    tab_bar.append_child(&std_btn).ok();
    modal.append_child(&tab_bar).ok();

    modal.append_child(&symbol_grid).ok();

    modal.append_child(&label("LaTeX:", "display:block;font-size:13px;margin-top:12px;")).ok();
    {
        let up = update_preview.clone();
        on(&latex_input, "input", move |_e: Event| up()).forget();
    }
    modal.append_child(&latex_input).ok();

    modal.append_child(&label("Vorschau:", "display:block;font-size:13px;margin-top:8px;")).ok();
    modal.append_child(&preview_div).ok();

    let actions = dom::div("modal-actions");

    let save_lib_btn = button("In Bibliothek speichern", "");
    {
        let li = latex_input.clone();
        on(&save_lib_btn, "click", move |_e: Event| {
            let latex = js_trim(&li.value()).to_string();
            if !latex.is_empty() {
                bus::fire("formula:library-save-latex", args![latex]);
            }
        })
        .forget();
    }
    actions.append_child(&save_lib_btn).ok();

    let from_lib_btn = button("Aus Bibliothek", "");
    on(&from_lib_btn, "click", move |_e: Event| bus::fire("formula:library-open", args![])).forget();
    actions.append_child(&from_lib_btn).ok();

    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();

    let inline_btn = button("Inline $...$", "");
    {
        let li = latex_input.clone();
        let ov = overlay.clone();
        on(&inline_btn, "click", move |_e: Event| {
            let latex = js_trim(&li.value()).to_string();
            if !latex.is_empty() {
                let ov = ov.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = bus::execute("editor:insert-at-cursor", args![format!("${latex}$")]).await;
                    ov.remove();
                });
            }
        })
        .forget();
    }
    actions.append_child(&inline_btn).ok();

    let block_btn = button("Block $$...$$", "primary");
    {
        let li = latex_input.clone();
        let ov = overlay.clone();
        on(&block_btn, "click", move |_e: Event| {
            let latex = js_trim(&li.value()).to_string();
            if !latex.is_empty() {
                let ov = ov.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = bus::execute("editor:insert-at-cursor", args![format!("\n$$\n{latex}\n$$\n")]).await;
                    ov.remove();
                });
            }
        })
        .forget();
    }
    actions.append_child(&block_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();

    show_category("greek");
}

fn show_standard_formulas(symbol_grid: &HtmlElement, latex_input: &HtmlInputElement, update_preview: &Rc<dyn Fn()>) {
    symbol_grid.set_inner_html("");
    dom::set_style(symbol_grid, "display", "block");

    // aufgeklappte Kategorie: (Inhalt, Pfeil)
    let expanded: Rc<RefCell<Option<(HtmlElement, HtmlElement)>>> = Rc::new(RefCell::new(None));

    for (cat_name, formulas) in STANDARD_FORMULAS {
        let header = dom::div("");
        dom::set_attr(
            &header,
            "style",
            "padding:6px 8px;font-weight:bold;font-size:13px;cursor:pointer;border-bottom:1px solid var(--border);display:flex;justify-content:space-between;align-items:center;",
        );
        header.set_text_content(Some(cat_name));
        let arrow = el("span", "", Some("\u{25B6}"));
        dom::set_style(&arrow, "font-size", "10px");
        header.append_child(&arrow).ok();
        symbol_grid.append_child(&header).ok();

        let body = dom::div("");
        dom::set_attr(&body, "style", "display:none;");

        for f in *formulas {
            let row = dom::div("");
            dom::set_attr(
                &row,
                "style",
                "display:flex;align-items:center;gap:12px;padding:6px 12px;cursor:pointer;border-bottom:1px solid var(--border);",
            );
            {
                let r = row.clone();
                on(&row, "mouseenter", move |_e: Event| dom::set_style(&r, "background", "var(--bg-secondary)")).forget();
                let r = row.clone();
                on(&row, "mouseleave", move |_e: Event| dom::set_style(&r, "background", "")).forget();
            }

            let name_span = el("span", "", Some(f.name));
            dom::set_attr(&name_span, "style", "flex:0 0 160px;font-size:12px;");
            row.append_child(&name_span).ok();

            let preview = el("span", "", None);
            dom::set_attr(&preview, "style", "flex:1;overflow:hidden;");
            preview.set_inner_html(&vendor::katex(f.latex, false));
            row.append_child(&preview).ok();

            {
                let li = latex_input.clone();
                let up = update_preview.clone();
                let latex = f.latex;
                on(&row, "click", move |_e: Event| {
                    li.set_value(latex);
                    up();
                })
                .forget();
            }
            body.append_child(&row).ok();
        }

        {
            let body = body.clone();
            let arrow = arrow.clone();
            let expanded = expanded.clone();
            on(&header, "click", move |_e: Event| {
                let prev = expanded.borrow().clone();
                if let Some((pb, pa)) = prev {
                    if pb != body {
                        dom::set_style(&pb, "display", "none");
                        pa.set_text_content(Some("\u{25B6}"));
                    }
                }
                let open = body.style().get_property_value("display").unwrap_or_default() != "none";
                dom::set_style(&body, "display", if open { "none" } else { "block" });
                arrow.set_text_content(Some(if open { "\u{25B6}" } else { "\u{25BC}" }));
                *expanded.borrow_mut() = if open { None } else { Some((body.clone(), arrow.clone())) };
            })
            .forget();
        }

        symbol_grid.append_child(&body).ok();
    }
}
