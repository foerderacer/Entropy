//! Vorbild: src/modules/context-menu.js
//! Kontextmenue (Rechtsklick) in Editor und Vorschau. Die Eintraege je Kontext stehen
//! als reine Logik in entropy-core (`entropy_core::context_menu`, mit den Tests).
use crate::bus::{self, execute};
use crate::dom::{self, document, on, request_animation_frame};
use crate::modules::dialogs::show_message;
use crate::modules::insert_helpers::open_image_wizard;
use entropy_core::context_menu::{build_menu_items, Action, Context, Entry};
use std::cell::RefCell;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Event, HtmlElement, KeyboardEvent, MouseEvent};

thread_local! {
    static MENU_EL: RefCell<Option<HtmlElement>> = RefCell::new(None);
}

pub fn init_context_menu() {
    on(&document(), "contextmenu", handle_context_menu);
    on(&document(), "click", |_| close_menu());
    on(&document(), "keydown", |e: Event| {
        if let Some(k) = e.dyn_ref::<KeyboardEvent>() {
            if k.key() == "Escape" {
                close_menu();
            }
        }
    });
}

fn handle_context_menu(e: Event) {
    let target: JsValue = e.target().map(JsValue::from).unwrap_or(JsValue::UNDEFINED);
    let in_editor = dom::closest(&target, ".editor-pane").is_some();
    let in_preview = dom::closest(&target, ".preview-pane").is_some();
    if !in_editor && !in_preview {
        // Kein Browser-Menue (Zurueck, Vorwaerts, Stop, Neu laden); nur in Eingabefeldern bleibt es
        if dom::closest(&target, "input, textarea, select, [contenteditable=\"true\"]").is_none() {
            e.prevent_default();
        }
        return;
    }
    e.prevent_default();
    let detected = detect_context(&target, in_preview);
    if let Some(m) = e.dyn_ref::<MouseEvent>() {
        show_menu(m.client_x() as f64, m.client_y() as f64, detected);
    }
}

/// Erkannter Kontext plus das Element, auf das sich Aktionen beziehen (JS: ctx.el).
pub struct Detected {
    pub ctx: Context,
    pub el: Option<HtmlElement>,
}

/// JS: detectContext(target, inPreview)
pub fn detect_context(target: &JsValue, in_preview: bool) -> Detected {
    if !in_preview {
        return Detected { ctx: Context::Editor, el: None };
    }
    if let Some(checkbox) = dom::closest(target, "input[type=\"checkbox\"]") {
        let checked = checkbox
            .dyn_ref::<web_sys::HtmlInputElement>()
            .map(|i| i.checked())
            .unwrap_or(false);
        return Detected { ctx: Context::Checkbox { checked }, el: Some(checkbox) };
    }
    if let Some(link) = dom::closest(target, "a") {
        let href = link.get_attribute("href").unwrap_or_default();
        let text = link.text_content().unwrap_or_default();
        return Detected { ctx: Context::Link { href, text }, el: Some(link) };
    }
    if let Some(pre) = dom::closest(target, "pre") {
        let text = pre
            .query_selector("code")
            .ok()
            .flatten()
            .and_then(|c| c.text_content())
            .filter(|t| !t.is_empty())
            .or_else(|| pre.text_content())
            .unwrap_or_default();
        return Detected { ctx: Context::Code { text }, el: Some(pre) };
    }
    if let Some(table) = dom::closest(target, "table") {
        return Detected { ctx: Context::Table, el: Some(table) };
    }
    Detected { ctx: Context::Preview, el: None }
}

// ---- Zwischenablage (navigator.clipboard ueber Reflect; fehlende Berechtigung wird ignoriert) ----

fn clipboard() -> Option<JsValue> {
    let c = dom::get(&dom::window().navigator(), "clipboard");
    if c.is_undefined() || c.is_null() { None } else { Some(c) }
}

async fn call_promise(obj: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: js_sys::Function = dom::get(obj, method).dyn_into().map_err(|_| JsValue::from_str("fehlt"))?;
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    let p = f.apply(obj, &arr)?;
    JsFuture::from(p.unchecked_into::<js_sys::Promise>()).await
}

async fn clipboard_write_text(text: &str) {
    if let Some(c) = clipboard() {
        let _ = call_promise(&c, "writeText", &[JsValue::from_str(text)]).await;
    }
}

