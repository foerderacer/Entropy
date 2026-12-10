//! Vorbild: @tauri-apps/plugin-dialog (open, save, ask, message) wie in src/modules/dialogs.js benutzt.
use serde::Deserialize;
use std::path::PathBuf;
use tauri::{Manager, Window};
use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons, MessageDialogKind};

#[derive(Deserialize)]
pub struct Filter {
    name: String,
    extensions: Vec<String>,
}

fn kind_of(kind: &str) -> MessageDialogKind {
    match kind {
        "warning" => MessageDialogKind::Warning,
        "error" => MessageDialogKind::Error,
        _ => MessageDialogKind::Info,
    }
}

fn path_string(p: FilePath) -> Option<String> {
    p.simplified().into_path().ok().map(|p| p.to_string_lossy().into_owned())
}

/// Wie plugin-dialog (Desktop): Datei-/Ordnerpfad als Anfang.
fn with_default<R: tauri::Runtime>(
    mut b: tauri_plugin_dialog::FileDialogBuilder<R>,
    default_path: Option<String>,
) -> tauri_plugin_dialog::FileDialogBuilder<R> {
    if let Some(dp) = default_path {
        let p: PathBuf = PathBuf::from(dp).components().collect();
        if p.is_file() || !p.exists() {
            if let (Some(parent), Some(name)) = (p.parent(), p.file_name()) {
                if parent.components().count() > 0 {
                    b = b.set_directory(parent);
                }
                b = b.set_file_name(name.to_string_lossy());
            } else {
                b = b.set_directory(p);
            }
        } else {
            b = b.set_directory(p);
        }
    }
    b
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn dialog_open(
    window: Window,
    filters: Option<Vec<Filter>>,
    multiple: Option<bool>,
    directory: Option<bool>,
    default_path: Option<String>,
    title: Option<String>,
) -> Result<Option<Vec<String>>, String> {
    let app = window.app_handle().clone();
    let multiple = multiple.unwrap_or(false);
    let directory = directory.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let mut b = app.dialog().file();
        #[cfg(any(windows, target_os = "macos"))]
        {
            b = b.set_parent(&window);
        }
        if let Some(t) = title {
            b = b.set_title(t);
        }
        b = with_default(b, default_path);
        for f in filters.unwrap_or_default() {
            let ext: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
            b = b.add_filter(f.name, &ext);
        }
        let picked: Option<Vec<FilePath>> = match (directory, multiple) {
            (true, true) => b.blocking_pick_folders(),
            (true, false) => b.blocking_pick_folder().map(|p| vec![p]),
            (false, true) => b.blocking_pick_files(),
            (false, false) => b.blocking_pick_file().map(|p| vec![p]),
        };
        picked.map(|v| v.into_iter().filter_map(path_string).collect())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn dialog_save(
    window: Window,
    filters: Option<Vec<Filter>>,
    default_path: Option<String>,
    title: Option<String>,
) -> Result<Option<String>, String> {
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut b = app.dialog().file();
        #[cfg(desktop)]
        {
            b = b.set_parent(&window);
        }
        if let Some(t) = title {
            b = b.set_title(t);
        }
        b = with_default(b, default_path);
        for f in filters.unwrap_or_default() {
            let ext: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
            b = b.add_filter(f.name, &ext);
        }
        b.blocking_save_file().and_then(path_string)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn dialog_ask(
    window: Window,
    message: String,
    title: Option<String>,
    kind: Option<String>,
    ok_label: Option<String>,
    cancel_label: Option<String>,
) -> Result<bool, String> {
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ok = ok_label.unwrap_or_else(|| "Yes".into());
        let cancel = cancel_label.unwrap_or_else(|| "No".into());
        let mut b = app
            .dialog()
            .message(message)
            .kind(kind_of(kind.as_deref().unwrap_or("info")))
            .buttons(MessageDialogButtons::OkCancelCustom(ok, cancel));
        if let Some(t) = title {
            b = b.title(t);
        }
        #[cfg(desktop)]
        {
            b = b.parent(&window);
        }
        b.blocking_show()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn dialog_message(
    window: Window,
    message: String,
    title: Option<String>,
    kind: Option<String>,
) -> Result<(), String> {
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut b = app.dialog().message(message).kind(kind_of(kind.as_deref().unwrap_or("info")));
        if let Some(t) = title {
            b = b.title(t);
        }
        #[cfg(desktop)]
        {
            b = b.parent(&window);
        }
        b.blocking_show();
    })
    .await
    .map_err(|e| e.to_string())
}
