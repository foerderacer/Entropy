//! DOM-Hilfen (duenne Schicht ueber web-sys).
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, EventTarget, HtmlElement, Window};

pub fn window() -> Window {
    web_sys::window().expect("kein window")
}
pub fn document() -> Document {
    window().document().expect("kein document")
}
pub fn body() -> HtmlElement {
    document().body().expect("kein body")
}

/// `document.createElement(tag)` mit Klasse und Text (wie die `el()`-Helfer der JS-Module).
pub fn el(tag: &str, class: &str, text: Option<&str>) -> HtmlElement {
    let e: HtmlElement = document().create_element(tag).unwrap().unchecked_into();
    if !class.is_empty() {
        e.set_class_name(class);
    }
    if let Some(t) = text {
        e.set_text_content(Some(t));
    }
    e
}
pub fn div(class: &str) -> HtmlElement {
    el("div", class, None)
}
pub fn by_id(id: &str) -> Option<HtmlElement> {
    document().get_element_by_id(id).and_then(|e| e.dyn_into().ok())
}
pub fn query(root: &Element, sel: &str) -> Option<HtmlElement> {
    root.query_selector(sel).ok().flatten().and_then(|e| e.dyn_into().ok())
}
pub fn query_doc(sel: &str) -> Option<HtmlElement> {
    document().query_selector(sel).ok().flatten().and_then(|e| e.dyn_into().ok())
}
pub fn query_all(root: &Element, sel: &str) -> Vec<HtmlElement> {
    let mut out = Vec::new();
    if let Ok(list) = root.query_selector_all(sel) {
        for i in 0..list.length() {
            if let Some(n) = list.item(i) {
                if let Ok(e) = n.dyn_into::<HtmlElement>() {
                    out.push(e);
                }
            }
        }
    }
    out
}
pub fn query_all_doc(sel: &str) -> Vec<HtmlElement> {
    query_all(&document().document_element().unwrap(), sel)
}
pub fn set_style(e: &HtmlElement, prop: &str, value: &str) {
    let _ = e.style().set_property(prop, value);
}
pub fn toggle_class(e: &Element, cls: &str, on: bool) {
    let _ = e.class_list().toggle_with_force(cls, on);
}
pub fn add_class(e: &Element, cls: &str) {
    let _ = e.class_list().add_1(cls);
}
pub fn remove_class(e: &Element, cls: &str) {
    let _ = e.class_list().remove_1(cls);
}
pub fn has_class(e: &Element, cls: &str) -> bool {
    e.class_list().contains(cls)
}
pub fn set_attr(e: &Element, name: &str, value: &str) {
    let _ = e.set_attribute(name, value);
}
/// `event.target.closest(sel)` als HtmlElement.
pub fn closest(target: &JsValue, sel: &str) -> Option<HtmlElement> {
    let e: &Element = target.dyn_ref()?;
    e.closest(sel).ok().flatten().and_then(|x| x.dyn_into().ok())
}
pub fn event_target_el(ev: &Event) -> Option<Element> {
    ev.target().and_then(|t| t.dyn_into::<Element>().ok())
}

/// Ein registrierter Listener; `remove()` entfernt ihn. Ohne remove bleibt er dauerhaft
/// (die Closure wird dann bewusst "vergessen", wie ein JS-Listener ohne removeEventListener).
pub struct Listener {
    target: EventTarget,
    name: String,
    capture: bool,
    closure: Option<Closure<dyn FnMut(Event)>>,
}
impl Listener {
    pub fn remove(mut self) {
        if let Some(c) = self.closure.take() {
            let _ = self.target.remove_event_listener_with_callback_and_bool(
                &self.name,
                c.as_ref().unchecked_ref(),
                self.capture,
            );
        }
    }
    /// Listener dauerhaft behalten.
    pub fn forget(mut self) {
        if let Some(c) = self.closure.take() {
            c.forget();
        }
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        // Nicht entfernte Listener bleiben aktiv (wie in JS).
        if let Some(c) = self.closure.take() {
            c.forget();
        }
    }
}

fn add(target: &EventTarget, name: &str, capture: bool, passive: Option<bool>, f: impl FnMut(Event) + 'static) -> Listener {
    let closure = Closure::<dyn FnMut(Event)>::new(f);
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_capture(capture);
    if let Some(p) = passive {
        opts.set_passive(p);
    }
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        closure.as_ref().unchecked_ref(),
        &opts,
    );
    Listener { target: target.clone(), name: name.to_string(), capture, closure: Some(closure) }
}

