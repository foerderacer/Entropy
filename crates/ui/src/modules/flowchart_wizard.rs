//! Vorbild: src/modules/flowchart-wizard.js
//! Mermaid-Text: `entropy_core::flowchart_wizard`.
use super::insert_helpers::{button, close_on_escape, make_overlay, option, select, text_input};
use crate::dom::{self, el, on};
use crate::{args, bus, vendor};
use entropy_core::flowchart_wizard::{
    default_connections, default_nodes, generate_flowchart, next_node_id, Connection, Node, DIRECTIONS, NODE_TYPES,
};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, HtmlInputElement, HtmlSelectElement};

pub fn init_flowchart_wizard() {
    bus::register("flowchart:wizard", |_a| async move {
        show_flowchart_dialog();
        bus::ok()
    });
}

/// Mermaid-Vorschau wie in `updatePreview()` der Wizards:
/// `mermaid.initialize({ startOnLoad: false, theme, securityLevel: 'strict' })` und `mermaid.render(id, code)`.
pub(crate) async fn render_mermaid_svg(id_prefix: &str, code: &str) -> Result<String, JsValue> {
    let mermaid = vendor::mermaid().await?;
    let dark = dom::document().document_element().and_then(|e| e.get_attribute("data-theme")).as_deref() == Some("dark");
    let cfg = dom::obj();
    dom::set(&cfg, "startOnLoad", &JsValue::FALSE);
    dom::set(&cfg, "theme", &JsValue::from_str(if dark { "dark" } else { "default" }));
    dom::set(&cfg, "securityLevel", &JsValue::from_str("strict"));
    let init: js_sys::Function = dom::get(&mermaid, "initialize").dyn_into()?;
    init.call1(&mermaid, &cfg)?;
    let rnd: String = entropy_core::formula_library::fraction_base36(js_sys::Math::random()).chars().take(4).collect();
    let id = format!("{id_prefix}{rnd}");
    let render: js_sys::Function = dom::get(&mermaid, "render").dyn_into()?;
    let promise: js_sys::Promise = render.call2(&mermaid, &JsValue::from_str(&id), &JsValue::from_str(code))?.dyn_into()?;
    let res = wasm_bindgen_futures::JsFuture::from(promise).await?;
    dom::get_str(&res, "svg").ok_or_else(|| JsValue::from_str("kein svg"))
}

struct State {
    nodes: Vec<Node>,
    connections: Vec<Connection>,
    direction: String,
    next_id: String,
}

struct Dlg {
    st: RefCell<State>,
    node_list: HtmlElement,
    conn_list: HtmlElement,
    preview_div: HtmlElement,
    code_div: HtmlElement,
}

fn show_flowchart_dialog() {
    let direction = "TD".to_string();
    let dlg = Rc::new(Dlg {
        st: RefCell::new(State {
            nodes: default_nodes(),
            connections: default_connections(),
            direction: direction.clone(),
            next_id: "E".to_string(),
        }),
        node_list: dom::div("wizard-list"),
        conn_list: dom::div("wizard-list"),
        preview_div: dom::div("wizard-preview"),
        code_div: dom::div("wizard-code"),
    });

    let overlay = make_overlay();
    let modal = dom::div("modal modal-wizard");
    modal.set_inner_html("<h3>Flowchart-Assistent</h3>");

    let body = dom::div("wizard-body");
    let left_panel = dom::div("wizard-left");

    let dir_row = dom::div("");
    dom::set_attr(&dir_row, "style", "margin-bottom:8px;display:flex;align-items:center;gap:8px;font-size:13px;");
    dir_row.set_inner_html("<label>Richtung:</label>");
    let dir_sel = select();
    for (v, t) in DIRECTIONS {
        dir_sel.append_child(&option(v, t, v == direction)).ok();
    }
    {
        let dlg = dlg.clone();
        let ds = dir_sel.clone();
        on(&dir_sel, "change", move |_e: Event| {
            dlg.st.borrow_mut().direction = ds.value();
            update_preview(&dlg);
        })
        .forget();
    }
    dir_row.append_child(&dir_sel).ok();
    left_panel.append_child(&dir_row).ok();

    let node_section = dom::div("");
    node_section.set_inner_html("<strong style=\"font-size:13px\">Knoten</strong>");
    node_section.append_child(&dlg.node_list).ok();
    let add_node_btn = button("+ Knoten", "wizard-add-btn");
    {
        let dlg = dlg.clone();
        on(&add_node_btn, "click", move |_e: Event| {
            {
                let mut st = dlg.st.borrow_mut();
                let id = st.next_id.clone();
                st.nodes.push(Node { id, text: "Neu".into(), node_type: "process".into() });
                st.next_id = next_node_id(&st.next_id);
            }
            render_nodes(&dlg);
            update_preview(&dlg);
        })
        .forget();
    }
    node_section.append_child(&add_node_btn).ok();
    left_panel.append_child(&node_section).ok();

    let conn_section = dom::div("");
    dom::set_style(&conn_section, "margin-top", "12px");
    conn_section.set_inner_html("<strong style=\"font-size:13px\">Verbindungen</strong>");
    conn_section.append_child(&dlg.conn_list).ok();
    let add_conn_btn = button("+ Verbindung", "wizard-add-btn");
    {
        let dlg = dlg.clone();
        on(&add_conn_btn, "click", move |_e: Event| {
            let added = {
                let mut st = dlg.st.borrow_mut();
                if st.nodes.len() >= 2 {
                    let (a, b) = (st.nodes[0].id.clone(), st.nodes[1].id.clone());
                    st.connections.push(Connection { from: a, to: b, label: String::new() });
                    true
                } else {
                    false
                }
            };
            if added {
                render_conns(&dlg);
                update_preview(&dlg);
            }
        })
        .forget();
    }
    conn_section.append_child(&add_conn_btn).ok();
    left_panel.append_child(&conn_section).ok();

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

    render_nodes(&dlg);
    render_conns(&dlg);
    update_preview(&dlg);
}

