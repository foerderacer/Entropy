//! Vorbild: src/modules/renderer.js
//! Vorschau eines Datei-Bereichs: Markdown rendern (Logik in `entropy_core::markdown`), Klicks
//! (Kontrollkaestchen, Anker, file:-Links, Cursor setzen), Mermaid-Diagramme und Zeilenanker.

use crate::area_registry::{active_tab_of, get_active_area, Anchor, AreaRef, TabRef};
use crate::modules::local_images::apply_local_images;
use crate::{bus, dom, vendor};
use entropy_core::image_paths::{doc_dir, file_url_to_path};
use entropy_core::markdown::{self as md, MarkdownHooks, RenderOptions};
use entropy_core::scroll_anchors;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, HtmlElement, MouseEvent};

pub use entropy_core::markdown::{slugify, validate_link};

/// KaTeX und highlight.js aus dem Vendor-Bundle.
struct VendorHooks;

impl MarkdownHooks for VendorHooks {
    fn katex(&self, tex: &str, display: bool) -> Option<String> {
        // ABWEICHUNG: vendor::katex kennt keinen Fehlerfall (throwOnError: false wirft praktisch nie);
        // der `<code>`-Ersatz des JS-`catch` greift daher nicht.
        Some(vendor::katex(tex, display))
    }
    fn highlight(&self, code: &str, lang: &str) -> String {
        vendor::highlight(code, lang)
    }
}

/// `renderMarkdown(source, { preview })`.
/// `preview`: Bildquellen fuer den lokalen Loader vorbereiten (nur in der Vorschau).
pub fn render_markdown(source: &str, preview: bool) -> String {
    md::render_markdown(source, RenderOptions { preview }, &VendorHooks)
}

/// JS `parseInt(s, 10)`; `None` = NaN
fn parse_int(s: &str) -> Option<f64> {
    let t = s.trim_start_matches(entropy_core::stats::is_js_space);
    let (neg, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let v: f64 = digits.parse().ok()?;
    Some(if neg { -v } else { v })
}

fn handle_anchor_click(event: &Event, preview_el: &HtmlElement) {
    let Some(target) = event.target() else { return };
    let Some(a) = dom::closest(&target, "a[href^=\"#\"]") else { return };
    event.prevent_default();
    let href = a.get_attribute("href").unwrap_or_default();
    let mut id = href.get(1..).unwrap_or("").to_string();
    if let Ok(d) = js_sys::decode_uri_component(&id) {
        if let Some(d) = d.as_string() {
            id = d;
        }
    }
    if id.is_empty() {
        return;
    }
    let find = |i: &str| preview_el.query_selector(&format!("[id=\"{}\"]", web_sys::css::escape(i))).ok().flatten();
    let found = find(&id).or_else(|| find(&slugify(&id)));
    if let Some(t) = found {
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_block(web_sys::ScrollLogicalPosition::Start);
        t.scroll_into_view_with_scroll_into_view_options(&opts);
    }
}

/// file:-Links duerfen das App-Fenster nicht wegnavigieren; sie werden in Entropy geoeffnet.
fn handle_file_link_click(event: &Event) {
    let Some(target) = event.target() else { return };
    let Some(a) = dom::closest(&target, "a[href^=\"file:\"]") else { return };
    event.prevent_default();
    let href = a.get_attribute("href").unwrap_or_default();
    if let Ok(path) = file_url_to_path(&href) {
        bus::fire("files:open", crate::args![path]);
    }
}

// ---------------------------------------------------------------- Mermaid

thread_local! {
    static MERMAID_SANDBOX: RefCell<Option<HtmlElement>> = const { RefCell::new(None) };
    /// Fertige Diagramme, ueber ihren Quelltext wiedererkannt (je Thema), aelteste vorn.
    static DIAGRAM_CACHE: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static MERMAID_LIB: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    static MERMAID_THEME: RefCell<Option<String>> = const { RefCell::new(None) };
}

const MAX_DIAGRAMS: usize = 60;

fn get_mermaid_sandbox() -> HtmlElement {
    let existing = MERMAID_SANDBOX.with(|s| s.borrow().clone());
    if let Some(s) = existing {
        if dom::body().contains(Some(&s)) {
            return s;
        }
    }
    let s = dom::el("div", "", None);
    s.set_id("mermaid-sandbox");
    let _ = s.style().set_css_text("position:fixed;left:-9999px;top:-9999px;width:1px;height:1px;overflow:hidden;");
    let _ = dom::body().append_child(&s);
    MERMAID_SANDBOX.with(|m| *m.borrow_mut() = Some(s.clone()));
    s
}

fn current_mermaid_theme() -> String {
    let light = dom::document().document_element().and_then(|e| e.get_attribute("data-theme")).as_deref() == Some("light");
    if light {
        return "default".into();
    }
    let dark = dom::window().match_media("(prefers-color-scheme: dark)").ok().flatten().is_some_and(|m| m.matches());
    if dark { "dark".into() } else { "default".into() }
}

fn call(obj: &JsValue, name: &str, args: &[&JsValue]) -> Result<JsValue, JsValue> {
    let f: js_sys::Function = dom::get(obj, name).dyn_into().map_err(|_| JsValue::from_str("keine Funktion"))?;
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    f.apply(obj, &arr)
}

async fn get_mermaid() -> Result<JsValue, JsValue> {
    let lib = MERMAID_LIB.with(|m| m.borrow().clone());
    let lib = match lib {
        Some(l) => l,
        None => {
            let l = vendor::mermaid().await?;
            MERMAID_LIB.with(|m| *m.borrow_mut() = Some(l.clone()));
            l
        }
    };
    let theme = current_mermaid_theme();
    if MERMAID_THEME.with(|t| t.borrow().as_deref() != Some(theme.as_str())) {
        let cfg = dom::obj();
        dom::set(&cfg, "startOnLoad", &JsValue::FALSE);
        dom::set(&cfg, "theme", &JsValue::from_str(&theme));
        dom::set(&cfg, "securityLevel", &JsValue::from_str("strict"));
        call(&lib, "initialize", &[&cfg])?;
        MERMAID_THEME.with(|t| *t.borrow_mut() = Some(theme));
        DIAGRAM_CACHE.with(|c| c.borrow_mut().clear());
    }
    Ok(lib)
}

fn remember_diagram(key: &str, svg: &str) {
    DIAGRAM_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.retain(|(k, _)| k != key);
        c.push((key.to_string(), svg.to_string()));
        while c.len() > MAX_DIAGRAMS {
            c.remove(0);
        }
    });
}

