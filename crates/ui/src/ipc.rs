//! Verbindung zum Rust-Backend (Tauri). Ersetzt die JS-Plugins
//! @tauri-apps/plugin-fs, -dialog, -updater und window.__TAURI_INTERNALS__.invoke.
//! Alle Befehle sind in src-tauri/src/*.rs implementiert (gleiche Namen).
//!
//! Laeuft die Oberflaeche ohne Tauri (Browser), liefern alle Aufrufe Err
//! (wie die Browser-Stufe des Originals, die dann Hinweise zeigt oder ausweicht).
use crate::dom::{get, obj, set, to_js, from_js};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// `window.__TAURI_INTERNALS__` vorhanden? (Laufzeitpruefung wie im Original)
pub fn is_tauri() -> bool {
    let w = crate::dom::window();
    !get(&w, "__TAURI_INTERNALS__").is_undefined()
}

fn tauri_global() -> JsValue {
    get(&crate::dom::window(), "__TAURI__")
}

/// Roher Aufruf: invoke(cmd, args) -> JsValue
pub async fn invoke_raw(cmd: &str, args: JsValue) -> Result<JsValue, String> {
    if !is_tauri() {
        return Err("Nur in der Desktop-App verfuegbar".into());
    }
    let internals = get(&crate::dom::window(), "__TAURI_INTERNALS__");
    let f: js_sys::Function = get(&internals, "invoke").dyn_into().map_err(|_| "invoke fehlt".to_string())?;
    let p = f.call2(&internals, &JsValue::from_str(cmd), &args).map_err(|e| crate::dom::err_text(&e))?;
    let p: js_sys::Promise = p.dyn_into().map_err(|_| "keine Promise".to_string())?;
    JsFuture::from(p).await.map_err(|e| crate::dom::err_text(&e))
}

/// invoke mit serde-Argumenten und -Ergebnis.
pub async fn invoke<T: DeserializeOwned>(cmd: &str, args: &impl Serialize) -> Result<T, String> {
    let v = invoke_raw(cmd, to_js(args)).await?;
    if v.is_undefined() || v.is_null() {
        // fuer Option<T> und ()
        return serde_json::from_value(serde_json::Value::Null).map_err(|e| e.to_string());
    }
    serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct NoArgs {}

// ---------- Dateisystem ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PathArg<'a> {
    path: &'a str,
}

pub async fn read_text_file(path: &str) -> Result<String, String> {
    invoke("fs_read_text", &PathArg { path }).await
}
pub async fn write_text_file(path: &str, contents: &str) -> Result<(), String> {
    #[derive(Serialize)]
    struct A<'a> { path: &'a str, contents: &'a str }
    invoke("fs_write_text", &A { path, contents }).await
}
/// Datei als Bytes (Uint8Array -> Vec<u8>).
pub async fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let v = invoke_raw("fs_read_bytes", to_js(&PathArg { path })).await?;
    // Backend liefert rohe Bytes (ArrayBuffer)
    let arr = if v.is_instance_of::<js_sys::ArrayBuffer>() {
        js_sys::Uint8Array::new(&v)
    } else {
        js_sys::Uint8Array::new(&v)
    };
    Ok(arr.to_vec())
}
pub async fn write_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    let data = js_sys::Uint8Array::from(bytes);
    let headers = obj();
    set(&headers, "path", &JsValue::from_str(&js_sys::encode_uri_component(path).as_string().unwrap_or_default()));
    let opts = obj();
    set(&opts, "headers", &headers);
    if !is_tauri() {
        return Err("Nur in der Desktop-App verfuegbar".into());
    }
    let internals = get(&crate::dom::window(), "__TAURI_INTERNALS__");
    let f: js_sys::Function = get(&internals, "invoke").dyn_into().map_err(|_| "invoke fehlt".to_string())?;
    let args = js_sys::Array::of3(&JsValue::from_str("fs_write_bytes"), &data, &opts);
    let p = f.apply(&internals, &args).map_err(|e| crate::dom::err_text(&e))?;
    JsFuture::from(p.unchecked_into::<js_sys::Promise>()).await.map_err(|e| crate::dom::err_text(&e))?;
    Ok(())
}

/// Eintrag wie plugin-fs DirEntry.
#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub is_directory: bool,
    pub is_file: bool,
    pub is_symlink: bool,
}
pub async fn read_dir(path: &str) -> Result<Vec<DirEntry>, String> {
    invoke("fs_read_dir", &PathArg { path }).await
}

/// Wie plugin-fs FileInfo (Auszug). mtime in Millisekunden seit 1970 (oder None).
#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub is_file: bool,
    pub is_directory: bool,
    pub size: f64,
    pub mtime: Option<f64>,
}
pub async fn stat(path: &str) -> Result<FileInfo, String> {
    invoke("fs_stat", &PathArg { path }).await
}
pub async fn exists(path: &str) -> Result<bool, String> {
    invoke("fs_exists", &PathArg { path }).await
}

