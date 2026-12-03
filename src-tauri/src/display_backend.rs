//! Anzeige-Weg unter Linux: Wayland oder X11.
//!
//! Das AppImage setzt im Start-Hook (linuxdeploy-plugin-gtk) `GDK_BACKEND=x11`.
//! Unter Wayland laeuft das Programm dadurch ueber XWayland und ruckelt z. B.
//! beim Ziehen des Trenners. Ablauf:
//!
//! - Wayland vorhanden und AppImage-Start: X11-Zwang aufheben und Wayland versuchen.
//! - Ergebnis pro Version in `display-backend.json` im Konfigurationsordner merken.
//! - Vor dem Versuch steht dort "testing". Meldet die Oberflaeche sich nicht als
//!   bereit (Absturz, leeres Fenster), startet das naechste Mal automatisch X11.
//! - Neue Versionsnummer: erneut pruefen.
//! - Kompatibilitaetsmodus (Einstellungen) erzwingt X11 und hat immer Vorrang.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Default, Clone)]
struct State {
    /// Version, fuer die `mode` gilt
    version: String,
    /// "testing" | "wayland" | "x11"
    mode: String,
    /// Notschalter: erzwingt X11
    #[serde(default)]
    compat: bool,
}

#[derive(Serialize, Clone)]
pub struct Info {
    /// Betrifft dieser Start die Umschaltung (Linux, AppImage, Wayland)?
    applicable: bool,
    /// Tatsaechlich genutzter Weg: "wayland" | "x11" | ""
    active: String,
    compat: bool,
}

static FILE: OnceLock<PathBuf> = OnceLock::new();
static ACTIVE: OnceLock<String> = OnceLock::new();

fn config_dir(identifier: &str) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join(identifier))
}

fn read_state() -> State {
    FILE.get()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_state(state: &State) {
    if let Some(f) = FILE.get() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(state) {
            let _ = std::fs::write(f, text);
        }
    }
}

fn wayland_available() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland")
}

/// Vor dem Start von GTK aufrufen (vor tauri::Builder).
pub fn choose(identifier: &str, version: &str) {
    if !cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_none() || !wayland_available() {
        return;
    }
    let Some(dir) = config_dir(identifier) else { return };
    let _ = FILE.set(dir.join("display-backend.json"));

    let mut state = read_state();
    let same_version = state.version == version;

    let use_wayland = if state.compat {
        false
    } else if same_version && state.mode == "wayland" {
        true
    } else if same_version && (state.mode == "testing" || state.mode == "x11") {
        // Letzter Wayland-Versuch kam nicht bis zur fertigen Oberflaeche
        state.mode = "x11".into();
        false
    } else {
        // Erster Start dieser Version: Wayland versuchen
        state.version = version.into();
        state.mode = "testing".into();
        true
    };

    if use_wayland {
        std::env::remove_var("GDK_BACKEND");
        let _ = ACTIVE.set("wayland".into());
    } else {
        std::env::set_var("GDK_BACKEND", "x11");
        let _ = ACTIVE.set("x11".into());
    }
    write_state(&state);
}

/// Die Oberflaeche meldet sich als fertig gezeichnet: Wayland-Versuch gilt als bestanden.
#[tauri::command]
pub fn display_backend_ready() {
    if FILE.get().is_none() {
        return;
    }
    let mut state = read_state();
    if state.mode == "testing" {
        state.mode = "wayland".into();
        write_state(&state);
    }
}

#[tauri::command]
pub fn display_backend_info() -> Info {
    let applicable = FILE.get().is_some();
    Info {
        applicable,
        active: ACTIVE.get().cloned().unwrap_or_default(),
        compat: applicable && read_state().compat,
    }
}

/// Notschalter setzen. Wirkt beim naechsten Start. Ausschalten fuehrt zu einer neuen Pruefung.
#[tauri::command]
pub fn display_backend_set_compat(on: bool) {
    if FILE.get().is_none() {
        return;
    }
    let mut state = read_state();
    state.compat = on;
    if !on {
        state.version.clear();
        state.mode.clear();
    }
    write_state(&state);
}
