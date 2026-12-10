//! Vorbild: src/modules/export-html.js (reine Teile)

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `tab?.name?.replace(/\.md$/i, '') || 'Dokument'`
pub fn doc_title(tab_name: Option<&str>) -> String {
    let name = tab_name.unwrap_or("");
    let stripped = if name.len() >= 3 && name.is_char_boundary(name.len() - 3) && name[name.len() - 3..].eq_ignore_ascii_case(".md") {
        &name[..name.len() - 3]
    } else {
        name
    };
    if stripped.is_empty() { "Dokument".to_string() } else { stripped.to_string() }
}

pub fn build_html_document(title: &str, body_html: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{}</title>
<style>
body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif; max-width: 800px; margin: 0 auto; padding: 2rem; line-height: 1.6; color: #24292f; }}
h1, h2, h3, h4, h5, h6 {{ margin-top: 1.5em; margin-bottom: 0.5em; font-weight: 600; }}
h1 {{ font-size: 2em; border-bottom: 1px solid #d0d7de; padding-bottom: 0.3em; }}
h2 {{ font-size: 1.5em; border-bottom: 1px solid #d0d7de; padding-bottom: 0.3em; }}
pre {{ background: #f6f8fa; padding: 16px; border-radius: 6px; overflow-x: auto; }}
code {{ background: #f6f8fa; padding: 0.2em 0.4em; border-radius: 3px; font-size: 85%; }}
pre code {{ background: none; padding: 0; }}
blockquote {{ border-left: 4px solid #d0d7de; margin: 0; padding: 0 1em; color: #57606a; }}
table {{ border-collapse: collapse; width: 100%; margin: 1em 0; }}
th, td {{ border: 1px solid #d0d7de; padding: 8px 12px; text-align: left; }}
th {{ background: #f6f8fa; font-weight: 600; }}
img {{ max-width: 100%; }}
hr {{ border: none; border-top: 1px solid #d0d7de; margin: 2em 0; }}
input[type="checkbox"] {{ margin-right: 0.5em; }}
.footnotes {{ border-top: 1px solid #d0d7de; margin-top: 2em; padding-top: 1em; font-size: 0.9em; }}
@media (prefers-color-scheme: dark) {{
  body {{ background: #0d1117; color: #e6edf3; }}
  pre, code, th {{ background: #161b22; }}
  blockquote, hr, h1, h2, table th, table td {{ border-color: #30363d; }}
  blockquote {{ color: #8b949e; }}
}}
</style>
</head>
<body>
{}
</body>
</html>"##,
        escape_html(title),
        body_html
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // Die Tests des Originals (renderMarkdown erzeugt data-line, Checkboxen, KaTeX, hljs) pruefen den
    // Markdown-Renderer und gehoeren zu `markdown`/`renderer`. Hier: das Dokument um den Inhalt.
    #[test]
    fn dokument_um_den_inhalt() {
        let html = build_html_document("T <x>", "<h1>Test</h1>");
        assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"de\">"));
        assert!(html.contains("<title>T &lt;x&gt;</title>"));
        assert!(html.contains("<body>\n<h1>Test</h1>\n</body>"));
        assert!(html.contains("@media (prefers-color-scheme: dark) {\n  body { background: #0d1117;"));
        assert!(html.ends_with("</body>\n</html>"));
    }

    #[test]
    fn titel_aus_dateinamen() {
        assert_eq!(doc_title(Some("Notiz.MD")), "Notiz");
        assert_eq!(doc_title(Some("a.md.txt")), "a.md.txt");
        assert_eq!(doc_title(Some(".md")), "Dokument");
        assert_eq!(doc_title(None), "Dokument");
        assert_eq!(escape_html("<a href=\"x\">&"), "&lt;a href=&quot;x&quot;&gt;&amp;");
    }
}