async fn get_selection() -> String {
    execute("editor:get-selection", bus::Args::new())
        .await
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

async fn copy_selection() {
    let text = get_selection().await;
    if !text.is_empty() {
        clipboard_write_text(&text).await;
    }
}

async fn cut_selection() {
    let text = get_selection().await;
    if text.is_empty() {
        return;
    }
    clipboard_write_text(&text).await;
    let _ = execute("editor:replace-selection", crate::args![""]).await;
}

async fn paste_text() {
    // Berechtigung verweigert: still ignorieren
    if let Some(c) = clipboard() {
        if let Ok(v) = call_promise(&c, "readText", &[]).await {
            if let Some(text) = v.as_string().filter(|t| !t.is_empty()) {
                let _ = execute("editor:insert-at-cursor", crate::args![text]).await;
            }
        }
    }
}

async fn paste_clipboard_image() {
    let not_found = || show_message("Kein Bild in der Zwischenablage gefunden.", "info");
    let Some(c) = clipboard() else { return };
    let Ok(items) = call_promise(&c, "read", &[]).await else {
        not_found().await;
        return;
    };
    for item in js_sys::Array::from(&items).iter() {
        let types = js_sys::Array::from(&dom::get(&item, "types"));
        let img_type = types.iter().filter_map(|t| t.as_string()).find(|t| t.starts_with("image/"));
        if let Some(img_type) = img_type {
            let Ok(blob) = call_promise(&item, "getType", &[JsValue::from_str(&img_type)]).await else {
                not_found().await;
                return;
            };
            let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob.unchecked_into()) else {
                not_found().await;
                return;
            };
            let prefill = crate::modules::insert_helpers::ImagePrefill { url, ..Default::default() };
            open_image_wizard(prefill);
            return;
        }
    }
    not_found().await;
}

fn run(action: Action, el: Option<HtmlElement>) {
    match action {
        Action::Cut => spawn_local(cut_selection()),
        Action::Copy => spawn_local(copy_selection()),
        Action::Paste => spawn_local(paste_text()),
        Action::PasteClipboardImage => spawn_local(paste_clipboard_image()),
        Action::InsertImage => bus::fire("insert:image", bus::Args::new()),
        Action::InsertLink => bus::fire("insert:link", bus::Args::new()),
        Action::ToggleCheckbox => {
            if let Some(e) = el {
                e.click();
            }
        }
        Action::OpenLink(href) => {
            let _ = dom::window().open_with_url_and_target(&href, "_blank");
        }
        Action::CopyLink(text) | Action::CopyCode(text) => spawn_local(async move { clipboard_write_text(&text).await }),
        Action::InsertTableRow => bus::fire("editor:insert-at-cursor", crate::args!["\n| | |\n|---|---|"]),
        Action::DeleteTable => bus::fire("table:delete-at-cursor", bus::Args::new()),
    }
}

fn show_menu(x: f64, y: f64, detected: Detected) {
    close_menu();
    let menu = dom::div("context-menu");
    let _ = menu.style().set_css_text(&format!("position:fixed;left:{x}px;top:{y}px;"));

    for entry in build_menu_items(&detected.ctx) {
        match entry {
            Entry::Separator => {
                menu.append_child(&dom::div("context-menu-separator")).unwrap();
            }
            Entry::Item { label, action } => {
                let row = dom::el("div", "context-menu-item", Some(&label));
                let el = detected.el.clone();
                on(&row, "mousedown", move |e: Event| {
                    e.prevent_default();
                    e.stop_propagation();
                    close_menu();
                    run(action.clone(), el.clone());
                });
                menu.append_child(&row).unwrap();
            }
        }
    }

    dom::body().append_child(&menu).unwrap();
    MENU_EL.with(|m| *m.borrow_mut() = Some(menu));

    request_animation_frame(move || {
        let Some(menu) = MENU_EL.with(|m| m.borrow().clone()) else { return };
        let rect = menu.get_bounding_client_rect();
        let w = dom::window();
        let iw = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let ih = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        if rect.right() > iw {
            dom::set_style(&menu, "left", &format!("{}px", x - rect.width()));
        }
        if rect.bottom() > ih {
            dom::set_style(&menu, "top", &format!("{}px", y - rect.height()));
        }
    });
}

fn close_menu() {
    if let Some(m) = MENU_EL.with(|m| m.borrow_mut().take()) {
        m.remove();
    }
}
