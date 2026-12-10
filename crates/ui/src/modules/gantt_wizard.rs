//! Vorbild: src/modules/gantt-wizard.js
//! Mermaid-Text: `entropy_core::gantt_wizard`.
use super::flowchart_wizard::render_mermaid_svg;
use super::insert_helpers::{button, close_on_escape, make_overlay, option, select, text_input};
use crate::dom::{self, on};
use crate::{args, bus};
use entropy_core::gantt_wizard::{default_sections, generate_gantt, task, Section, DATE_FORMATS, STATUSES};
use std::cell::RefCell;
use std::rc::Rc;
use web_sys::{Event, HtmlElement};

pub fn init_gantt_wizard() {
    bus::register("gantt:wizard", |_a| async move {
        show_gantt_dialog();
        bus::ok()
    });
}

struct State {
    title: String,
    date_format: String,
    sections: Vec<Section>,
}

struct Dlg {
    st: RefCell<State>,
    sections_div: HtmlElement,
    preview_div: HtmlElement,
    code_div: HtmlElement,
}

fn show_gantt_dialog() {
    let dlg = Rc::new(Dlg {
        st: RefCell::new(State {
            title: "Projektplan".to_string(),
            date_format: "YYYY-MM-DD".to_string(),
            sections: default_sections(),
        }),
        sections_div: dom::div(""),
        preview_div: dom::div("wizard-preview"),
        code_div: dom::div("wizard-code"),
    });

    let overlay = make_overlay();
    let modal = dom::div("modal modal-wizard");
    modal.set_inner_html("<h3>Gantt-Diagramm</h3>");

    let body = dom::div("wizard-body");
    let left_panel = dom::div("wizard-left");

    let title_row = dom::div("wizard-row");
    let title_input = text_input("", "Titel", &dlg.st.borrow().title.clone());
    dom::set_style(&title_input, "flex", "1");
    {
        let dlg = dlg.clone();
        let inp = title_input.clone();
        on(&title_input, "input", move |_e: Event| {
            dlg.st.borrow_mut().title = inp.value();
            update_preview(&dlg);
        })
        .forget();
    }
    title_row.set_inner_html("<label style=\"font-size:13px;margin-right:8px;\">Titel:</label>");
    title_row.append_child(&title_input).ok();
    left_panel.append_child(&title_row).ok();

    let fmt_row = dom::div("wizard-row");
    dom::set_style(&fmt_row, "margin-top", "4px");
    let fmt_sel = select();
    let current_fmt = dlg.st.borrow().date_format.clone();
    for (v, t) in DATE_FORMATS {
        fmt_sel.append_child(&option(v, t, v == current_fmt)).ok();
    }
    {
        let dlg = dlg.clone();
        let sel = fmt_sel.clone();
        on(&fmt_sel, "change", move |_e: Event| {
            dlg.st.borrow_mut().date_format = sel.value();
            update_preview(&dlg);
        })
        .forget();
    }
    fmt_row.set_inner_html("<label style=\"font-size:13px;margin-right:8px;\">Format:</label>");
    fmt_row.append_child(&fmt_sel).ok();
    left_panel.append_child(&fmt_row).ok();

    dom::set_style(&dlg.sections_div, "margin-top", "12px");
    left_panel.append_child(&dlg.sections_div).ok();

    let add_section_btn = button("+ Abschnitt", "wizard-add-btn");
    dom::set_style(&add_section_btn, "margin-top", "8px");
    {
        let dlg = dlg.clone();
        on(&add_section_btn, "click", move |_e: Event| {
            dlg.st.borrow_mut().sections.push(Section {
                name: "Neuer Abschnitt".into(),
                tasks: vec![task("Aufgabe", "", "2024-01-01", "5d")],
            });
            render_sections(&dlg);
            update_preview(&dlg);
        })
        .forget();
    }
    left_panel.append_child(&add_section_btn).ok();

    let right_panel = dom::div("wizard-right");
    right_panel.set_inner_html("<strong style=\"font-size:13px\">Vorschau</strong>");
    right_panel.append_child(&dlg.preview_div).ok();
    right_panel.append_child(&dlg.code_div).ok();

    body.append_child(&left_panel).ok();
    body.append_child(&right_panel).ok();
    modal.append_child(&body).ok();

    let actions = dom::div("modal-actions");
    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();
    let insert_btn = button("Einfuegen", "primary");
    {
        let ov = overlay.clone();
        let dlg = dlg.clone();
        on(&insert_btn, "click", move |_e: Event| {
            let code = generate_code(&dlg);
            let ov = ov.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = bus::execute("editor:insert-at-cursor", args![format!("\n```mermaid\n{code}\n```\n")]).await;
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

    render_sections(&dlg);
    update_preview(&dlg);
}

fn generate_code(dlg: &Rc<Dlg>) -> String {
    let st = dlg.st.borrow();
    generate_gantt(&st.title, &st.date_format, &st.sections)
}

fn render_sections(dlg: &Rc<Dlg>) {
    dlg.sections_div.set_inner_html("");
    let section_count = dlg.st.borrow().sections.len();
    for si in 0..section_count {
        let section = dlg.st.borrow().sections[si].clone();
        let s_block = dom::div("gantt-section");

        let s_header = dom::div("wizard-row");
        let s_name_input = text_input("", "", &section.name);
        dom::set_style(&s_name_input, "flex", "1");
        dom::set_style(&s_name_input, "font-weight", "600");
        {
            let dlg = dlg.clone();
            let inp = s_name_input.clone();
            on(&s_name_input, "input", move |_e: Event| {
                dlg.st.borrow_mut().sections[si].name = inp.value();
                update_preview(&dlg);
            })
            .forget();
        }
        let s_del_btn = button("x", "wizard-del-btn");
        {
            let dlg = dlg.clone();
            on(&s_del_btn, "click", move |_e: Event| {
                dlg.st.borrow_mut().sections.remove(si);
                render_sections(&dlg);
                update_preview(&dlg);
            })
            .forget();
        }
        s_header.append_child(&s_name_input).ok();
        s_header.append_child(&s_del_btn).ok();
        s_block.append_child(&s_header).ok();

        let task_labels = dom::div("gantt-task-header");
        task_labels.set_inner_html("<span>Aufgabe</span><span>Status</span><span>Start</span><span>Dauer</span><span></span>");
        s_block.append_child(&task_labels).ok();

        for ti in 0..section.tasks.len() {
            let t = section.tasks[ti].clone();
            let t_row = dom::div("gantt-task-row");

            let name_in = text_input("", "", &t.name);
            {
                let dlg = dlg.clone();
                let inp = name_in.clone();
                on(&name_in, "input", move |_e: Event| {
                    dlg.st.borrow_mut().sections[si].tasks[ti].name = inp.value();
                    update_preview(&dlg);
                })
                .forget();
            }

            let status_sel = select();
            for (v, label) in STATUSES {
                status_sel.append_child(&option(v, label, v == t.status)).ok();
            }
            {
                let dlg = dlg.clone();
                let sel = status_sel.clone();
                on(&status_sel, "change", move |_e: Event| {
                    dlg.st.borrow_mut().sections[si].tasks[ti].status = sel.value();
                    update_preview(&dlg);
                })
                .forget();
            }

            let start_in = text_input("", "Datum/after X", &t.start);
            {
                let dlg = dlg.clone();
                let inp = start_in.clone();
                on(&start_in, "input", move |_e: Event| {
                    dlg.st.borrow_mut().sections[si].tasks[ti].start = inp.value();
                    update_preview(&dlg);
                })
                .forget();
            }

            let dur_in = text_input("", "5d", &t.duration);
            dom::set_style(&dur_in, "width", "50px");
            {
                let dlg = dlg.clone();
                let inp = dur_in.clone();
                on(&dur_in, "input", move |_e: Event| {
                    dlg.st.borrow_mut().sections[si].tasks[ti].duration = inp.value();
                    update_preview(&dlg);
                })
                .forget();
            }

            let del_btn = button("x", "wizard-del-btn");
            {
                let dlg = dlg.clone();
                on(&del_btn, "click", move |_e: Event| {
                    dlg.st.borrow_mut().sections[si].tasks.remove(ti);
                    render_sections(&dlg);
                    update_preview(&dlg);
                })
                .forget();
            }

            for c in [&name_in as &HtmlElement, &status_sel, &start_in, &dur_in, &del_btn] {
                t_row.append_child(c).ok();
            }
            s_block.append_child(&t_row).ok();
        }

        let add_task_btn = button("+ Aufgabe", "wizard-add-btn");
        dom::set_style(&add_task_btn, "font-size", "11px");
        {
            let dlg = dlg.clone();
            on(&add_task_btn, "click", move |_e: Event| {
                dlg.st.borrow_mut().sections[si].tasks.push(task("Neue Aufgabe", "", "2024-01-01", "5d"));
                render_sections(&dlg);
                update_preview(&dlg);
            })
            .forget();
        }
        s_block.append_child(&add_task_btn).ok();

        dlg.sections_div.append_child(&s_block).ok();
    }
}

fn update_preview(dlg: &Rc<Dlg>) {
    let code = generate_code(dlg);
    dlg.code_div.set_text_content(Some(&code));
    let preview = dlg.preview_div.clone();
    wasm_bindgen_futures::spawn_local(async move {
        match render_mermaid_svg("gantt-preview-", &code).await {
            Ok(svg) => preview.set_inner_html(&svg),
            Err(_) => preview.set_inner_html("<span style=\"opacity:0.5\">Vorschau nicht verfuegbar</span>"),
        }
    });
}
