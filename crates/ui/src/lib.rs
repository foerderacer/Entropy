//! entropy-ui: Oberflaeche von Entropy in Rust (WASM).
//! Aufbau wie die JS-Fassung 1.0.4: Module registrieren Befehle am Bus
//! (bus.rs) und arbeiten direkt am DOM (web-sys). Fremdbibliotheken
//! (CodeMirror, KaTeX, Mermaid, pdf.js, highlight.js) nur ueber vendor.rs.
pub mod area_registry;
pub mod bus;
pub mod dom;
pub mod ipc;
pub mod main_app;
pub mod modules;
pub mod plugins;
pub mod settings;
pub mod vendor;

pub use entropy_core as core;
pub use plugins::PluginHost;

/// Start der Oberflaeche (aus crates/app).
pub fn start(host: PluginHost) {
    // Uhr und Zeitzone fuer JETZT/HEUTE der Formel-Engine (Zusatz ab 1.0.5)
    entropy_core::clock::set_host(js_sys::Date::now, |t| {
        -js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(t)).get_timezone_offset() * 60000.0
    });
    std::panic::set_hook(Box::new(|info| {
        dom::log_err(&format!("[entropy] {info}"));
    }));
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = main_app::init(host).await {
            dom::log_err(&format!("[entropy] init: {}", dom::err_text(&e)));
        }
    });
}