/// `Math.random().toString(36).slice(2, 8)`
fn random_id() -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut x = js_sys::Math::random();
    let mut s = String::new();
    for _ in 0..6 {
        x *= 36.0;
        let d = x.floor();
        x -= d;
        s.push(D[(d as usize).min(35)] as char);
    }
    s
}

async fn render_mermaid_blocks(container: &HtmlElement) {
    let blocks = dom::query_all(container, ".mermaid");
    if blocks.is_empty() {
        return;
    }
    let theme = current_mermaid_theme();
    let same_theme = MERMAID_THEME.with(|t| t.borrow().as_deref() == Some(theme.as_str()));
    let mut open = Vec::new();
    for block in blocks {
        let src = block.text_content().unwrap_or_default();
        let cached =
            if same_theme { DIAGRAM_CACHE.with(|c| c.borrow().iter().find(|(k, _)| *k == src).map(|(_, v)| v.clone())) } else { None };
        match cached {
            Some(svg) => block.set_inner_html(&svg),
            None => open.push(block),
        }
    }
    if open.is_empty() {
        return;
    }
    // Mermaid nicht verfuegbar: nichts tun
    let Ok(mermaid) = get_mermaid().await else { return };
    let sandbox = get_mermaid_sandbox();
    for block in open {
        if !block.is_connected() {
            continue;
        }
        let source = block.text_content().unwrap_or_default();
        let id = format!("mermaid-{}", random_id());
        let result = async {
            let p = call(&mermaid, "render", &[&JsValue::from_str(&id), &JsValue::from_str(&source), &sandbox])?;
            let r = JsFuture::from(js_sys::Promise::resolve(&p)).await?;
            dom::get_str(&r, "svg").ok_or(JsValue::NULL)
        }
        .await;
        match result {
            Ok(svg) => {
                remember_diagram(&source, &svg);
                if block.is_connected() {
                    block.set_inner_html(&svg);
                }
            }
            Err(_) => block.set_inner_html("<pre style=\"color:red;\">Mermaid-Fehler</pre>"),
        }
    }
}

// ---------------------------------------------------------------- Zeilenanker

struct Sortable(Anchor);
impl scroll_anchors::Anchor for Sortable {
    fn start(&self) -> f64 {
        self.0.start
    }
    fn end(&self) -> f64 {
        self.0.end
    }
}

