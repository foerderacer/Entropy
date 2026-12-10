//! Vorbild: @tauri-apps/plugin-fs (readTextFile, writeTextFile, readFile, writeFile, readDir, stat, exists, watch).
//! Eigene Befehle statt des JS-Plugins; die Oberflaeche ruft sie ueber crates/ui/src/ipc.rs.
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{Emitter, State, Window};

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub async fn fs_read_text(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(err)
}

#[tauri::command]
pub async fn fs_write_text(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(err)
}

/// Rohe Bytes als Antwort (kommt in der Oberflaeche als ArrayBuffer an).
#[tauri::command]
pub async fn fs_read_bytes(path: String) -> Result<Response, String> {
    std::fs::read(&path).map(Response::new).map_err(err)
}

/// Roher Body = Bytes, Pfad im Header "path" (URI-kodiert).
#[tauri::command]
pub async fn fs_write_bytes(request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Erwartet rohe Bytes".into());
    };
    let header = request
        .headers()
        .get("path")
        .ok_or_else(|| "Header \"path\" fehlt".to_string())?
        .to_str()
        .map_err(err)?;
    let path = percent_encoding::percent_decode_str(header).decode_utf8().map_err(err)?;
    std::fs::write(path.as_ref(), bytes).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    name: String,
    is_directory: bool,
    is_file: bool,
    is_symlink: bool,
}

/// Wie plugin-fs readDir: Typ des Eintrags ohne Symlinks aufzuloesen (is_symlink getrennt).
#[tauri::command]
pub async fn fs_read_dir(path: String) -> Result<Vec<DirEntry>, String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&path).map_err(err)? {
        let entry = entry.map_err(err)?;
        let ft = entry.file_type().map_err(err)?;
        out.push(DirEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_directory: ft.is_dir(),
            is_file: ft.is_file(),
            is_symlink: ft.is_symlink(),
        });
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    is_file: bool,
    is_directory: bool,
    size: u64,
    /// Millisekunden seit 1970
    mtime: Option<f64>,
}

/// Wie plugin-fs stat: folgt Symlinks.
#[tauri::command]
pub async fn fs_stat(path: String) -> Result<FileInfo, String> {
    let md = std::fs::metadata(&path).map_err(err)?;
    let mtime = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64() * 1000.0);
    Ok(FileInfo { is_file: md.is_file(), is_directory: md.is_dir(), size: md.len(), mtime })
}

#[tauri::command]
pub async fn fs_exists(path: String) -> Result<bool, String> {
    Ok(Path::new(&path).try_exists().unwrap_or(false))
}

// ---------- Beobachten ----------

type Debouncer = notify_debouncer_full::Debouncer<notify::RecommendedWatcher, notify_debouncer_full::RecommendedCache>;

#[derive(Default)]
pub struct Watchers {
    next: AtomicU32,
    map: Mutex<HashMap<u32, Debouncer>>,
}

/// Beobachtung; Ereignisse an das Fenster als `fs-watch-{id}` mit Payload `{ type, paths, attrs }`
/// (serde-Form von notify::Event, wie bei tauri-plugin-fs `watch` mit delayMs).
#[tauri::command]
pub fn fs_watch(
    window: Window,
    watchers: State<'_, Watchers>,
    path: String,
    recursive: bool,
    delay_ms: u64,
) -> Result<u32, String> {
    use notify::RecursiveMode;
    let id = watchers.next.fetch_add(1, Ordering::Relaxed) + 1;
    let event_name = format!("fs-watch-{id}");
    let target = window.clone();
    let mut debouncer = notify_debouncer_full::new_debouncer(
        Duration::from_millis(delay_ms),
        None,
        move |events: notify_debouncer_full::DebounceEventResult| {
            if let Ok(events) = events {
                for e in events {
                    let _ = target.emit(&event_name, e.event);
                }
            }
        },
    )
    .map_err(err)?;
    let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
    debouncer.watch(Path::new(&path), mode).map_err(err)?;
    watchers.map.lock().map_err(err)?.insert(id, debouncer);
    Ok(id)
}

#[tauri::command]
pub fn fs_unwatch(watchers: State<'_, Watchers>, id: u32) -> Result<(), String> {
    watchers.map.lock().map_err(err)?.remove(&id);
    Ok(())
}
