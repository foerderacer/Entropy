//! Vorbild: src/modules/viewers/pdf-viewer.js
//!
//! PDF-Reader auf Basis von pdf.js: Seiten werden erst gezeichnet, wenn sie
//! sichtbar werden. Text ist markierbar; Suche markiert Treffer.
//!
//! pdf.js kommt ueber `vendor::pdfjs()` (window.EntropyVendor.pdfjs; der
//! Worker-Pfad wird dort gesetzt). Alle pdf.js-Objekte bleiben opake JsValue
//! und werden ueber `js_sys::Reflect` angesprochen.
use crate::dom::{self, el, get, obj, set};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlElement, HtmlInputElement, KeyboardEvent};

// ---------------------------------------------------------------- JS-Hilfen

/// `obj.name(...args)`
fn call(o: &JsValue, name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let f: js_sys::Function = get(o, name).dyn_into().map_err(|_| JsValue::from_str(&format!("{name} fehlt")))?;
    let arr = js_sys::Array::new();
    for a in args {
        arr.push(a);
    }
    f.apply(o, &arr)
}

/// Wartet auf eine Promise (oder liefert einen Nicht-Promise-Wert direkt).
async fn await_js(v: JsValue) -> Result<JsValue, JsValue> {
    match v.dyn_into::<js_sys::Promise>() {
        Ok(p) => JsFuture::from(p).await,
        Err(v) => Ok(v),
    }
}

fn num(o: &JsValue, key: &str) -> f64 {
    get(o, key).as_f64().unwrap_or(0.0)
}

// ---------------------------------------------------------------- Typen

/// Optionen wie `new PdfViewer(host, { onFitZoom })`.
#[derive(Default, Clone)]
pub struct PdfViewerOpts {
    /// "Breite": gewuenschter Zoom in Prozent (viewer.js setzt damit den Zoom des Bereichs).
    pub on_fit_zoom: Option<Rc<dyn Fn(f64)>>,
}

struct Page {
    wrap: HtmlElement,
    /// Massstab, mit dem die Seite zuletzt gezeichnet wurde (0 = nicht gezeichnet)
    rendered: Cell<f64>,
    /// laufende pdf.js-RenderTask
    task: RefCell<Option<JsValue>>,
}

#[derive(Default)]
struct State {
    scale: f64,
    fit_width: bool,
    pages: Vec<Rc<Page>>,
    query: String,
    matches: Vec<usize>,
    match_index: i64,
    /// PDFDocumentProxy
    doc: Option<JsValue>,
    /// Groesse der ersten Seite bei Massstab 1 (Breite, Hoehe)
    base_size: Option<(f64, f64)>,
    text_cache: HashMap<usize, String>,
}

struct Inner {
    opts: PdfViewerOpts,
    root: HtmlElement,
    page_input: HtmlInputElement,
    page_count: HtmlElement,
    search_input: HtmlInputElement,
    search_info: HtmlElement,
    scroll_el: HtmlElement,
    pages_el: HtmlElement,
    st: RefCell<State>,
    observer: RefCell<Option<web_sys::IntersectionObserver>>,
    resize_obs: RefCell<Option<web_sys::ResizeObserver>>,
    /// Closures der Observer (leben so lange wie der Viewer)
    keep: RefCell<Vec<JsValue>>,
}

/// PDF-Reader (JS: `class PdfViewer`). Klonbar; alle Klone teilen dieselbe Instanz.
#[derive(Clone)]
pub struct PdfViewer(Rc<Inner>);

