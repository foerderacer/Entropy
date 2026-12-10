//! Vorbild: src/logic/image-paths.js
//! Reine Logik fuer Bildquellen im Markdown (ohne DOM, ohne Tauri).
//! Unterscheidet das Schema einer Bildquelle und loest lokale Pfade relativ zum
//! Ordner der Markdown-Datei auf. Aendert nie die Markdown-Datei selbst.
//!
//! ABWEICHUNG: `bigDataStore` (globale Map, Schluessel = Hash) ist hier ein thread-local
//! `HashMap` mit Funktionen `big_data_store_*`. Die UI laeuft in WASM einfaedig; das
//! Backend nutzt die Funktionen nicht.
//!
//! ABWEICHUNG: Fehlerfaelle, die JS als Objekt `{ error }` liefert, sind hier `Result<_, String>`
//! bzw. `ImageSource::Error { reason }`.

use crate::stats::{is_js_space, js_trim};
use std::cell::RefCell;
use std::collections::HashMap;

/// Ab dieser Laenge wird eine data:-URI nicht mehr ins HTML geschrieben.
pub const BIG_DATA_URI: usize = 2048;

/// `decodeURIComponent`: `None`, wenn die Kodierung kaputt ist (JS wirft dann einen Fehler).
fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = b.get(i + 1..i + 3)?;
            let hex = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Wie JS `safeDecode`: bei Fehler der Originaltext.
fn safe_decode(s: &str) -> String {
    decode_uri_component(s).unwrap_or_else(|| s.to_string())
}

/// `^[A-Za-z]:[\\/]`
fn is_win_drive(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Ordner einer Datei. Fuer einen Namen ohne Ordner (relativer Aufruf) `""`; leere Eingabe ebenso.
pub fn doc_dir(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    match path.rfind(['/', '\\']) {
        None => String::new(),
        Some(0) => path[..1].to_string(),
        Some(i) => path[..i].to_string(),
    }
}

pub fn is_absolute_path(p: &str) -> bool {
    p.starts_with('/') || p.starts_with("\\\\") || is_win_drive(p)
}

/// Fasst `.` und `..` zusammen; Trenner im Ergebnis ist immer `/`.
pub fn normalize_path(p: &str) -> String {
    let mut prefix = String::new();
    let mut rest = p;
    if is_win_drive(rest) {
        prefix = format!("{}/", &rest[..2]);
        rest = &rest[3..];
    } else if let Some(r) = rest.strip_prefix("\\\\") {
        prefix = "//".to_string();
        rest = r;
    } else if rest.starts_with('/') || rest.starts_with('\\') {
        prefix = "/".to_string();
    }
    let mut out: Vec<&str> = Vec::new();
    for seg in rest.split(['\\', '/']).filter(|s| !s.is_empty()) {
        if seg == "." {
            continue;
        }
        if seg == ".." {
            if out.last().is_some_and(|l| *l != "..") {
                out.pop();
            } else if prefix.is_empty() {
                out.push("..");
            }
            continue;
        }
        out.push(seg);
    }
    prefix + &out.join("/")
}

/// `file:///home/a%20b/x.png` -> `/home/a b/x.png`; `file:///C:/x.png` -> `C:/x.png`.
pub fn file_url_to_path(url: &str) -> Result<String, String> {
    // ^file:(?://([^/?#]*))?([^?#]*)   (Flag i)
    if url.get(..5).is_none_or(|s| !s.eq_ignore_ascii_case("file:")) {
        return Err("Ungueltige file-URL".to_string());
    }
    let after = &url[5..];
    let (host, raw_path) = match after.strip_prefix("//") {
        Some(r) => {
            let end = r.find(['/', '?', '#']).unwrap_or(r.len());
            (&r[..end], &r[end..])
        }
        None => ("", after),
    };
    let raw_path = raw_path.split(['?', '#']).next().unwrap_or("");
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return Err(format!("file-URL mit Rechnername \"{host}\" wird nicht unterstuetzt"));
    }
    let mut path = safe_decode(raw_path);
    if path.len() >= 4 && path.starts_with('/') && path.as_bytes()[1].is_ascii_alphabetic()
        && path.as_bytes()[2] == b':' && (path.as_bytes()[3] == b'\\' || path.as_bytes()[3] == b'/')
    {
        path.remove(0);
    }
    if path.is_empty() {
        return Err("file-URL ohne Pfad".to_string());
    }
    Ok(path)
}

