//! Einstieg (entspricht src/main.js + entropy:plugins).
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    entropy_ui::start(entropy_ui::PluginHost {
        is_intern: entropy_plugins::IS_INTERN,
        init: Box::new(|| Box::pin(entropy_plugins::init_plugins())),
    });
}