fn generate_code(dlg: &Rc<Dlg>) -> String {
    let st = dlg.st.borrow();
    generate_flowchart(&st.direction, &st.nodes, &st.connections)
}

fn render_nodes(dlg: &Rc<Dlg>) {
    dlg.node_list.set_inner_html("");
    let count = dlg.st.borrow().nodes.len();
    for i in 0..count {
        let node = dlg.st.borrow().nodes[i].clone();
        let row = dom::div("wizard-row");

        let id_input: HtmlInputElement = text_input("", "", &node.id);
        dom::set_style(&id_input, "width", "40px");
        {
            let dlg = dlg.clone();
            let inp = id_input.clone();
            on(&id_input, "change", move |_e: Event| {
                dlg.st.borrow_mut().nodes[i].id = inp.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let text_in = text_input("", "", &node.text);
        dom::set_style(&text_in, "flex", "1");
        {
            let dlg = dlg.clone();
            let inp = text_in.clone();
            on(&text_in, "input", move |_e: Event| {
                dlg.st.borrow_mut().nodes[i].text = inp.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let type_sel: HtmlSelectElement = select();
        for (tid, label) in NODE_TYPES {
            type_sel.append_child(&option(tid, label, tid == node.node_type)).ok();
        }
        {
            let dlg = dlg.clone();
            let sel = type_sel.clone();
            on(&type_sel, "change", move |_e: Event| {
                dlg.st.borrow_mut().nodes[i].node_type = sel.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let del_btn = button("x", "wizard-del-btn");
        {
            let dlg = dlg.clone();
            on(&del_btn, "click", move |_e: Event| {
                {
                    let mut st = dlg.st.borrow_mut();
                    let removed = st.nodes.remove(i);
                    st.connections.retain(|c| c.from != removed.id && c.to != removed.id);
                }
                render_nodes(&dlg);
                render_conns(&dlg);
                update_preview(&dlg);
            })
            .forget();
        }

        for c in [&id_input as &HtmlElement, &text_in, &type_sel, &del_btn] {
            row.append_child(c).ok();
        }
        dlg.node_list.append_child(&row).ok();
    }
}

fn render_conns(dlg: &Rc<Dlg>) {
    dlg.conn_list.set_inner_html("");
    let count = dlg.st.borrow().connections.len();
    for i in 0..count {
        let conn = dlg.st.borrow().connections[i].clone();
        let nodes = dlg.st.borrow().nodes.clone();
        let row = dom::div("wizard-row");

        let from_sel = select();
        for n in &nodes {
            from_sel.append_child(&option(&n.id, &format!("{} - {}", n.id, n.text), n.id == conn.from)).ok();
        }
        {
            let dlg = dlg.clone();
            let sel = from_sel.clone();
            on(&from_sel, "change", move |_e: Event| {
                dlg.st.borrow_mut().connections[i].from = sel.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let arrow = el("span", "", Some(" \u{2192} "));
        dom::set_attr(&arrow, "style", "font-size:16px;margin:0 4px;");

        let to_sel = select();
        for n in &nodes {
            to_sel.append_child(&option(&n.id, &format!("{} - {}", n.id, n.text), n.id == conn.to)).ok();
        }
        {
            let dlg = dlg.clone();
            let sel = to_sel.clone();
            on(&to_sel, "change", move |_e: Event| {
                dlg.st.borrow_mut().connections[i].to = sel.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let label_input = text_input("", "Beschr.", &conn.label);
        dom::set_style(&label_input, "width", "60px");
        {
            let dlg = dlg.clone();
            let inp = label_input.clone();
            on(&label_input, "input", move |_e: Event| {
                dlg.st.borrow_mut().connections[i].label = inp.value();
                update_preview(&dlg);
            })
            .forget();
        }

        let del_btn = button("x", "wizard-del-btn");
        {
            let dlg = dlg.clone();
            on(&del_btn, "click", move |_e: Event| {
                dlg.st.borrow_mut().connections.remove(i);
                render_conns(&dlg);
                update_preview(&dlg);
            })
            .forget();
        }

        for c in [&from_sel as &HtmlElement, &arrow, &to_sel, &label_input, &del_btn] {
            row.append_child(c).ok();
        }
        dlg.conn_list.append_child(&row).ok();
    }
}

fn update_preview(dlg: &Rc<Dlg>) {
    let code = generate_code(dlg);
    dlg.code_div.set_text_content(Some(&code));
    let preview = dlg.preview_div.clone();
    wasm_bindgen_futures::spawn_local(async move {
        match render_mermaid_svg("fc-preview-", &code).await {
            Ok(svg) => preview.set_inner_html(&svg),
            Err(_) => preview.set_inner_html("<span style=\"opacity:0.5\">Vorschau nicht verfuegbar</span>"),
        }
    });
}