/// Ergebnis von `resolve_image_src`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    /// eingebettetes Bild
    Data { uri: String },
    /// http(s)/blob, unveraendert dem Browser ueberlassen
    Remote { url: String },
    /// absoluter lokaler Pfad (Aufloesung ist schon erfolgt)
    Local { path: String },
    /// nicht aufloesbar, `reason` ist ein deutscher Text
    Error { reason: String },
}

/// Schema einer Quelle nach `^([A-Za-z][A-Za-z0-9+.-]+):` (mindestens zwei Zeichen).
fn scheme_of(s: &str) -> Option<&str> {
    let mut chars = s.char_indices();
    match chars.next() {
        Some((_, c)) if c.is_ascii_alphabetic() => {}
        _ => return None,
    }
    let mut count = 1;
    for (i, c) in chars {
        if c == ':' {
            return if count >= 2 { Some(&s[..i]) } else { None };
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return None;
        }
        count += 1;
    }
    None
}

fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

/// Wertet eine Bildquelle aus. `base_dir` ist der Ordner der Markdown-Datei (`""`, wenn unbekannt).
pub fn resolve_image_src(src: &str, base_dir: &str) -> ImageSource {
    let s = js_trim(src);
    if s.is_empty() {
        return ImageSource::Error { reason: "Leerer Bildpfad".to_string() };
    }
    if starts_with_ci(s, "data:") {
        return ImageSource::Data { uri: s.to_string() };
    }
    // ^(https?:)?//  (Flag i)
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("//") || lower.starts_with("http://") || lower.starts_with("https://") {
        let url = if s.starts_with("//") { format!("https:{s}") } else { s.to_string() };
        return ImageSource::Remote { url };
    }
    if starts_with_ci(s, "blob:") {
        return ImageSource::Remote { url: s.to_string() };
    }
    if starts_with_ci(s, "file:") {
        return match file_url_to_path(s) {
            Ok(path) => ImageSource::Local { path: normalize_path(&path) },
            Err(reason) => ImageSource::Error { reason },
        };
    }
    // Anderes Schema (mailto:, asset:, ...), Laufwerksbuchstaben ausgenommen
    if let Some(scheme) = scheme_of(s) {
        if !is_win_drive(s) {
            return ImageSource::Error {
                reason: format!("Schema \"{scheme}:\" wird fuer Bilder nicht unterstuetzt"),
            };
        }
    }
    let path = safe_decode(s);
    if is_absolute_path(&path) {
        return ImageSource::Local { path: normalize_path(&path) };
    }
    if base_dir.is_empty() {
        return ImageSource::Error {
            reason: "Relativer Pfad, aber die Datei hat noch keinen Speicherort (erst speichern oder absoluten Pfad nutzen)"
                .to_string(),
        };
    }
    let base = base_dir.trim_end_matches(['\\', '/']);
    ImageSource::Local { path: normalize_path(&format!("{base}/{path}")) }
}

/// MIME-Typ nach Dateiendung.
pub fn image_mime(path: &str) -> &'static str {
    // \.([A-Za-z0-9]+)$
    let Some(dot) = path.rfind('.') else { return "application/octet-stream" };
    let ext = &path[dot + 1..];
    if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return "application/octet-stream";
    }
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// Macht aus einer Fehlermeldung vom Dateiplugin einen kurzen deutschen Grund.
pub fn describe_load_error(msg: &str) -> String {
    let l = msg.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["no such file", "not found", "os error 2", "cannot find", "nicht gefunden"]) {
        return "Datei nicht gefunden".to_string();
    }
    if has(&["forbidden path", "scope", "not allowed", "permission", "os error 13", "denied"]) {
        return "Zugriff verweigert (Pfad liegt ausserhalb des erlaubten Bereichs oder ist nicht lesbar)".to_string();
    }
    if has(&["is a directory", "os error 21"]) {
        return "Pfad ist ein Ordner, keine Bilddatei".to_string();
    }
    if msg.is_empty() { "Unbekannter Fehler".to_string() } else { msg.to_string() }
}

