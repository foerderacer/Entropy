//! Vorbild: src/modules/export-html.js
//! Dokument als eigenstaendige HTML-Datei exportieren. Das HTML-Geruest: `entropy_core::export_html`.
use crate::modules::renderer::render_markdown;
use crate::{args, bus, dom, ipc};
use entropy_core::export_html::{build_html_document, doc_title};
use wasm_bindgen::JsCast;

pub fn init_export_html() {
    bus::register("export:html", |_| async move {
        let content = bus::execute("editor:get-content", args![]).await?.as_string().unwrap_or_default();
        let tab = bus::execute("tabs:get-active", args![]).await?;
        let title = doc_title(dom::get_str(&tab, "name").as_deref());
        let html = build_html_document(&title, &render_markdown(&content, false));

        if ipc::is_tauri() {
            export_tauri(&html, &title).await;
        } else {
            export_browser(&html, &title);
        }
        bus::ok()
    });
}

async fn export_tauri(html: &str, title: &str) {
    // Abgebrochen / Fehler: nichts tun
    let opts = ipc::SaveOptions {
        filters: vec![ipc::DialogFilter::new("HTML", &["html"])],
        default_path: Some(format!("{title}.html")),
        title: None,
    };
    if let Ok(Some(path)) = ipc::save_dialog(opts).await {
        if !path.is_empty() {
            let _ = ipc::write_text_file(&path, html).await;
        }
    }
}

fn export_browser(html: &str, title: &str) {
    let parts = js_sys::Array::of1(&wasm_bindgen::JsValue::from_str(html));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("text/html");
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    let a: web_sys::HtmlAnchorElement = dom::document().create_element("a").unwrap().unchecked_into();
    a.set_href(&url);
    a.set_download(&format!("{title}.html"));
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
}
