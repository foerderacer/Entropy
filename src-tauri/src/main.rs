#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod display_backend;
mod open_with;


/// Dateien aus der Kommandozeile als absolute Pfade. Relative Angaben werden
/// gegen das Arbeitsverzeichnis des Prozesses aufgeloest; die Oberflaeche braucht
/// den vollen Pfad, um Bilder relativ zur Markdown-Datei zu finden.
#[tauri::command]
fn get_startup_files() -> Vec<String> {
    std::env::args()
        .skip(1)
        .filter(|a| std::path::Path::new(a).is_file())
        .map(|a| {
            let path = std::path::Path::new(&a);
            // Symlinks bleiben erhalten (z. B. synchronisierte Ordner); nur absolut machen
            let abs = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir().map(|d| d.join(path)).unwrap_or_else(|_| path.to_path_buf())
            };
            let text = abs.to_string_lossy().into_owned();
            // Windows liefert "\\?\C:\..."; das Praefix stoert das Dateiplugin
            text.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(text)
        })
        .collect()
}

fn main() {
    let context = tauri::generate_context!();
    // Vor dem Start von GTK: Wayland oder X11 (nur AppImage unter Linux)
    let version = context.package_info().version.to_string();
    display_backend::choose(&context.config().identifier, &version);

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_startup_files,
            open_with::open_default,
            open_with::list_open_with_apps,
            open_with::open_with_app,
            open_with::open_with_dialog,
            display_backend::display_backend_ready,
            display_backend::display_backend_info,
            display_backend::display_backend_set_compat
        ])
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_persisted_scope::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Versionsnummer in die Fensterleiste: "Entropy Lite — 1.0.0". Der Name kommt
            // aus dem Fenstertitel der Konfiguration (release: "Entropy Lite", intern:
            // "Entropy Lite (intern)"). Dev-Build mit Zusatz "(dev)", damit er nicht mit
            // dem Stable verwechselt wird.
            // Das Fenster wird hier statt ueber die Konfiguration erzeugt ("create": false),
            // weil unter Wayland die Titelleiste nur den Titel beim Erzeugen uebernimmt.
            let version = app.package_info().version.to_string();
            let suffix = if cfg!(debug_assertions) { " (dev)" } else { "" };
            let config = app.config().app.windows[0].clone();
            let name = config.title.clone();
            tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .title(format!("{name} — {version}{suffix}"))
                .build()?;
            Ok(())
        })
        .run(context)
        .expect("Fehler beim Starten der Anwendung");
}