// ---------- eingebettete Bilder (data:) ----------

// Schluessel-Wert-Speicher fuer grosse data:-URIs der aktuellen Vorschau (JS `bigDataStore`).
thread_local! {
    static BIG_DATA_STORE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

pub fn big_data_store_set(key: &str, uri: &str) {
    BIG_DATA_STORE.with(|m| m.borrow_mut().insert(key.to_string(), uri.to_string()));
}

pub fn big_data_store_get(key: &str) -> Option<String> {
    BIG_DATA_STORE.with(|m| m.borrow().get(key).cloned())
}

pub fn big_data_store_delete(key: &str) -> bool {
    BIG_DATA_STORE.with(|m| m.borrow_mut().remove(key).is_some())
}

pub fn big_data_store_clear() {
    BIG_DATA_STORE.with(|m| m.borrow_mut().clear());
}

pub fn big_data_store_len() -> usize {
    BIG_DATA_STORE.with(|m| m.borrow().len())
}

fn to_base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Kurzer Hash (FNV-1a ueber UTF-16-Einheiten) als Schluessel fuer den Bildcache.
pub fn hash_string(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    let mut len = 0u64;
    for unit in s.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(0x0100_0193);
        len += 1;
    }
    format!("{}-{}", to_base36(u64::from(h)), to_base36(len))
}

/// JS `(x).toFixed(1)` fuer nichtnegative Werte (Unentschieden wird aufgerundet).
fn to_fixed1(x: f64) -> String {
    let n = (x * 10.0 + 0.5).floor() as u64;
    format!("{}.{}", n / 10, n % 10)
}

/// `142 KB` aus der Laenge einer Base64-Nutzlast.
pub fn format_base64_size(base64_length: f64) -> String {
    let bytes = (base64_length * 3.0 / 4.0).floor();
    if bytes < 1024.0 {
        return format!("{bytes} B");
    }
    if bytes < 1024.0 * 1024.0 {
        return format!("{} KB", ((bytes / 1024.0) + 0.5).floor());
    }
    format!("{} MB", to_fixed1(bytes / 1024.0 / 1024.0))
}

/// Kurzform fuer den Editor: `data:image/png;base64,…(142 KB)`.
pub fn short_data_label(header: &str, payload_length: f64) -> String {
    format!("{header},…({})", format_base64_size(payload_length))
}

/// Ergebnis von `decode_data_uri`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataUri {
    pub mime: String,
    pub bytes: Vec<u8>,
}

fn b64_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some(u32::from(c - b'A')),
        b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Base64 nach Art von `atob` (WHATWG forgiving-base64, Leerraum ist schon entfernt).