impl PdfViewer {
    /// `new PdfViewer(host, opts)`
    pub fn new(host: &HtmlElement, opts: PdfViewerOpts) -> PdfViewer {
        let root = dom::div("pdf-viewer");
        let tb = dom::div("sheet-toolbar pdf-toolbar");
        let page_input: HtmlInputElement = el("input", "pdf-page-input", None).unchecked_into();
        let page_count = el("span", "pdf-page-count", None);
        let search_input: HtmlInputElement = el("input", "pdf-search", None).unchecked_into();
        let search_info = el("span", "sheet-search-info", None);
        let scroll_el = dom::div("pdf-scroll");
        let pages_el = dom::div("pdf-pages");

        let inner = Rc::new(Inner {
            opts,
            root: root.clone(),
            page_input: page_input.clone(),
            page_count: page_count.clone(),
            search_input: search_input.clone(),
            search_info: search_info.clone(),
            scroll_el: scroll_el.clone(),
            pages_el: pages_el.clone(),
            st: RefCell::new(State { scale: 1.0, match_index: -1, ..Default::default() }),
            observer: RefCell::new(None),
            resize_obs: RefCell::new(None),
            keep: RefCell::new(Vec::new()),
        });
        let me = PdfViewer(inner);
        me.build(host, &tb);
        me
    }

    fn weak(&self) -> Weak<Inner> {
        Rc::downgrade(&self.0)
    }

