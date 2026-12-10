//! Anbindung von Erweiterungen (entspricht entropy:plugins / plugins.config.js / edition.js).
use futures::future::LocalBoxFuture;
use std::cell::Cell;

/// Vom App-Crate uebergeben: Erweiterungen und Fassung.
pub struct PluginHost {
    /// Interne Fassung (mit Erweiterungen): kein Auto-Update (edition.js: IS_INTERN)
    pub is_intern: bool,
    /// initPlugins() der Erweiterung
    pub init: Box<dyn FnOnce() -> LocalBoxFuture<'static, ()>>,
}

thread_local! {
    static INTERN: Cell<bool> = Cell::new(false);
}
pub(crate) fn set_intern(v: bool) {
    INTERN.with(|i| i.set(v));
}
/// edition.js: IS_INTERN
pub fn is_intern() -> bool {
    INTERN.with(|i| i.get())
}
/// edition.js: UPDATER_ACTIVE
pub fn updater_active() -> bool {
    !is_intern()
}
