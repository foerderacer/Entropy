//! Platzhalter fuer Erweiterungen: Entropy Lite (release) bringt keine mit.
//! Eine Erweiterung ist ein Crate namens `entropy-plugins`, das
//! `pub async fn init_plugins()` anbietet und die Kern-API ueber das Crate
//! `entropy-ui` (Befehls-Bus, registerExtraGroup, ...) nutzt. Siehe docs/plugins.md.

/// Interne Fassung (mit Erweiterungen) bekommt kein Auto-Update.
pub const IS_INTERN: bool = false;

pub async fn init_plugins() {}