/// Zeilenanker der Vorschau: [{ el, start, end }] in Dokumentreihenfolge.
fn build_anchors(preview_el: &HtmlElement) -> Vec<Anchor> {
    let mut out = Vec::new();
    for el in dom::query_all(preview_el, "[data-line-start]") {
        let Some(start) = el.get_attribute("data-line-start").as_deref().and_then(parse_int) else { continue };
        let end_attr = el.get_attribute("data-line-end").filter(|s| !s.is_empty()).unwrap_or_else(|| start.to_string());
        let end = parse_int(&end_attr).unwrap_or(start);
        out.push(Sortable(Anchor { el: Some(el), start, end }));
    }
    scroll_anchors::sort_anchors(&mut out);
    out.into_iter().map(|s| s.0).collect()
}

fn set_anchors(area: &AreaRef, anchors: Vec<Anchor>) {
    area.s.borrow_mut().anchors = anchors;
}

/// Vorschau eines Datei-Bereichs. render() baut die Vorschau neu auf und
/// aktualisiert danach lokale Bilder, Diagramme und die Zeilenanker.
pub fn create_preview(area: &AreaRef) {
    let preview_el = area.preview_pane.clone();
    let weak: Weak<crate::area_registry::Area> = Rc::downgrade(area);

    {
        let weak = weak.clone();
        dom::on(&preview_el, "click", move |event: Event| {
            let Some(cb) = dom::event_target_el(&event) else { return };
            let Some(input) = cb.dyn_ref::<web_sys::HtmlInputElement>() else { return };
            if cb.tag_name() != "INPUT" || input.type_() != "checkbox" || !cb.has_attribute("data-checkbox-line") {
                return;
            }
            event.prevent_default();
            let line = cb.get_attribute("data-checkbox-line").as_deref().and_then(parse_int).unwrap_or(f64::NAN);
            if let Some(area) = weak.upgrade() {
                if let Some(f) = area.hook_toggle_checkbox() {
                    f(line);
                }
            }
        });
    }
    {
        let p = preview_el.clone();
        dom::on(&preview_el, "click", move |event: Event| handle_anchor_click(&event, &p));
    }
    dom::on(&preview_el, "click", move |event: Event| handle_file_link_click(&event));
    // Linksklick setzt den Cursor im Editor an die Stelle (Zeile des Blocks). Ausnahmen:
    // Kontrollkaestchen (schalten nur um) und Links; auch nicht bei markiertem Text.
    {
        let weak = weak.clone();
        let p = preview_el.clone();
        dom::on(&preview_el, "click", move |event: Event| {
            let button = event.dyn_ref::<MouseEvent>().map_or(0, MouseEvent::button);
            if button != 0 || event.default_prevented() {
                return;
            }
            let Some(t) = dom::event_target_el(&event) else { return };
            if t.closest("a").ok().flatten().is_some() || t.tag_name() == "INPUT" {
                return;
            }
            let selected = dom::window().get_selection().ok().flatten().and_then(|s| s.to_string().as_string()).unwrap_or_default();
            if !selected.is_empty() {
                return;
            }
            let Some(block) = t.closest("[data-line-start]").ok().flatten() else { return };
            if !p.contains(Some(&block)) {
                return;
            }
            let Some(line) = block.get_attribute("data-line-start").as_deref().and_then(parse_int) else { return };
            if let Some(area) = weak.upgrade() {
                if let Some(f) = area.hook_place_cursor_at_line() {
                    f(line);
                }
            }
        });
    }

    area.s.borrow_mut().anchors = Vec::new();
    let render = move |source: String, tab: Option<TabRef>| -> futures::future::LocalBoxFuture<'static, ()> {
        let weak = weak.clone();
        Box::pin(async move {
            let Some(area) = weak.upgrade() else { return };
            let preview_el = area.preview_pane.clone();
            preview_el.set_inner_html(&render_markdown(&source, true));
            set_anchors(&area, build_anchors(&preview_el));
            let path = tab.and_then(|t| t.path()).unwrap_or_default();
            apply_local_images(&preview_el, &doc_dir(&path));
            render_mermaid_blocks(&preview_el).await;
            set_anchors(&area, build_anchors(&preview_el));
        })
    };
    area.h.borrow_mut().render_preview = Some(Rc::new(render));
}

pub fn get_preview_element() -> Option<HtmlElement> {
    get_active_area().map(|a| a.preview_pane.clone())
}

pub fn register_preview_commands() {
    // Gibt es fuer andere Module weiterhin: rendert in den aktiven Bereich.
    bus::register("preview:render", |args: bus::Args| async move {
        let source = bus::arg_str(&args, 0).unwrap_or_default();
        if let Some(area) = get_active_area() {
            let tab = active_tab_of(&area);
            if let Some(f) = area.hook_render_preview() {
                f(source, tab).await;
            }
        }
        bus::ok()
    });
}

