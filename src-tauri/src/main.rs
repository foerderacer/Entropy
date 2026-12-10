#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialogs;
mod display_backend;
mod fs;
mod open_with;
mod sheets;
mod updater;
mod window;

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
    // Uhr und Zeitzone fuer JETZT/HEUTE der Formel-Engine (Speichern von Tabellen, Zusatz ab 1.0.5)
    entropy_core::clock::set_host(
        || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(f64::NAN),
        |t| {
            use chrono::{Offset, TimeZone};
            chrono::Local.timestamp_millis_opt(t as i64).single().map(|d| d.offset().fix().local_minus_utc() as f64 * 1000.0).unwrap_or(0.0)
        },
    );
    let context = tauri::generate_context!();
    // Vor dem Start von GTK: Wayland oder X11 (nur AppImage unter Linux)
    let version = context.package_info().version.to_string();
    display_backend::choose(&context.config().identifier, &version);

    tauri::Builder::default()
        .manage(fs::Watchers::default())
        .manage(updater::PendingUpdate::default())
        .invoke_handler(tauri::generate_handler![
            sheets::sheet_load,
            sheets::sheet_save,
            sheets::excel_read,
            get_startup_files,
            fs::fs_read_text,
            fs::fs_write_text,
            fs::fs_read_bytes,
            fs::fs_write_bytes,
            fs::fs_read_dir,
            fs::fs_stat,
            fs::fs_exists,
            fs::fs_watch,
            fs::fs_unwatch,
            dialogs::dialog_open,
            dialogs::dialog_save,
            dialogs::dialog_ask,
            dialogs::dialog_message,
            window::window_destroy,
            updater::update_check,
            updater::update_install,
            open_with::open_default,
            open_with::list_open_with_apps,
            open_with::open_with_app,
            open_with::open_with_dialog,
            display_backend::display_backend_ready,
            display_backend::display_backend_info,
            display_backend::display_backend_set_compat
        ])
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Fenster hier erzeugen ("create": false): unter Wayland uebernimmt die
            // Titelleiste nur den Titel beim Erzeugen. Dev-Build mit Zusatz "(dev)".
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
