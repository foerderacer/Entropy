//! Rust-Gegenstueck zu `@core/...` (siehe plugins.config.js, Entropy.md "Erweiterungen"):
//! Die Kern-Schnittstelle fuer Erweiterungs-Crates, gesammelt an einer Stelle.
//! Erweiterungen docken an `register_extra_group` (Menue), `register_settings_extension`
//! (Einstellungsfenster) und `register_defaults` (Standardwerte) an und nutzen den Befehls-Bus.
pub use crate::bus;
pub use crate::modules::settings_window::{
    register_settings_extension, ExtSaver, SettingsExtCtx, SettingsExtension,
};
pub use crate::modules::shortcuts::{Shortcut, SHORTCUTS};
pub use crate::modules::toolbar::{
    register_extra_group, unregister_extra_group, ExtraGroup,
};
pub use crate::settings::register_defaults;
pub use entropy_core::menus::{MenuEntry, MenuItem, PluginGroup};
