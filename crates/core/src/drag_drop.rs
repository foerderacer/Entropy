//! Vorbild: src/modules/drag-drop.js (reine Teile), test/drag-drop.test.js, test/drop-insert.test.js
use crate::file_types::base_name;
use crate::image_paths::{doc_dir, is_image_path, link_target, normalize_path, relative_path};

/// Art einer abgelegten Datei: "image" | "markdown" | "excel" | None.
pub fn detect_drop_type(filename: Option<&str>) -> Option<&'static str> {
    let filename = filename.filter(|f| !f.is_empty())?;
    let lower = filename.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => Some("image"),
        "md" | "markdown" => Some("markdown"),
        "xlsx" | "xls" => Some("excel"),
        _ => None,
    }
}

fn is_http_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

/// `get_data(typ)` entspricht `dt.getData(typ)`.
pub fn extract_url_from_data_transfer(get_data: impl Fn(&str) -> String) -> Option<String> {
    let uri_list = get_data("text/uri-list");
    if !uri_list.is_empty() {
        let first = uri_list
            .split('\n')
            .map(|u| u.trim())
            .find(|u| !u.is_empty() && !u.starts_with('#') && is_http_url(u));
        if let Some(u) = first {
            return Some(u.to_string());
        }
    }
    let text = get_data("text/plain");
    if !text.is_empty() && is_http_url(text.trim()) {
        return Some(text.trim().to_string());
    }
    None
}

/// Verweis auf eine abgelegte Datei: relativ zur Markdown-Datei, ohne Speicherort absolut.
pub fn drop_reference(path: &str, doc_path: Option<&str>) -> String {
    let dir = doc_dir(doc_path.unwrap_or(""));
    if dir.is_empty() {
        link_target(&normalize_path(path))
    } else {
        link_target(&relative_path(&dir, path))
    }
}

/// `name.replace(/\.[^.]+$/, '')`
pub fn strip_extension(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i + 1 < name.len() => name[..i].to_string(),
        _ => name.to_string(),
    }
}

/// Zeilen fuer das Einfuegen mehrerer Dateien: Bilder als Bild, sonst als Link.
pub fn drop_markdown_lines(paths: &[String], doc_path: Option<&str>) -> Vec<String> {
    paths
        .iter()
        .map(|p| {
            let name = base_name(p);
            let r = drop_reference(p, doc_path);
            if is_image_path(p) {
                format!("![{}]({})", strip_extension(&name), r)
            } else {
                format!("[{}]({})", name, r)
            }
        })
        .collect()
}

/// Text der Einblendung beim Ueberfahren (`labels[type] || 'Hier ablegen'`).
pub fn drop_overlay_label(kind: Option<&str>) -> &'static str {
    match kind {
        Some("image") => "Bild einfuegen",
        Some("markdown") => "Datei in neuem Tab oeffnen",
        Some("excel") => "Excel-Datei oeffnen",
        Some("url") => "Link einfuegen",
        _ => "Hier ablegen",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_drop_type_faelle() {
        for (n, t) in [
            ("foto.png", "image"), ("bild.jpg", "image"), ("foto.JPEG", "image"), ("anim.gif", "image"),
            ("icon.svg", "image"), ("img.webp", "image"), ("dokument.md", "markdown"),
            ("notiz.markdown", "markdown"), ("tabelle.xlsx", "excel"), ("alt.xls", "excel"),
        ] {
            assert_eq!(detect_drop_type(Some(n)), Some(t), "{n}");
        }
        assert_eq!(detect_drop_type(Some("datei.pdf")), None);
        assert_eq!(detect_drop_type(Some("")), None);
        assert_eq!(detect_drop_type(None), None);
    }

    #[test]
    fn url_aus_uri_list() {
        let f = |t: &str| if t == "text/uri-list" { "https://example.com\n".to_string() } else { String::new() };
        assert_eq!(extract_url_from_data_transfer(f).as_deref(), Some("https://example.com"));
    }

    #[test]
    fn kommentarzeilen_in_uri_list_ignoriert() {
        let f = |t: &str| if t == "text/uri-list" { "# Kommentar\nhttps://real.com".to_string() } else { String::new() };
        assert_eq!(extract_url_from_data_transfer(f).as_deref(), Some("https://real.com"));
    }

    #[test]
    fn url_aus_text_plain_als_fallback() {
        let f = |t: &str| if t == "text/uri-list" { String::new() } else { "https://fallback.de".to_string() };
        assert_eq!(extract_url_from_data_transfer(f).as_deref(), Some("https://fallback.de"));
    }

    #[test]
    fn nicht_url_in_text_plain_ignoriert() {
        assert_eq!(extract_url_from_data_transfer(|_| "kein link".to_string()), None);
    }

    #[test]
    fn keine_url_gefunden() {
        assert_eq!(extract_url_from_data_transfer(|_| String::new()), None);
    }

    #[test]
    fn relativer_pfad_zur_markdown_datei() {
        assert_eq!(drop_reference("/home/a/doc/img/bild.png", Some("/home/a/doc/text.md")), "img/bild.png");
        assert_eq!(drop_reference("/home/a/andere/x.pdf", Some("/home/a/doc/text.md")), "../andere/x.pdf");
    }

    #[test]
    fn ohne_speicherort_absoluter_pfad() {
        assert_eq!(drop_reference("/home/a/bild.png", None), "/home/a/bild.png");
    }

    #[test]
    fn leerzeichen_im_pfad_kodiert() {
        assert_eq!(drop_reference("/home/a/doc/mein bild.png", Some("/home/a/doc/text.md")), "mein%20bild.png");
    }

    #[test]
    fn bilder_als_bild_andere_als_link() {
        let paths: Vec<String> = ["/d/a.png", "/d/b.pdf", "/d/c.md"].iter().map(|s| s.to_string()).collect();
        assert_eq!(drop_markdown_lines(&paths, Some("/d/text.md")), vec!["![a](a.png)", "[b.pdf](b.pdf)", "[c.md](c.md)"]);
    }

    #[test]
    fn overlay_texte() {
        assert_eq!(drop_overlay_label(Some("url")), "Link einfuegen");
        assert_eq!(drop_overlay_label(None), "Hier ablegen");
        assert_eq!(strip_extension("a.b.png"), "a.b");
        assert_eq!(strip_extension("a"), "a");
    }
}