// ABWEICHUNG: JS wirft bei ungueltiger Base64 einen DOMException; hier `Err` mit kurzem Text.
fn atob_bytes(s: &str) -> Result<Vec<u8>, String> {
    let mut data = s.as_bytes();
    if data.len() % 4 == 0 {
        if data.last() == Some(&b'=') {
            data = &data[..data.len() - 1];
            if data.last() == Some(&b'=') {
                data = &data[..data.len() - 1];
            }
        }
    }
    if data.len() % 4 == 1 {
        return Err("Ungueltige Base64-Daten".to_string());
    }
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &c in data {
        let v = b64_value(c).ok_or_else(|| "Ungueltige Base64-Daten".to_string())?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

/// data:-URI -> { mime, bytes } (nur Base64; sonst URL-dekodierter Text als UTF-8).
pub fn decode_data_uri(uri: &str) -> Result<DataUri, String> {
    // ^data:([^;,]*)((?:;[^;,]*)*?),   (Flag i)
    if !starts_with_ci(uri, "data:") {
        return Err("Ungueltige data-URI".to_string());
    }
    let rest = &uri[5..];
    let comma = rest.find(',').ok_or_else(|| "Ungueltige data-URI".to_string())?;
    let header = &rest[..comma];
    let body = &rest[comma + 1..];
    let (mime, params) = match header.find(';') {
        Some(i) => (&header[..i], &header[i..]),
        None => (header, ""),
    };
    let is_b64 = params.to_ascii_lowercase().contains(";base64");
    if !is_b64 {
        let text = safe_decode(body);
        let mime = if mime.is_empty() { "text/plain" } else { mime };
        return Ok(DataUri { mime: mime.to_string(), bytes: text.into_bytes() });
    }
    let clean: String = body.chars().filter(|c| !is_js_space(*c)).collect();
    let bytes = atob_bytes(&clean)?;
    let mime = if mime.is_empty() { "application/octet-stream" } else { mime };
    Ok(DataUri { mime: mime.to_string(), bytes })
}

// ---------- Pfade fuer Links und Bilder ----------

/// Zerlegt einen normalisierten Pfad in Praefix (`C:/`, `//`, `/` oder leer) und Segmente.
fn split_path(p: &str) -> (String, Vec<String>) {
    let n = normalize_path(p);
    let (prefix, rest) = if is_win_drive(&n) {
        (n[..3].to_string(), n[3..].to_string())
    } else if let Some(r) = n.strip_prefix("//") {
        ("//".to_string(), r.to_string())
    } else if let Some(r) = n.strip_prefix('/') {
        ("/".to_string(), r.to_string())
    } else {
        (String::new(), n.clone())
    };
    let segs = if rest.is_empty() { Vec::new() } else { rest.split('/').map(str::to_string).collect() };
    (prefix, segs)
}

/// Relativer Pfad von einem Ordner zu einer Datei. Auf anderem Laufwerk: der absolute Pfad.
pub fn relative_path(from_dir: &str, to_path: &str) -> String {
    let (fp, from) = split_path(from_dir);
    let (tp, to) = split_path(to_path);
    if fp.to_ascii_lowercase() != tp.to_ascii_lowercase() {
        return normalize_path(to_path);
    }
    let mut i = 0;
    while i < from.len() && i + 1 < to.len() && from[i] == to[i] {
        i += 1;
    }
    let ups = from.len() - i;
    format!("{}{}", "../".repeat(ups), to[i..].join("/"))
}

/// Zeichen, die ein Markdown-Link-Ziel stoeren, kodieren (Leerzeichen, Klammern, spitze Klammern).
pub fn link_target(path: &str) -> String {
    path.chars()
        .map(|c| match c {
            ' ' | '(' | ')' | '<' | '>' => format!("%{:02X}", c as u32),
            _ => c.to_string(),
        })
        .collect()
}

/// Endung einer Bilddatei, die Entropy einfuegen kann.
pub fn is_image_path(path: &str) -> bool {
    match path.rfind('.') {
        Some(dot) => matches!(
            path[dot + 1..].to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "bmp" | "avif"
        ),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "/home/u/Nextcloud/auswertung";

    fn local(p: &str) -> ImageSource {
        ImageSource::Local { path: p.to_string() }
    }

    fn reason(s: &ImageSource) -> &str {
        match s {
            ImageSource::Error { reason } => reason,
            other => panic!("kein Fehler: {other:?}"),
        }
    }

    fn local_path(s: &ImageSource) -> &str {
        match s {
            ImageSource::Local { path } => path,
            other => panic!("kein lokaler Pfad: {other:?}"),
        }
    }

    // ---- image-paths.test.js ----

    #[test]
    fn doc_dir_liefert_den_ordner_der_datei() {
        assert_eq!(doc_dir("/home/u/a/b.md"), "/home/u/a");
        assert_eq!(doc_dir("C:\\Docs\\b.md"), "C:\\Docs");
    }

    #[test]
    fn doc_dir_relativer_name_ohne_ordner_ergibt_leer() {
        assert_eq!(doc_dir("b.md"), "");
        assert_eq!(doc_dir(""), "");
    }

    #[test]
    fn doc_dir_datei_direkt_unter_der_wurzel() {
        assert_eq!(doc_dir("/b.md"), "/");
    }

    #[test]
    fn normalize_loest_punkt_und_doppelpunkt_auf() {
        assert_eq!(normalize_path("/a/b/./c/../d.png"), "/a/b/d.png");
    }

    #[test]
    fn normalize_geht_nie_ueber_die_wurzel_hinaus() {
        assert_eq!(normalize_path("/a/../../x.png"), "/x.png");
    }

    #[test]
    fn normalize_windows_laufwerk() {
        assert_eq!(normalize_path("C:\\a\\..\\b\\c.png"), "C:/b/c.png");
    }

    #[test]
    fn resolve_relativ_ohne_punkt_schrägstrich() {
        assert_eq!(resolve_image_src("Abb2_3d_empfohlen.png", BASE), local(&format!("{BASE}/Abb2_3d_empfohlen.png")));
    }

    #[test]
    fn resolve_relativ_mit_punkt_schraegstrich() {
        assert_eq!(resolve_image_src("./test.png", BASE), local(&format!("{BASE}/test.png")));
    }

    #[test]
    fn resolve_relativ_mit_zwei_punkten() {
        assert_eq!(resolve_image_src("../bilder/x.png", BASE), local("/home/u/Nextcloud/bilder/x.png"));
    }

    #[test]
    fn resolve_relativ_in_unterordner() {
        assert_eq!(local_path(&resolve_image_src("img/a/x.png", BASE)), format!("{BASE}/img/a/x.png"));
    }

    #[test]
    fn resolve_url_kodierte_leerzeichen_und_umlaute() {
        assert_eq!(local_path(&resolve_image_src("mein%20Bild.png", BASE)), format!("{BASE}/mein Bild.png"));
        assert_eq!(local_path(&resolve_image_src("%C3%9Cbung.png", BASE)), format!("{BASE}/Übung.png"));
    }

    #[test]
    fn resolve_kaputte_prozent_kodierung_bleibt_erhalten() {
        assert_eq!(local_path(&resolve_image_src("50%.png", BASE)), format!("{BASE}/50%.png"));
    }

    #[test]
    fn resolve_absoluter_pfad() {
        assert_eq!(resolve_image_src("/home/u/x/y.png", BASE), local("/home/u/x/y.png"));
    }

    #[test]
    fn resolve_absoluter_windows_pfad() {
        assert_eq!(local_path(&resolve_image_src("C:\\Bilder\\y.png", "D:\\x")), "C:/Bilder/y.png");
    }

    #[test]
    fn resolve_file_url() {
        assert_eq!(resolve_image_src("file:///home/u/x/y.png", BASE), local("/home/u/x/y.png"));
    }

    #[test]
    fn resolve_file_url_mit_leerzeichen() {
        assert_eq!(local_path(&resolve_image_src("file:///home/u/my%20dir/y.png", BASE)), "/home/u/my dir/y.png");
    }

    #[test]
    fn resolve_file_url_windows() {
        assert_eq!(local_path(&resolve_image_src("file:///C:/Bilder/y.png", BASE)), "C:/Bilder/y.png");
    }

    #[test]
    fn resolve_file_localhost_wird_akzeptiert_fremder_rechner_nicht() {
        assert_eq!(local_path(&resolve_image_src("file://localhost/a/b.png", BASE)), "/a/b.png");
        assert!(matches!(resolve_image_src("file://server/a/b.png", BASE), ImageSource::Error { .. }));
    }

    #[test]
    fn resolve_data_uri() {
        assert!(matches!(resolve_image_src("data:image/png;base64,AAAA", BASE), ImageSource::Data { .. }));
    }

    #[test]
    fn resolve_http_und_https_bleiben_sache_des_browsers() {
        assert_eq!(
            resolve_image_src("https://x.de/a.png", BASE),
            ImageSource::Remote { url: "https://x.de/a.png".into() }
        );
        assert!(matches!(resolve_image_src("http://x.de/a.png", BASE), ImageSource::Remote { .. }));
    }

    #[test]
    fn resolve_relativ_ohne_speicherort_ist_fehler_mit_grund() {
        let r = resolve_image_src("test.png", "");
        assert!(reason(&r).contains("Speicherort"));
    }

    #[test]
    fn resolve_absolut_geht_auch_ohne_speicherort() {
        assert!(matches!(resolve_image_src("/a/b.png", ""), ImageSource::Local { .. }));
    }

    #[test]
    fn resolve_unbekanntes_schema() {
        let r = resolve_image_src("ftp://x/a.png", BASE);
        assert!(reason(&r).contains("ftp"));
    }

    #[test]
    fn resolve_leere_quelle() {
        assert!(matches!(resolve_image_src("  ", BASE), ImageSource::Error { .. }));
    }

    #[test]
    fn file_url_to_path_schneidet_query_und_fragment_ab() {
        assert_eq!(file_url_to_path("file:///a/b.png?x=1#y"), Ok("/a/b.png".to_string()));
    }

    #[test]
    fn describe_load_error_fehlende_datei() {
        assert_eq!(describe_load_error("No such file or directory (os error 2)"), "Datei nicht gefunden");
    }

    #[test]
    fn describe_load_error_zugriff_ausserhalb_des_bereichs() {
        assert!(describe_load_error("forbidden path: /etc/x, maybe it is not allowed on the scope")
            .starts_with("Zugriff verweigert"));
    }

    #[test]
    fn describe_load_error_sonst_der_originaltext() {
        assert_eq!(describe_load_error("Kaputt"), "Kaputt");
    }

    #[test]
    fn data_uri_dekodiert_base64() {
        let d = decode_data_uri("data:image/png;base64,iVBORw0=").unwrap();
        assert_eq!(d.mime, "image/png");
        assert_eq!(d.bytes, vec![0x89, 0x50, 0x4e, 0x47, 0x0d]);
    }

    #[test]
    fn groessenangabe() {
        assert_eq!(format_base64_size(4.0), "3 B");
        assert_eq!(format_base64_size(192000.0), "141 KB");
        assert_eq!(short_data_label("data:image/png;base64", 192000.0), "data:image/png;base64,…(141 KB)");
    }

    #[test]
    fn mime_nach_endung() {
        assert_eq!(image_mime("/a/B.PNG"), "image/png");
        assert_eq!(image_mime("/a/x.svg"), "image/svg+xml");
        assert_eq!(image_mime("/a/x"), "application/octet-stream");
    }

    // ---- image-paths-relative.test.js ----

    #[test]
    fn relative_datei_im_selben_ordner() {
        assert_eq!(relative_path("/home/a/doc", "/home/a/doc/bild.png"), "bild.png");
    }

    #[test]
    fn relative_datei_in_einem_unterordner() {
        assert_eq!(relative_path("/home/a/doc", "/home/a/doc/img/bild.png"), "img/bild.png");
    }

    #[test]
    fn relative_datei_in_einem_nachbarordner() {
        assert_eq!(relative_path("/home/a/doc", "/home/a/andere/x.pdf"), "../andere/x.pdf");
    }

    #[test]
    fn relative_weiter_oben() {
        assert_eq!(relative_path("/home/a/doc/sub", "/home/x.md"), "../../../x.md");
    }

    #[test]
    fn relative_windows_pfade_mit_laufwerk() {
        assert_eq!(relative_path("C:\\Users\\a\\doc", "C:\\Users\\a\\bild.png"), "../bild.png");
    }

    #[test]
    fn relative_anderes_laufwerk_absoluter_pfad() {
        assert_eq!(relative_path("C:\\doc", "D:\\bild.png"), "D:/bild.png");
    }

    #[test]
    fn relative_datei_mit_dem_namen_des_eigenen_ordners_liegt_eine_ebene_hoeher() {
        assert_eq!(relative_path("/a/b", "/a/b"), "../b");
    }

    #[test]
    fn link_target_kodiert_leerzeichen_und_klammern() {
        assert_eq!(link_target("mein bild (1).png"), "mein%20bild%20%281%29.png");
    }

    #[test]
    fn link_target_laesst_umlaute_und_schraegstriche_in_ruhe() {
        assert_eq!(link_target("../Bilder/Übersicht.png"), "../Bilder/Übersicht.png");
    }

    #[test]
    fn is_image_path_erkennt_bilder() {
        assert!(is_image_path("/a/x.PNG"));
        assert!(is_image_path("/a/x.svg"));
        assert!(!is_image_path("/a/x.pdf"));
        assert!(!is_image_path("/a/png"));
    }
}
