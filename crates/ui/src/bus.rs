//! Asynchroner Befehls-Bus (entspricht src/command-bus.js).
//! Befehle tragen dieselben Namen wie in der JS-Fassung ("file:save", ...).
//! Argumente und Ergebnis sind JsValue, damit die Module so lose gekoppelt
//! bleiben wie im Original.
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;
use wasm_bindgen::JsValue;

pub type Args = Vec<JsValue>;
pub type CmdResult = Result<JsValue, JsValue>;
type Handler = Rc<dyn Fn(Args) -> LocalBoxFuture<'static, CmdResult>>;

thread_local! {
    static HANDLERS: RefCell<HashMap<String, Handler>> = RefCell::new(HashMap::new());
}

/// Fuehrt einen Befehl aus. Unbekannter Befehl: Fehler "Unbekannter Befehl: <name>".
pub async fn execute(command: &str, args: Args) -> CmdResult {
    let handler = HANDLERS.with(|h| h.borrow().get(command).cloned());
    match handler {
        Some(h) => h(args).await,
        None => Err(JsValue::from_str(&format!("Unbekannter Befehl: {command}"))),
    }
}

/// Wie execute, Ergebnis wird verworfen und Fehler ignoriert (JS: `execute(...).catch(() => {})`).
pub fn fire(command: &str, args: Args) {
    let command = command.to_string();
    wasm_bindgen_futures::spawn_local(async move {
        let _ = execute(&command, args).await;
    });
}

/// Registriert einen Befehl. Doppelte Registrierung ist ein Programmierfehler (wie im Original).
pub fn register<F, Fut>(command: &str, handler: F)
where
    F: Fn(Args) -> Fut + 'static,
    Fut: Future<Output = CmdResult> + 'static,
{
    HANDLERS.with(|h| {
        let mut h = h.borrow_mut();
        if h.contains_key(command) {
            panic!("Befehl bereits registriert: {command}");
        }
        h.insert(command.to_string(), Rc::new(move |a| Box::pin(handler(a))));
    });
}

/// Bequeme Variante fuer synchrone Handler.
pub fn register_sync<F>(command: &str, handler: F)
where
    F: Fn(Args) -> CmdResult + 'static,
{
    let handler = Rc::new(handler);
    register(command, move |a| {
        let r = handler(a);
        async move { r }
    });
}

pub fn unregister(command: &str) {
    HANDLERS.with(|h| h.borrow_mut().remove(command));
}

pub fn has(command: &str) -> bool {
    HANDLERS.with(|h| h.borrow().contains_key(command))
}

pub fn list() -> Vec<String> {
    HANDLERS.with(|h| h.borrow().keys().cloned().collect())
}

/// Argumente bequem bauen: `args![path, 3, true]`
#[macro_export]
macro_rules! args {
    () => { Vec::<wasm_bindgen::JsValue>::new() };
    ($($x:expr),+ $(,)?) => { vec![$(wasm_bindgen::JsValue::from($x)),+] };
}

/// Hilfen zum Lesen von Argumenten.
pub fn arg_str(a: &Args, i: usize) -> Option<String> {
    a.get(i).and_then(|v| v.as_string())
}
pub fn arg_f64(a: &Args, i: usize) -> Option<f64> {
    a.get(i).and_then(|v| v.as_f64())
}
pub fn arg_bool(a: &Args, i: usize) -> Option<bool> {
    a.get(i).and_then(|v| v.as_bool())
}
pub fn arg(a: &Args, i: usize) -> JsValue {
    a.get(i).cloned().unwrap_or(JsValue::UNDEFINED)
}
/// Ergebnis ohne Wert.
pub fn ok() -> CmdResult {
    Ok(JsValue::UNDEFINED)
}