/// Beobachtung wie plugin-fs `watch(path, cb, { delayMs, recursive })`.
/// Der Callback bekommt das Ereignis als JsValue `{ type, paths, attrs }`
/// (gleiche Form wie bei plugin-fs, `type` z. B. `{ modify: {...} }` oder `{ access: {...} }`).
/// Rueckgabe: Funktion zum Beenden (unwatch).
pub async fn watch(
    path: &str,
    recursive: bool,
    delay_ms: u32,
    callback: impl FnMut(JsValue) + 'static,
) -> Result<Unwatch, String> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct A<'a> { path: &'a str, recursive: bool, delay_ms: u32 }
    let id: u32 = invoke("fs_watch", &A { path, recursive, delay_ms }).await?;
    let mut callback = callback;
    let unlisten = listen(&format!("fs-watch-{id}"), move |payload| callback(payload)).await?;
    Ok(Unwatch { id, unlisten: Some(unlisten) })
}
pub struct Unwatch {
    id: u32,
    unlisten: Option<Unlisten>,
}
impl Unwatch {
    pub fn stop(mut self) {
        if let Some(u) = self.unlisten.take() {
            u.call();
        }
        let id = self.id;
        wasm_bindgen_futures::spawn_local(async move {
            #[derive(Serialize)]
            struct A { id: u32 }
            let _: Result<(), String> = invoke("fs_unwatch", &A { id }).await;
        });
    }
}

// ---------- Ereignisse ----------

/// Rueckgabe von listen(): beim Aufruf wird die Anmeldung beendet.
pub struct Unlisten(js_sys::Function);
impl Unlisten {
    pub fn call(&self) {
        let _ = self.0.call0(&JsValue::NULL);
    }
}

/// `window.__TAURI__.event.listen(name, e => cb(e.payload))`
pub async fn listen(name: &str, callback: impl FnMut(JsValue) + 'static) -> Result<Unlisten, String> {
    let event = get(&tauri_global(), "event");
    let f: js_sys::Function = get(&event, "listen").dyn_into().map_err(|_| "event.listen fehlt".to_string())?;
    let mut callback = callback;
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| callback(get(&e, "payload")));
    let p = f.call2(&event, &JsValue::from_str(name), cb.as_ref()).map_err(|e| crate::dom::err_text(&e))?;
    cb.forget();
    let un = JsFuture::from(p.unchecked_into::<js_sys::Promise>()).await.map_err(|e| crate::dom::err_text(&e))?;
    Ok(Unlisten(un.unchecked_into()))
}

// ---------- Dialoge (wie plugin-dialog) ----------

#[derive(Serialize, Clone, Debug)]
pub struct DialogFilter {
    pub name: String,
    pub extensions: Vec<String>,
}
impl DialogFilter {
    pub fn new(name: &str, ext: &[&str]) -> Self {
        Self { name: name.into(), extensions: ext.iter().map(|s| s.to_string()).collect() }
    }
}

#[derive(Serialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OpenOptions {
    pub filters: Vec<DialogFilter>,
    pub multiple: bool,
    pub directory: bool,
    pub default_path: Option<String>,
    pub title: Option<String>,
}
/// Datei-/Ordner-Auswahl. Ohne `multiple`: hoechstens ein Pfad.
pub async fn open_dialog(opts: OpenOptions) -> Result<Vec<String>, String> {
    let v: Option<Vec<String>> = invoke("dialog_open", &opts).await?;
    Ok(v.unwrap_or_default())
}

#[derive(Serialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SaveOptions {
    pub filters: Vec<DialogFilter>,
    pub default_path: Option<String>,
    pub title: Option<String>,
}
pub async fn save_dialog(opts: SaveOptions) -> Result<Option<String>, String> {
    invoke("dialog_save", &opts).await
}

/// Ja/Nein-Frage (kind: "info" | "warning" | "error").
pub async fn ask(message: &str, title: &str, kind: &str, ok_label: &str, cancel_label: &str) -> Result<bool, String> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct A<'a> { message: &'a str, title: &'a str, kind: &'a str, ok_label: &'a str, cancel_label: &'a str }
    invoke("dialog_ask", &A { message, title, kind, ok_label, cancel_label }).await
}
pub async fn message(message: &str, title: &str, kind: &str) -> Result<(), String> {
    #[derive(Serialize)]
    struct A<'a> { message: &'a str, title: &'a str, kind: &'a str }
    invoke("dialog_message", &A { message, title, kind }).await
}

// ---------- Fenster ----------

/// Beim Start uebergebene Dateien (Kommandozeile / "Oeffnen mit").
pub async fn get_startup_files() -> Result<Vec<String>, String> {
    invoke("get_startup_files", &NoArgs {}).await
}
/// Fenster wirklich schliessen (nach der Beenden-Abfrage).
pub async fn window_destroy() -> Result<(), String> {
    invoke("window_destroy", &NoArgs {}).await
}

pub fn from_payload<T: DeserializeOwned>(v: &JsValue) -> Option<T> {
    from_js(v)
}
