//! Vorbild: src/modules/local-images.js
//! Laedt Bilder der Vorschau, die der WebView nicht selbst aufloesen kann:
//! relative Pfade (zum Ordner der Markdown-Datei), absolute Pfade, file:-URLs
//! und grosse eingebettete data:-Bilder. Gelesen wird nur; die Markdown-Datei
//! wird nie veraendert.
//!
//! Das Bild wird ueber das Dateiplugin gelesen und als Blob-URL angezeigt. Das
//! braucht weder das Asset-Protokoll noch eine Lockerung der Sicherheitsregeln;
//! es gilt derselbe Dateizugriffsbereich wie fuer das Oeffnen von Dateien.

use crate::{dom, ipc};
use entropy_core::image_paths::{
    big_data_store_get, decode_data_uri, describe_load_error, image_mime, resolve_image_src, ImageSource,
};
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlElement, HtmlImageElement};

const MAX_CACHE: usize = 80;
const REVALIDATE_MS: f64 = 3000.0;
const FAIL_MS: f64 = 1500.0;

#[derive(Clone)]
struct Entry {
    url: String,
    stamp: Option<String>,
    checked_at: f64,
}

thread_local! {
    /// key -> Entry, aelteste vorn
    static CACHE: RefCell<Vec<(String, Entry)>> = const { RefCell::new(Vec::new()) };
    /// key -> Promise<url>
    static INFLIGHT: RefCell<HashMap<String, js_sys::Promise>> = RefCell::new(HashMap::new());
    /// key -> (reason, at)
    static FAILURES: RefCell<HashMap<String, (String, f64)>> = RefCell::new(HashMap::new());
}

fn revoke(url: &str) {
    let _ = web_sys::Url::revoke_object_url(url);
}

fn remember(key: &str, entry: Entry) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(pos) = c.iter().position(|(k, _)| k == key) {
            let (_, old) = c.remove(pos);
            if old.url != entry.url {
                revoke(&old.url);
            }
        }
        c.push((key.to_string(), entry));
        while c.len() > MAX_CACHE {
            let (_, old) = c.remove(0);
            revoke(&old.url);
        }
    });
}

fn cache_get(key: &str) -> Option<Entry> {
    CACHE.with(|c| c.borrow().iter().find(|(k, _)| k == key).map(|(_, e)| e.clone()))
}

/// JS-Zahl als Text (ganze Zahlen ohne Nachkommastellen)
fn js_num(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e21 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

async fn stat_stamp(path: &str) -> Option<String> {
    let s = ipc::stat(path).await.ok()?;
    let mtime = s.mtime.filter(|m| *m != 0.0).unwrap_or(0.0);
    Some(format!("{}:{}", js_num(mtime), js_num(s.size)))
}

fn blob_url(bytes: &[u8], mime: &str) -> Result<String, String> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(|e| dom::err_text(&e))?;
    web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| dom::err_text(&e))
}

async fn load_file(path: String) -> Result<Entry, String> {
    if !ipc::is_tauri() {
        return Err("Lokale Bilder gibt es nur in der Desktop-App".into());
    }
    let bytes = ipc::read_file(&path).await?;
    let url = blob_url(&bytes, image_mime(&path))?;
    Ok(Entry { url, stamp: stat_stamp(&path).await, checked_at: dom::now() })
}

fn load_data(uri: &str) -> Result<Entry, String> {
    let d = decode_data_uri(uri)?;
    Ok(Entry { url: blob_url(&d.bytes, &d.mime)?, stamp: None, checked_at: dom::now() })
}

type Loader = Box<dyn FnOnce() -> LocalBoxFuture<'static, Result<Entry, String>>>;

/// Laedt einmal je Schluessel (gleichzeitige Anfragen teilen sich das Ergebnis); liefert die URL.
async fn load(key: &str, loader: Loader) -> Result<String, String> {
    let existing = INFLIGHT.with(|m| m.borrow().get(key).cloned());
    let p = match existing {
        Some(p) => p,
        None => {
            let k = key.to_string();
            let p = wasm_bindgen_futures::future_to_promise(async move {
                let r = loader().await;
                INFLIGHT.with(|m| m.borrow_mut().remove(&k));
                match r {
                    Ok(entry) => {
                        let url = entry.url.clone();
                        remember(&k, entry);
                        FAILURES.with(|f| f.borrow_mut().remove(&k));
                        Ok(JsValue::from_str(&url))
                    }
                    Err(e) => {
                        FAILURES.with(|f| f.borrow_mut().insert(k.clone(), (describe_load_error(&e), dom::now())));
                        Err(JsValue::from_str(&e))
                    }
                }
            });
            INFLIGHT.with(|m| m.borrow_mut().insert(key.to_string(), p.clone()));
            p
        }
    };
    match JsFuture::from(p).await {
        Ok(v) => Ok(v.as_string().unwrap_or_default()),
        Err(e) => Err(dom::err_text(&e)),
    }
}