/// addEventListener(name, f)
pub fn on(target: &impl AsRef<EventTarget>, name: &str, f: impl FnMut(Event) + 'static) -> Listener {
    add(target.as_ref(), name, false, None, f)
}
/// addEventListener(name, f, true)
pub fn on_capture(target: &impl AsRef<EventTarget>, name: &str, f: impl FnMut(Event) + 'static) -> Listener {
    add(target.as_ref(), name, true, None, f)
}
/// addEventListener(name, f, { passive })
pub fn on_passive(target: &impl AsRef<EventTarget>, name: &str, passive: bool, f: impl FnMut(Event) + 'static) -> Listener {
    add(target.as_ref(), name, false, Some(passive), f)
}

/// document.dispatchEvent(new CustomEvent(name, { detail }))
pub fn emit(name: &str, detail: JsValue) {
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&detail);
    if let Ok(ev) = web_sys::CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = document().dispatch_event(&ev);
    }
}
/// document.addEventListener(name, e => f(e.detail))
pub fn listen_doc(name: &str, mut f: impl FnMut(JsValue) + 'static) -> Listener {
    on(&document(), name, move |e: Event| {
        let detail = e.dyn_ref::<web_sys::CustomEvent>().map(|c| c.detail()).unwrap_or(JsValue::UNDEFINED);
        f(detail)
    })
}

/// setTimeout; liefert die Id fuer clear_timeout.
pub fn set_timeout(ms: i32, f: impl FnOnce() + 'static) -> i32 {
    let c = Closure::once_into_js(f);
    window().set_timeout_with_callback_and_timeout_and_arguments_0(c.unchecked_ref(), ms).unwrap_or(0)
}
pub fn clear_timeout(id: i32) {
    window().clear_timeout_with_handle(id);
}
/// setInterval; liefert die Id fuer clear_interval.
pub fn set_interval(ms: i32, f: impl FnMut() + 'static) -> i32 {
    let c = Closure::<dyn FnMut()>::new(f);
    let id = window().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), ms).unwrap_or(0);
    c.forget();
    id
}
pub fn clear_interval(id: i32) {
    window().clear_interval_with_handle(id);
}
pub fn request_animation_frame(f: impl FnOnce() + 'static) {
    let c = Closure::once_into_js(f);
    let _ = window().request_animation_frame(c.unchecked_ref());
}
/// Promise, die nach ms aufgeloest wird (await sleep(ms)).
pub async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}
/// Date.now()
pub fn now() -> f64 {
    js_sys::Date::now()
}

/// Gemeinsam veraenderbarer Wert (Rc<RefCell<T>>).
pub type Shared<T> = Rc<RefCell<T>>;
pub fn shared<T>(v: T) -> Shared<T> {
    Rc::new(RefCell::new(v))
}

/// Objekt-Feld lesen (Reflect.get).
pub fn get(obj: &JsValue, key: &str) -> JsValue {
    js_sys::Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}
pub fn set(obj: &JsValue, key: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(obj, &JsValue::from_str(key), value);
}
pub fn get_str(obj: &JsValue, key: &str) -> Option<String> {
    get(obj, key).as_string()
}
pub fn get_f64(obj: &JsValue, key: &str) -> Option<f64> {
    get(obj, key).as_f64()
}
/// Neues leeres JS-Objekt.
pub fn obj() -> JsValue {
    js_sys::Object::new().into()
}
/// Rust-Wert (serde) -> JsValue (Objekte als plain objects, nicht als Map).
pub fn to_js<T: serde::Serialize + ?Sized>(v: &T) -> JsValue {
    let s = serde_wasm_bindgen::Serializer::json_compatible();
    v.serialize(&s).unwrap_or(JsValue::UNDEFINED)
}
pub fn from_js<T: serde::de::DeserializeOwned>(v: &JsValue) -> Option<T> {
    serde_wasm_bindgen::from_value(v.clone()).ok()
}
/// Fehlertext eines JsValue (Error.message oder String).
pub fn err_text(e: &JsValue) -> String {
    if let Some(s) = e.as_string() {
        return s;
    }
    if let Some(m) = get(e, "message").as_string() {
        return m;
    }
    format!("{e:?}")
}
pub fn log(msg: &str) {
    web_sys::console::log_1(&JsValue::from_str(msg));
}
pub fn log_err(msg: &str) {
    web_sys::console::error_1(&JsValue::from_str(msg));
}
