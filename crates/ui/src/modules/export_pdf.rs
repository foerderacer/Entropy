//! Vorbild: src/modules/export-pdf.js
//! PDF-Export und Drucken im selben Fenster (Bereich `#print-root`). Reine Teile (CSS, Inhaltsverzeichnis,
//! Dokument): `entropy_core::export_pdf`.
//!
//! ABWEICHUNG: Die CSS-Dateien kommen nicht per `?inline`-Import, sondern werden per fetch aus
//! `vendor/hljs-github.min.css` (und `vendor/katex.min.css` fuer `build_print_document`) geladen.
use crate::modules::renderer::get_preview_element;
use crate::{args, bus, dom};
use entropy_core::export_html::doc_title;
pub use entropy_core::export_pdf::{build_print_document, build_toc_html, scope_css};
use entropy_core::export_pdf::{build_in_page_css, build_print_root_html};
use entropy_core::headings::extract_headings;
use futures::future::{join_all, select, Either};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlElement, HtmlImageElement};


thread_local! {
    static HLJS_CSS: RefCell<Option<String>> = RefCell::new(None);
}

pub fn init_export_pdf() {
    bus::register("export:pdf", |_| async move {
        print_in_place(true).await?;
        bus::ok()
    });

    bus::register("file:print", |_| async move {
        print_in_place(false).await?;
        bus::ok()
    });
}

/// Textdatei der Oberflaeche laden (fetch); bei Fehler "".
async fn fetch_text(url: &str) -> String {
    let Ok(resp) = JsFuture::from(dom::window().fetch_with_str(url)).await else { return String::new() };
    let Ok(resp) = resp.dyn_into::<web_sys::Response>() else { return String::new() };
    if !resp.ok() {
        return String::new();
    }
    let Ok(p) = resp.text() else { return String::new() };
    JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default()
}

/// Inhalt von vendor/hljs-github.min.css (einmal geladen).
pub async fn hljs_css() -> String {
    if let Some(c) = HLJS_CSS.with(|c| c.borrow().clone()) {
        return c;
    }
    let css = fetch_text("vendor/hljs-github.min.css").await;
    HLJS_CSS.with(|c| *c.borrow_mut() = Some(css.clone()));
    css
}

/// Inhalt von vendor/katex.min.css.
pub async fn katex_css() -> String {
    fetch_text("vendor/katex.min.css").await
}

fn remove_print_root() {
    if let Some(e) = dom::by_id("print-root") {
        e.remove();
    }
    if let Some(e) = dom::by_id("print-style") {
        e.remove();
    }
}

async fn wait_for_images(root: &HtmlElement, timeout: i32) {
    let pending: Vec<HtmlImageElement> = dom::query_all(root, "img")
        .into_iter()
        .filter_map(|e| e.dyn_into::<HtmlImageElement>().ok())
        .filter(|img| !img.complete())
        .collect();
    if pending.is_empty() {
        return;
    }
    let loads = join_all(pending.into_iter().map(|img| async move {
        let p = js_sys::Promise::new(&mut |resolve, _| {
            let opts = web_sys::AddEventListenerOptions::new();
            opts.set_once(true);
            let _ = img.add_event_listener_with_callback_and_add_event_listener_options("load", &resolve, &opts);
            let _ = img.add_event_listener_with_callback_and_add_event_listener_options("error", &resolve, &opts);
        });
        let _ = JsFuture::from(p).await;
    }));
    let a = Box::pin(loads);
    let b = Box::pin(dom::sleep(timeout));
    match select(a, b).await {
        Either::Left(_) | Either::Right(_) => {}
    }
}

/// `new Promise(resolve => requestAnimationFrame(() => setTimeout(resolve, ms)))`
async fn raf_then_timeout(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        let cb = Closure::once_into_js(move || {
            let _ = dom::window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        });
        let _ = dom::window().request_animation_frame(cb.unchecked_ref());
    });
    let _ = JsFuture::from(p).await;
}

/// Druckt im selben Fenster (ein zweites Fenster oeffnet die Desktop-App nicht): Die
/// formatierte Seite wird kurz ausgeblendet eingefuegt, das Druckfenster des Systems geht
/// auf ("Als PDF speichern" gibt es dort), danach wird zurueckgebaut.
/// include_toc: Export PDF mit Inhaltsverzeichnis, Drucken ohne.
async fn print_in_place(include_toc: bool) -> Result<(), JsValue> {
    let content = bus::execute("editor:get-content", args![]).await?.as_string().unwrap_or_default();
    let tab = bus::execute("tabs:get-active", args![]).await?;
    let tab_name = dom::get_str(&tab, "name");
    let title = doc_title(tab_name.as_deref());
    let filename = tab_name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Dokument.md".to_string());

    let body_html = match get_preview_element() {
        Some(p) => collect_preview_html(&p),
        None => String::new(),
    };
    let headings: Vec<(u32, String)> = extract_headings(&content).into_iter().map(|h| (h.level as u32, h.title)).collect();
    let toc_html = if include_toc && !headings.is_empty() { build_toc_html(&headings) } else { String::new() };

    let css = build_in_page_css(&hljs_css().await);

    remove_print_root();
    let style = dom::el("style", "", None);
    style.set_id("print-style");
    style.set_text_content(Some(&css));
    let root = dom::div("");
    root.set_id("print-root");
    root.set_inner_html(&build_print_root_html(&title, &filename, &toc_html, &body_html));
    let head = dom::document().head().ok_or_else(|| JsValue::from_str("kein head"))?;
    head.append_child(&style)?;
    dom::body().append_child(&root)?;

    // Der Dateiname des PDF kommt vom Titel der Seite
    let old_title = dom::document().title();
    dom::document().set_title(&title);
    let cleanup: Rc<dyn Fn()> = Rc::new(move || {
        dom::document().set_title(&old_title);
        remove_print_root();
    });
    let cleanup2 = cleanup.clone();
    let closure = Closure::<dyn FnMut()>::new(move || cleanup2());
    let func: js_sys::Function = closure.as_ref().unchecked_ref::<js_sys::Function>().clone();
    closure.forget();
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_once(true);
    let _ = dom::window().add_event_listener_with_callback_and_add_event_listener_options("afterprint", &func, &opts);

    let result: Result<(), JsValue> = async {
        wait_for_images(&root, 3000).await;
        // Schriften und Stile setzen lassen
        raf_then_timeout(150).await;
        dom::window().print()
    }
    .await;
    if let Err(err) = result {
        let _ = dom::window().remove_event_listener_with_callback("afterprint", &func);
        cleanup();
        return Err(err);
    }
    Ok(())
}

fn collect_preview_html(preview_el: &HtmlElement) -> String {
    let Ok(clone) = preview_el.clone_node_with_deep(true) else { return String::new() };
    let clone: HtmlElement = match clone.dyn_into() {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    // Checkboxen fuer Print deaktivieren (kein onClick mehr noetig)
    for cb in dom::query_all(&clone, "input[type=\"checkbox\"]") {
        let _ = cb.remove_attribute("onclick");
        dom::set_attr(&cb, "disabled", "");
    }
    // Mermaid: ist das SVG gerendert, bleibt es durch cloneNode erhalten
    clone.inner_html()
}
