//! Vorbild: src/modules/insert-helpers.js (reine Logik: Bild-/Link-Markdown)
//! Test-Vorbild: test/insert-helpers.test.js

/// `buildImageMarkdown(url, alt, width)`
pub fn build_image_markdown(url: &str, alt: &str, width: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    if !width.is_empty() {
        return format!("<img src=\"{url}\" alt=\"{alt}\" width=\"{width}\">");
    }
    format!("![{alt}]({url})")
}

/// `buildLinkMarkdown(url, text, title, newTab)`
pub fn build_link_markdown(url: &str, text: &str, title: &str, new_tab: bool) -> String {
    if url.is_empty() {
        return String::new();
    }
    let shown = if text.is_empty() { url } else { text };
    if new_tab {
        return format!("<a href=\"{url}\" target=\"_blank\">{shown}</a>");
    }
    if !title.is_empty() {
        return format!("[{shown}]({url} \"{title}\")");
    }
    format!("[{shown}]({url})")
}

/// Vorschau-Pruefung des Bild-Wizards: `/\.(png|jpe?g|gif|svg|webp|bmp)$/i`
pub fn is_image_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".bmp"].iter().any(|e| lower.ends_with(e))
}

/// Datei-Dialog-Filter "Bilder" des Bild-Wizards
pub const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "svg", "webp", "bmp"];

/// `computeRelativePath(from, to)` (im Original ungenutzt, hier der Vollstaendigkeit halber)
pub fn compute_relative_path(from: &str, to: &str) -> String {
    let from_parts: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0;
    while common < from_parts.len() && common < to_parts.len() && from_parts[common] == to_parts[common] {
        common += 1;
    }
    let ups = from_parts.len() - common;
    format!("{}{}", "../".repeat(ups), to_parts[common..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // buildImageMarkdown
    #[test]
    fn image_ohne_breite() {
        assert_eq!(build_image_markdown("bild.png", "Katze", ""), "![Katze](bild.png)");
    }
    #[test]
    fn image_breite_pixel() {
        assert_eq!(build_image_markdown("foto.jpg", "Hund", "400"), "<img src=\"foto.jpg\" alt=\"Hund\" width=\"400\">");
    }
    #[test]
    fn image_breite_prozent() {
        assert_eq!(build_image_markdown("chart.svg", "", "80%"), "<img src=\"chart.svg\" alt=\"\" width=\"80%\">");
    }
    #[test]
    fn image_leere_url() {
        assert_eq!(build_image_markdown("", "alt", ""), "");
    }
    #[test]
    fn image_alt_leer() {
        assert_eq!(build_image_markdown("x.png", "", ""), "![](x.png)");
    }
    #[test]
    fn image_url_mit_leerzeichen() {
        assert_eq!(build_image_markdown("mein bild.png", "Test", ""), "![Test](mein bild.png)");
    }

    // buildLinkMarkdown
    #[test]
    fn link_einfach() {
        assert_eq!(build_link_markdown("https://example.com", "Beispiel", "", false), "[Beispiel](https://example.com)");
    }
    #[test]
    fn link_mit_titel() {
        assert_eq!(
            build_link_markdown("https://example.com", "Beispiel", "Tooltip", false),
            "[Beispiel](https://example.com \"Tooltip\")"
        );
    }
    #[test]
    fn link_neuer_tab() {
        assert_eq!(
            build_link_markdown("https://example.com", "Beispiel", "", true),
            "<a href=\"https://example.com\" target=\"_blank\">Beispiel</a>"
        );
    }
    #[test]
    fn link_neuer_tab_ohne_titel() {
        assert_eq!(build_link_markdown("https://x.de", "X", "Titel", true), "<a href=\"https://x.de\" target=\"_blank\">X</a>");
    }
    #[test]
    fn link_leere_url() {
        assert_eq!(build_link_markdown("", "Text", "", false), "");
    }
    #[test]
    fn link_ohne_text() {
        assert_eq!(build_link_markdown("https://x.de", "", "", false), "[https://x.de](https://x.de)");
    }
    #[test]
    fn link_ohne_text_neuer_tab() {
        assert_eq!(
            build_link_markdown("https://x.de", "", "", true),
            "<a href=\"https://x.de\" target=\"_blank\">https://x.de</a>"
        );
    }

    #[test]
    fn bild_endungen() {
        assert!(is_image_url("a.PNG"));
        assert!(is_image_url("x/y.jpeg"));
        assert!(!is_image_url("a.png.txt"));
    }
    #[test]
    fn relativer_pfad() {
        assert_eq!(compute_relative_path("/a/b", "/a/c/d"), "../c/d");
    }
}
