//! Fenster-Befehle. Vorbild: getCurrentWindow().destroy() in src/modules/exit-guard.js.
use tauri::Window;

/// Fenster wirklich schliessen (nach der Beenden-Abfrage der Oberflaeche).
#[tauri::command]
pub async fn window_destroy(window: Window) -> Result<(), String> {
    window.destroy().map_err(|e| e.to_string())
}