    fn build(&self, host: &HtmlElement, tb: &HtmlElement) {
        let i = &self.0;
        let btn = |label: &str, title: &str, f: Box<dyn Fn(&PdfViewer)>| {
            let b = el("button", "sheet-btn", Some(label));
            b.set_title(title);
            let w = self.weak();
            dom::on(&b, "click", move |_| {
                if let Some(inner) = w.upgrade() {
                    f(&PdfViewer(inner));
                }
            });
            let _ = tb.append_child(&b);
            b
        };
        btn("◀", "Vorherige Seite", Box::new(|v| v.go_to(v.current_page() as f64 - 1.0, false)));
        {
            let w = self.weak();
            dom::on(&i.page_input, "keydown", move |e| {
                let Some(inner) = w.upgrade() else { return };
                let e: KeyboardEvent = e.unchecked_into();
                if e.key() == "Enter" {
                    let v = PdfViewer(inner);
                    let n = js_sys::parse_int(&v.0.page_input.value(), 10);
                    v.go_to(n, false);
                }
            });
        }
        let _ = tb.append_child(&i.page_input);
        let _ = tb.append_child(&i.page_count);
        btn("▶", "Naechste Seite", Box::new(|v| v.go_to(v.current_page() as f64 + 1.0, false)));
        let _ = tb.append_child(&el("span", "sheet-sep", None));
        btn(
            "Breite",
            "Zoom des Bereichs an die Fensterbreite anpassen (Zoom: Fussleiste oder Strg+Mausrad)",
            Box::new(|v| v.fit_zoom()),
        );
        let _ = tb.append_child(&el("span", "sheet-sep", None));
        i.search_input.set_placeholder("Im PDF suchen");
        {
            let w = self.weak();
            dom::on(&i.search_input, "keydown", move |e| {
                let Some(inner) = w.upgrade() else { return };
                let e: KeyboardEvent = e.unchecked_into();
                if e.key() == "Enter" {
                    let v = PdfViewer(inner);
                    let q = v.0.search_input.value();
                    let dir = if e.shift_key() { -1 } else { 1 };
                    wasm_bindgen_futures::spawn_local(async move { v.search(&q, dir).await });
                }
            });
        }
        let _ = tb.append_child(&i.search_input);
        btn(
            "↓",
            "Naechster Treffer",
            Box::new(|v| {
                let v = v.clone();
                let q = v.0.search_input.value();
                wasm_bindgen_futures::spawn_local(async move { v.search(&q, 1).await });
            }),
        );
        btn(
            "↑",
            "Vorheriger Treffer",
            Box::new(|v| {
                let v = v.clone();
                let q = v.0.search_input.value();
                wasm_bindgen_futures::spawn_local(async move { v.search(&q, -1).await });
            }),
        );
        let _ = tb.append_child(&i.search_info);
        let _ = i.root.append_child(tb);

        let _ = i.scroll_el.append_child(&i.pages_el);
        let _ = i.root.append_child(&i.scroll_el);
        let _ = host.append_child(&i.root);

        {
            let w = self.weak();
            dom::on(&i.scroll_el, "scroll", move |_| {
                if let Some(inner) = w.upgrade() {
                    PdfViewer(inner).update_page_input();
                }
            });
        }
        {
            let w = self.weak();
            dom::on(&i.root, "keydown", move |e| {
                let Some(inner) = w.upgrade() else { return };
                let ke: &KeyboardEvent = e.unchecked_ref();
                if (ke.ctrl_key() || ke.meta_key()) && ke.key().to_lowercase() == "f" {
                    e.prevent_default();
                    e.stop_propagation();
                    let _ = inner.search_input.focus();
                    inner.search_input.select();
                }
            });
        }
        i.root.set_tab_index(0);

        // IntersectionObserver: sichtbare Seiten (plus 600px Vorlauf) zeichnen
        {
            let w = self.weak();
            let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
                let Some(inner) = w.upgrade() else { return };
                for en in entries.iter() {
                    if get(&en, "isIntersecting").as_bool() == Some(true) {
                        let target = get(&en, "target");
                        if let Some(idx) = get(&target, "_pageIndex").as_f64() {
                            let v = PdfViewer(inner.clone());
                            wasm_bindgen_futures::spawn_local(async move { v.render_page(idx as usize).await });
                        }
                    }
                }
            });
            let init = web_sys::IntersectionObserverInit::new();
            init.set_root(Some(&i.scroll_el));
            init.set_root_margin("600px 0px");
            if let Ok(o) = web_sys::IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &init) {
                *i.observer.borrow_mut() = Some(o);
            }
            i.keep.borrow_mut().push(cb.into_js_value());
        }
        {
            let w = self.weak();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let Some(inner) = w.upgrade() else { return };
                let fit = inner.st.borrow().fit_width;
                if fit {
                    PdfViewer(inner).apply_fit();
                }
            });
            if let Ok(o) = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
                o.observe(&i.scroll_el);
                *i.resize_obs.borrow_mut() = Some(o);
            }
            i.keep.borrow_mut().push(cb.into_js_value());
        }
    }

    fn observe(&self, wrap: &HtmlElement) {
        if let Some(o) = self.0.observer.borrow().as_ref() {
            o.observe(wrap);
        }
    }
    fn unobserve(&self, wrap: &HtmlElement) {
        if let Some(o) = self.0.observer.borrow().as_ref() {
            o.unobserve(wrap);
        }
    }

    /// `load(bytes)`: Dokument (neu) laden; die aktuelle Seite bleibt erhalten.
    pub async fn load(&self, bytes: &[u8]) -> Result<(), JsValue> {
        let i = &self.0;
        let old_doc = i.st.borrow().doc.clone();
        let keep_page = if old_doc.is_some() { self.current_page() } else { 1 };
        if let Some(d) = old_doc {
            await_js(call(&d, "destroy", &[])?).await?;
        }
        let pdfjs = crate::vendor::pdfjs().await?;
        // pdf.js uebernimmt den Puffer; daher eine Kopie uebergeben.
        let params = obj();
        set(&params, "data", &js_sys::Uint8Array::from(bytes).into());
        set(&params, "isEvalSupported", &JsValue::FALSE);
        let task = call(&pdfjs, "getDocument", &[params])?;
        let doc = await_js(get(&task, "promise")).await?;
        {
            let mut st = i.st.borrow_mut();
            st.doc = Some(doc.clone());
            st.text_cache = HashMap::new();
            st.pages = Vec::new();
        }
        i.pages_el.set_text_content(Some(""));
        let first = await_js(call(&doc, "getPage", &[JsValue::from(1)])?).await?;
        let vp_opts = obj();
        set(&vp_opts, "scale", &JsValue::from(1));
        let vp = call(&first, "getViewport", &[vp_opts])?;
        i.st.borrow_mut().base_size = Some((num(&vp, "width"), num(&vp, "height")));
        let n = num(&doc, "numPages") as usize;
        for k in 0..n {
            let wrap = dom::div("pdf-page");
            set(&wrap, "_pageIndex", &JsValue::from(k as f64));
            let _ = i.pages_el.append_child(&wrap);
            i.st.borrow_mut().pages.push(Rc::new(Page { wrap: wrap.clone(), rendered: Cell::new(0.0), task: RefCell::new(None) }));
            self.observe(&wrap);
        }
        i.page_count.set_text_content(Some(&format!("/ {n}")));
        let (fit, scale) = {
            let st = i.st.borrow();
            (st.fit_width, st.scale)
        };
        if fit {
            self.apply_fit();
        } else {
            self.set_scale(scale, false);
        }
        if keep_page > 1 {
            self.go_to(keep_page as f64, false);
        }
        self.update_page_input();
        Ok(())
    }

    fn apply_fit(&self) {
        let Some((bw, _)) = self.0.st.borrow().base_size else { return };
        let w = self.0.scroll_el.client_width() as f64 - 40.0;
        if w > 100.0 {
            self.set_scale(w / bw, true);
        }
    }

    /// "Breite": setzt den Zoom des Bereichs einmalig auf die passende Groesse (50-200 %).
    pub fn fit_zoom(&self) {
        let Some((bw, _)) = self.0.st.borrow().base_size else { return };
        let w = self.0.scroll_el.client_width() as f64 - 40.0;
        if w <= 100.0 {
            return;
        }
        if let Some(f) = &self.0.opts.on_fit_zoom {
            // Math.round
            f(((w / bw) * 100.0 + 0.5).floor());
        }
    }

    /// Zoom kommt vom Datei-Bereich; 100 % ist die Originalgroesse.
    /// (JS: `setZoomPercent(pct, rescale = true)`)
    pub fn set_zoom_percent(&self, pct: f64, rescale: bool) {
        let scale = pct / 100.0;
        let (cur, has_base) = {
            let st = self.0.st.borrow();
            (st.scale, st.base_size.is_some())
        };
        if (scale - cur).abs() < 0.001 {
            return;
        }
        if has_base && rescale {
            self.set_scale(scale, false);
        } else {
            self.0.st.borrow_mut().scale = scale;
        }
    }

    fn set_scale(&self, s: f64, keep_fit: bool) {
        let pages = {
            let mut st = self.0.st.borrow_mut();
            if !keep_fit {
                st.fit_width = false;
            }
            st.scale = s.max(0.25).min(5.0);
            st.pages.clone()
        };
        let page = self.current_page();
        let (scale, (bw, bh)) = {
            let st = self.0.st.borrow();
            (st.scale, st.base_size.unwrap_or((0.0, 0.0)))
        };
        for p in &pages {
            dom::set_style(&p.wrap, "width", &format!("{}px", js_num(bw * scale)));
            dom::set_style(&p.wrap, "height", &format!("{}px", js_num(bh * scale)));
            p.rendered.set(0.0);
            p.wrap.set_text_content(Some(""));
        }
        self.go_to(page as f64, true);
        // sichtbare Seiten neu zeichnen
        for p in &pages {
            self.unobserve(&p.wrap);
            self.observe(&p.wrap);
        }
    }

    async fn render_page(&self, i: usize) {
        let (p, scale, doc) = {
            let st = self.0.st.borrow();
            let Some(p) = st.pages.get(i).cloned() else { return };
            if p.rendered.get() == st.scale {
                return;
            }
            let Some(doc) = st.doc.clone() else { return };
            (p, st.scale, doc)
        };
        p.rendered.set(scale);
        let Ok(pr) = call(&doc, "getPage", &[JsValue::from((i + 1) as f64)]) else { return };
        let Ok(page) = await_js(pr).await else { return };
        let vp_opts = obj();
        set(&vp_opts, "scale", &JsValue::from(scale));
        let Ok(vp) = call(&page, "getViewport", &[vp_opts]) else { return };
        let (vw, vh) = (num(&vp, "width"), num(&vp, "height"));
        let ratio = {
            let r = dom::window().device_pixel_ratio();
            if r == 0.0 || r.is_nan() { 1.0 } else { r }
        };
        let canvas: web_sys::HtmlCanvasElement = el("canvas", "", None).unchecked_into();
        canvas.set_width((vw * ratio).floor() as u32);
        canvas.set_height((vh * ratio).floor() as u32);
        dom::set_style(&canvas, "width", &format!("{}px", js_num(vw)));
        dom::set_style(&canvas, "height", &format!("{}px", js_num(vh)));
        dom::set_style(&p.wrap, "width", &format!("{}px", js_num(vw)));
        dom::set_style(&p.wrap, "height", &format!("{}px", js_num(vh)));
        let text_div = dom::div("textLayer");
        dom::set_style(&text_div, "--scale-factor", &js_num(scale));
        dom::set_style(&text_div, "--total-scale-factor", &js_num(scale));
        let rendered: Result<(), JsValue> = async {
            let old = p.task.borrow_mut().take();
            if let Some(t) = old {
                call(&t, "cancel", &[])?;
            }
            let ctx = canvas.get_context("2d")?.map(JsValue::from).unwrap_or(JsValue::NULL);
            let ro = obj();
            set(&ro, "canvasContext", &ctx);
            set(&ro, "viewport", &vp);
            let transform: JsValue = if ratio != 1.0 {
                let a = js_sys::Array::new();
                for v in [ratio, 0.0, 0.0, ratio, 0.0, 0.0] {
                    a.push(&JsValue::from(v));
                }
                a.into()
            } else {
                JsValue::NULL
            };
            set(&ro, "transform", &transform);
            let task = call(&page, "render", &[ro])?;
            *p.task.borrow_mut() = Some(task.clone());
            await_js(get(&task, "promise")).await?;
            Ok(())
        }
        .await;
        if rendered.is_err() {
            return; // abgebrochen
        }
        if p.rendered.get() != scale {
            return;
        }
        p.wrap.set_text_content(Some(""));
        let _ = p.wrap.append_child(&canvas);
        let _ = p.wrap.append_child(&text_div);
        let Ok(tcp) = call(&page, "getTextContent", &[]) else { return };
        let Ok(text_content) = await_js(tcp).await else { return };
        let Ok(pdfjs) = crate::vendor::pdfjs().await else { return };
        let tl_opts = obj();
        set(&tl_opts, "textContentSource", &text_content);
        set(&tl_opts, "container", &text_div);
        set(&tl_opts, "viewport", &vp);
        let Ok(ctor) = get(&pdfjs, "TextLayer").dyn_into::<js_sys::Function>() else { return };
        let Ok(tl) = js_sys::Reflect::construct(&ctor, &js_sys::Array::of1(&tl_opts)) else { return };
        let Ok(r) = call(&tl, "render", &[]) else { return };
        if await_js(r).await.is_err() {
            return;
        }
        self.highlight(i);
    }

    /// Aktuelle Seite (1-basiert) nach der Scroll-Position.
    pub fn current_page(&self) -> usize {
        let top = self.0.scroll_el.scroll_top() as f64 + 10.0;
        let st = self.0.st.borrow();
        for (i, p) in st.pages.iter().enumerate() {
            let w = &p.wrap;
            if (w.offset_top() + w.offset_height()) as f64 > top {
                return i + 1;
            }
        }
        1
    }

    fn update_page_input(&self) {
        let active = dom::document().active_element();
        let is_input = active.map(|a| a.is_same_node(Some(&self.0.page_input))).unwrap_or(false);
        if !is_input {
            self.0.page_input.set_value(&self.current_page().to_string());
        }
    }

    /// Springt zu Seite n (1-basiert; NaN wird ignoriert).
    pub fn go_to(&self, n: f64, instant: bool) {
        let top = {
            let st = self.0.st.borrow();
            if st.pages.is_empty() || n.is_nan() {
                return;
            }
            let i = (n.max(1.0).min(st.pages.len() as f64)) as usize - 1;
            st.pages[i].wrap.offset_top() as f64 - 8.0
        };
        let o = web_sys::ScrollToOptions::new();
        o.set_top(top);
        o.set_behavior(if instant { web_sys::ScrollBehavior::Instant } else { web_sys::ScrollBehavior::Auto });
        self.0.scroll_el.scroll_to_with_scroll_to_options(&o);
        self.update_page_input();
    }

    async fn page_text(&self, i: usize) -> String {
        if let Some(t) = self.0.st.borrow().text_cache.get(&i) {
            return t.clone();
        }
        let Some(doc) = self.0.st.borrow().doc.clone() else { return String::new() };
        let mut text = String::new();
        if let Ok(pr) = call(&doc, "getPage", &[JsValue::from((i + 1) as f64)]) {
            if let Ok(page) = await_js(pr).await {
                if let Ok(tcp) = call(&page, "getTextContent", &[]) {
                    if let Ok(tc) = await_js(tcp).await {
                        let items: js_sys::Array = get(&tc, "items").dyn_into().unwrap_or_default();
                        let parts: Vec<String> = items.iter().map(|it| get(&it, "str").as_string().unwrap_or_default()).collect();
                        text = parts.join(" ").to_lowercase();
                    }
                }
            }
        }
        self.0.st.borrow_mut().text_cache.insert(i, text.clone());
        text
    }

    /// Suche: naechster (dir = 1) bzw. vorheriger (dir = -1) Treffer.
    pub async fn search(&self, q: &str, dir: i64) {
        let q = q.trim().to_lowercase();
        let (has_doc, same, n) = {
            let st = self.0.st.borrow();
            (st.doc.is_some(), st.query == q, st.pages.len())
        };
        if q.is_empty() || !has_doc {
            return;
        }
        if !same {
            self.0.st.borrow_mut().query = q.clone();
            let mut matches = Vec::new();
            for i in 0..n {
                let t = self.page_text(i).await;
                // nicht ueberlappend wie die indexOf-Schleife im Original
                for _ in 0..t.matches(q.as_str()).count() {
                    matches.push(i);
                }
            }
            {
                let mut st = self.0.st.borrow_mut();
                st.matches = matches;
                st.match_index = -1;
            }
            for i in 0..n {
                self.highlight(i);
            }
        }
        let target = {
            let mut st = self.0.st.borrow_mut();
            if st.matches.is_empty() {
                None
            } else {
                let len = st.matches.len() as i64;
                st.match_index = (st.match_index + dir + len) % len;
                Some((st.match_index, len, st.matches[st.match_index as usize]))
            }
        };
        match target {
            None => self.0.search_info.set_text_content(Some("Nicht gefunden")),
            Some((idx, len, page)) => {
                self.0.search_info.set_text_content(Some(&format!("{} / {}", idx + 1, len)));
                self.go_to((page + 1) as f64, false);
            }
        }
    }

    fn highlight(&self, i: usize) {
        let (wrap, query) = {
            let st = self.0.st.borrow();
            let Some(p) = st.pages.get(i) else { return };
            (p.wrap.clone(), st.query.clone())
        };
        for s in dom::query_all(&wrap, ".textLayer span") {
            let hit = !query.is_empty() && s.text_content().unwrap_or_default().to_lowercase().contains(&query);
            dom::toggle_class(&s, "pdf-hit", hit);
        }
    }

    /// `destroy()`
    pub fn destroy(&self) {
        if let Some(o) = self.0.observer.borrow().as_ref() {
            o.disconnect();
        }
        if let Some(o) = self.0.resize_obs.borrow().as_ref() {
            o.disconnect();
        }
        let doc = self.0.st.borrow_mut().doc.clone();
        if let Some(d) = doc {
            if let Ok(p) = call(&d, "destroy", &[]) {
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = await_js(p).await;
                });
            }
        }
        self.0.root.remove();
    }
}

/// Zahl wie `String(n)` in JS (fuer px-Werte).
fn js_num(n: f64) -> String {
    js_sys::Number::from(n).to_string_with_radix(10).map(String::from).unwrap_or_else(|_| n.to_string())
}