fn show_error(img: &HtmlImageElement, path: &str, reason: &str, original: &str) {
    let bx = dom::el("span", "img-error", None);
    bx.set_title(reason);
    let alt = img.alt();
    let head_text = if alt.is_empty() { "Bild nicht geladen".to_string() } else { format!("Bild nicht geladen: {alt}") };
    let head = dom::el("strong", "", Some(&head_text));
    let where_text = if !path.is_empty() { path } else { original };
    let where_ = dom::el("code", "", Some(where_text));
    let why = dom::el("span", "", Some(reason));
    let _ = bx.append_with_node_3(&head, &where_, &why);
    for a in ["data-line-start", "data-line-end"] {
        if let Some(v) = img.get_attribute(a) {
            dom::set_attr(&bx, a, &v);
        }
    }
    let _ = img.replace_with_with_node_1(&bx);
}

fn set_src(img: &HtmlImageElement, url: &str) {
    img.set_src(url);
    let _ = img.remove_attribute("data-entropy-pending");
}

/// Setzt fuer alle Platzhalter-Bilder im Container die Quelle.
/// Bereits geladene Bilder sind sofort da (kein Flackern bei jedem Tastendruck).
pub fn apply_local_images(container: &HtmlElement, base_dir: &str) {
    for el in dom::query_all(container, "img[data-entropy-src], img[data-entropy-data]") {
        let Ok(img) = el.dyn_into::<HtmlImageElement>() else { continue };
        if let Some(big_id) = img.get_attribute("data-entropy-data").filter(|s| !s.is_empty()) {
            let uri = big_data_store_get(&big_id);
            let available = uri.is_some();
            let loader: Loader = Box::new(move || {
                Box::pin(async move { load_data(&uri.unwrap_or_default()) }) as LocalBoxFuture<'static, _>
            });
            handle(img, format!("data:{big_id}"), loader, None, available, container.clone());
            continue;
        }
        let original = img.get_attribute("data-entropy-src").unwrap_or_default();
        match resolve_image_src(&original, base_dir) {
            ImageSource::Error { reason } => show_error(&img, &original, &reason, &original),
            ImageSource::Data { uri } => match load_data(&uri) {
                Ok(e) => set_src(&img, &e.url),
                Err(e) => show_error(&img, "", &describe_load_error(&e), "data-URI"),
            },
            ImageSource::Remote { url } => set_src(&img, &url),
            ImageSource::Local { path } => {
                dom::set_attr(&img, "data-entropy-path", &path);
                let p = path.clone();
                let loader: Loader = Box::new(move || Box::pin(load_file(p)) as LocalBoxFuture<'static, _>);
                handle(img, format!("file:{path}"), loader, Some(path), true, container.clone());
            }
        }
    }
}

fn handle(img: HtmlImageElement, key: String, loader: Loader, path: Option<String>, available: bool, container: HtmlElement) {
    if !available {
        show_error(&img, "", "Bilddaten nicht mehr vorhanden", "data-URI");
        return;
    }
    if let Some(hit) = cache_get(&key) {
        set_src(&img, &hit.url);
        if let Some(path) = path {
            if dom::now() - hit.checked_at > REVALIDATE_MS {
                wasm_bindgen_futures::spawn_local(revalidate(key, path, container));
            }
        }
        return;
    }
    let path_s = path.unwrap_or_default();
    let failed = FAILURES.with(|f| f.borrow().get(&key).cloned());
    if let Some((reason, at)) = failed {
        if dom::now() - at < FAIL_MS {
            show_error(&img, &path_s, &reason, "");
            return;
        }
    }
    wasm_bindgen_futures::spawn_local(async move {
        match load(&key, loader).await {
            Ok(url) => {
                if img.is_connected() {
                    set_src(&img, &url);
                }
            }
            Err(e) => {
                if img.is_connected() {
                    show_error(&img, &path_s, &describe_load_error(&e), "");
                }
            }
        }
    });
}

/// Hat sich die Datei auf der Platte geaendert (z. B. neue Abbildung aus Python),
/// wird das Bild im Hintergrund neu gelesen.
async fn revalidate(key: String, path: String, container: HtmlElement) {
    let old_stamp = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.iter_mut().find(|(k, _)| *k == key).map(|(_, e)| {
            e.checked_at = dom::now();
            e.stamp.clone()
        })
    });
    let Some(old_stamp) = old_stamp else { return };
    let stamp = stat_stamp(&path).await;
    if stamp.is_none() || stamp == old_stamp {
        return;
    }
    if let Ok(entry) = load_file(path.clone()).await {
        let url = entry.url.clone();
        remember(&key, entry);
        for el in dom::query_all(&container, "img[data-entropy-path]") {
            if el.get_attribute("data-entropy-path").as_deref() == Some(path.as_str()) {
                if let Some(img) = el.dyn_ref::<HtmlImageElement>() {
                    img.set_src(&url);
                }
            }
        }
    }
    // sonst: altes Bild bleibt stehen
}
