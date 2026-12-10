//! Vorbild: src/modules/doc-hierarchy.js
//!
//! Dok. hoch / Dok. runter: folgt den Links auf uebergeordnete bzw. untergeordnete
//! Dokumente (Erkennung in entropy_core::doc_hierarchy).
use crate::area_registry::active_tab;
use crate::args;
use crate::bus;
use crate::dom::{self, el};
use crate::ipc;
use entropy_core::doc_hierarchy::extract_related_documents;
use wasm_bindgen::prelude::*;

pub fn init_doc_hierarchy() {
    bus::register("doc:go-up", |_a| async move {
        follow_links("parents", "Kein uebergeordnetes Dokument verlinkt.").await?;
        bus::ok()
    });

    bus::register("doc:go-down", |_a| async move {
        follow_links("children", "Kein untergeordnetes Dokument verlinkt.").await?;
        bus::ok()
    });
}

fn decode(link: &str) -> Result<String, JsValue> {
    js_sys::decode_uri_component(link).map(String::from).map_err(JsValue::from)
}

async fn follow_links(kind: &str, empty_message: &str) -> Result<(), JsValue> {
    let content = bus::execute("editor:get-content", args![]).await?.as_string().unwrap_or_default();
    let related = extract_related_documents(&content);
    let all = if kind == "parents" { related.parents } else { related.children };
    // [...new Set(...)]
    let mut links: Vec<String> = Vec::new();
    for l in all {
        if !links.contains(&l) {
            links.push(l);
        }
    }

    if links.is_empty() {
        show_notification(empty_message);
        return Ok(());
    }

    if links.len() == 1 {
        open_relative_link(links[0].clone()).await?;
        return Ok(());
    }

    let overlay = dom::div("modal-overlay");
    let modal = dom::div("modal");

    let title = el(
        "h3",
        "",
        Some(if kind == "parents" { "Uebergeordnetes Dokument" } else { "Untergeordnetes Dokument" }),
    );
    let _ = modal.append_child(&title);

    for link in links {
        let btn = el("button", "", None);
        let _ = btn.style().set_css_text("display:block;width:100%;text-align:left;padding:8px 12px;margin:4px 0;cursor:pointer;border:1px solid var(--border);border-radius:4px;background:var(--bg-secondary);color:var(--fg);font-size:14px;");
        btn.set_text_content(Some(&decode(&link)?));
        let o = overlay.clone();
        dom::on(&btn, "click", move |_| {
            o.remove();
            let link = link.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = open_relative_link(link).await;
            });
        });
        let _ = modal.append_child(&btn);
    }

    let cancel = dom::div("modal-actions");
    let cancel_btn = el("button", "", Some("Abbrechen"));
    {
        let o = overlay.clone();
        dom::on(&cancel_btn, "click", move |_| o.remove());
    }
    let _ = cancel.append_child(&cancel_btn);
    let _ = modal.append_child(&cancel);

    let _ = overlay.append_child(&modal);
    {
        let o = overlay.clone();
        dom::on(&overlay, "click", move |e| {
            let is_overlay = e.target().map(|t| JsValue::from(t) == JsValue::from(o.clone())).unwrap_or(false);
            if is_overlay {
                o.remove();
            }
        });
    }
    let _ = dom::body().append_child(&overlay);
    Ok(())
}

async fn open_relative_link(link: String) -> Result<(), JsValue> {
    // ABWEICHUNG: statt execute('tabs:get-active') direkt der aktive Reiter des aktiven
    // Bereichs (dasselbe wie activeTabOf(getActiveArea()) im Original-Befehl).
    let path = active_tab().and_then(|t| t.path()).filter(|p| !p.is_empty());
    let Some(path) = path else {
        show_notification("Kann nur relative Links oeffnen, wenn eine Datei geoeffnet ist.");
        return Ok(());
    };

    // path.replace(/[^/]+$/, '')
    let base_path = match path.rfind('/') {
        Some(i) => &path[..=i],
        None => "",
    };
    let target_path = format!("{base_path}{}", decode(&link)?);

    if ipc::is_tauri() {
        let result: Result<(), JsValue> = async {
            let content = ipc::read_text_file(&target_path).await.map_err(|e| JsValue::from_str(&e))?;
            let name = target_path.rsplit('/').next().unwrap_or("").to_string();
            let meta = dom::obj();
            dom::set(&meta, "path", &JsValue::from_str(&target_path));
            bus::execute("tabs:open", vec![name.into(), content.into(), meta]).await?;
            Ok(())
        }
        .await;
        if result.is_err() {
            show_notification(&format!("Datei konnte nicht geoeffnet werden: {link}"));
        }
    } else {
        show_notification("Relative Links oeffnen ist nur in der Tauri-Anwendung moeglich.");
    }
    Ok(())
}

fn show_notification(message: &str) {
    let e = dom::div("");
    let _ = e.style().set_css_text("position:fixed;bottom:16px;right:16px;padding:10px 16px;background:var(--bg-secondary);border:1px solid var(--border);border-radius:6px;font-size:13px;z-index:200;color:var(--fg);box-shadow:0 4px 16px rgba(0,0,0,0.2);");
    e.set_text_content(Some(message));
    let _ = dom::body().append_child(&e);
    dom::set_timeout(3000, move || e.remove());
}
