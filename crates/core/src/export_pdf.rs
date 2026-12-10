//! Vorbild: src/modules/export-pdf.js (reine Teile), test/export-pdf.test.js, test/export-pdf-inpage.test.js
//!
//! ABWEICHUNG: Die CSS-Dateien (KaTeX, highlight.js) werden nicht per `?inline` eingebunden, sondern von der
//! Oberflaeche per fetch geladen (vendor/katex.min.css, vendor/hljs-github.min.css) und hier als Parameter uebergeben.
use crate::export_html::escape_html;

const BOX_CSS: &str = r##"*, *::before, *::after { box-sizing: border-box; }"##;

const PAGE_CSS: &str = r##"/* Seitenformat */
@page {
  size: A4;
  margin: 0;
}

/* Seitenzahlen über CSS-Paged-Media (Firefox und headless Chrome) */
@page {
  @bottom-right {
    content: counter(page) " / " counter(pages);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 9pt;
    color: #666;
  }
  @top-right {
    content: string(doc-title);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 9pt;
    color: #666;
  }
}"##;

const BASE_CSS: &str = r##"html, body {
  margin: 0;
  padding: 0;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
  font-size: 11pt;
  color: #24292f;
  background: #fff;
}"##;

const TYPO_CSS: &str = r##"/* Kopfzeile — position:fixed wiederholt sich auf jeder Druckseite */
.print-header {
  position: fixed;
  top: 0; left: 0; right: 0;
  height: 1.4cm;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0 2.5cm;
  border-bottom: 1px solid #d0d7de;
  font-size: 9pt;
  color: #666;
  background: #fff;
  string-set: doc-title content();
}

/* Fußzeile */
.print-footer {
  position: fixed;
  bottom: 0; left: 0; right: 0;
  height: 1.4cm;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0 2.5cm;
  border-top: 1px solid #d0d7de;
  font-size: 9pt;
  color: #666;
  background: #fff;
}

/* Inhalt: Rand für Kopf- und Fusszeile */
.print-content {
  margin: 1.6cm 2.5cm 1.6cm 2.5cm;
  padding-top: 0.4cm;
  padding-bottom: 0.4cm;
}

/* Typografie */
h1, h2, h3, h4, h5, h6 {
  margin-top: 1.2em;
  margin-bottom: 0.4em;
  font-weight: 600;
  page-break-after: avoid;
}
h1 { font-size: 20pt; border-bottom: 1px solid #d0d7de; padding-bottom: 0.2em; }
h2 { font-size: 15pt; border-bottom: 1px solid #d0d7de; padding-bottom: 0.2em; }
h3 { font-size: 13pt; }
h4, h5, h6 { font-size: 11pt; }
p { margin: 0.3em 0 0.7em; line-height: 1.65; }
ul, ol { padding-left: 2em; margin: 0.3em 0; }
li { margin: 0.15em 0; line-height: 1.5; }

pre {
  background: #f6f8fa;
  padding: 10px 14px;
  border-radius: 4px;
  white-space: pre-wrap;
  word-break: break-all;
  page-break-inside: avoid;
  font-size: 9pt;
  line-height: 1.4;
}
code {
  background: #f6f8fa;
  padding: 0.1em 0.3em;
  border-radius: 2px;
  font-size: 9pt;
}
pre code { background: none; padding: 0; }

blockquote {
  border-left: 3px solid #d0d7de;
  margin: 0.5em 0;
  padding: 0.3em 1em;
  color: #57606a;
}
table {
  border-collapse: collapse;
  width: 100%;
  margin: 0.7em 0;
  page-break-inside: avoid;
  font-size: 10pt;
}
th, td {
  border: 1px solid #d0d7de;
  padding: 5px 10px;
  text-align: left;
}
th { background: #f6f8fa; font-weight: 600; }
img { max-width: 100%; page-break-inside: avoid; }
hr { border: none; border-top: 1px solid #d0d7de; margin: 1.2em 0; }
a { color: #0969da; }
input[type="checkbox"] { margin-right: 0.35em; }

.footnotes {
  border-top: 1px solid #d0d7de;
  margin-top: 1.5em;
  padding-top: 0.7em;
  font-size: 9pt;
}

/* Inhaltsverzeichnis */
.toc {
  margin-bottom: 1.5em;
  padding: 0.8em 1.2em;
  border: 1px solid #d0d7de;
  border-radius: 4px;
  page-break-inside: avoid;
  background: #fafafa;
}
.toc-title {
  margin: 0 0 0.6em;
  font-size: 12pt;
  font-weight: 600;
}
.toc-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.toc-item {
  margin: 0.2em 0;
}
.toc-item a {
  color: #24292f;
  text-decoration: none;
  font-size: 10pt;
}
.toc-separator {
  margin-bottom: 1.5em;
}

/* Mermaid-SVG */
.mermaid svg { max-width: 100%; height: auto; }

/* KaTeX-Anzeige */
.katex-display { margin: 0.8em 0; overflow-x: auto; }"##;

const SCREEN_CSS: &str = r##"@media screen {
  body {
    max-width: 800px;
    margin: 0 auto;
    padding: 2rem;
  }
  .print-header, .print-footer { display: none; }
  .print-content { margin: 0; padding: 0; }
}"##;

/// Setzt ein Stylesheet aus flachen Regeln auf einen Bereich ein: jeder Selektor bekommt
/// das Praefix scope. Kommentare werden entfernt. (Nur fuer einfache Regeln ohne @-Bloecke.)
/// Entspricht `css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|\})\s*([^{}@]+)\{/g, ...)`.
pub fn scope_css(css: &str, scope: &str) -> String {
    // Kommentare entfernen
    let mut clean = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        match rest[i + 2..].find("*/") {
            Some(j) => {
                clean.push_str(&rest[..i]);
                rest = &rest[i + 2 + j + 2..];
            }
            None => break,
        }
    }
    clean.push_str(rest);

    let bytes = clean.as_bytes();
    let mut out = String::with_capacity(clean.len() + 64);
    let mut copied = 0usize; // bis hierhin ist clean nach out uebernommen
    let mut pos = 0usize; // Suchposition fuer das naechste "}"
    let mut first = true;
    loop {
        // Kandidat: Anfang (nur einmal) oder naechstes '}'
        let (cand, brace) = if first {
            first = false;
            (0usize, "")
        } else {
            match clean[pos..].find('}') {
                Some(i) => (pos + i, "}"),
                None => break,
            }
        };
        let mut j = cand + brace.len();
        let ws_start = j;
        while j < bytes.len() && clean[j..].chars().next().map_or(false, |c| c.is_whitespace()) {
            j += clean[j..].chars().next().unwrap().len_utf8();
        }
        let is_sel = |k: usize| k < bytes.len() && !matches!(bytes[k], b'{' | b'}' | b'@');
        let (sel_start, matched);
        if is_sel(j) {
            sel_start = j;
            let mut k = j;
            while is_sel(k) {
                k += 1;
            }
            matched = if k < bytes.len() && bytes[k] == b'{' { Some(k) } else { None };
        } else if j > ws_start && j < bytes.len() && bytes[j] == b'{' {
            // Rueckverfolgung: ein Leerzeichen bleibt fuer den Selektor
            let last = clean[ws_start..j].chars().last().unwrap().len_utf8();
            sel_start = j - last;
            matched = Some(j);
        } else {
            sel_start = j;
            matched = None;
        }
        match matched {
            Some(k) => {
                let selectors = &clean[sel_start..k];
                let list = selectors.split(',').map(|s| format!("{} {}", scope, s.trim())).collect::<Vec<_>>().join(", ");
                out.push_str(&clean[copied..cand]);
                out.push_str(brace);
                out.push('\n');
                out.push_str(&list);
                out.push_str(" {");
                copied = k + 1;
                pos = k + 1;
                if brace.is_empty() {
                    // naechster Kandidat: erstes '}' nach dem Treffer
                }
            }
            None => {
                if cand >= clean.len() {
                    break;
                }
                pos = cand + brace.len().max(1);
                if brace.is_empty() {
                    pos = 0;
                }
            }
        }
    }
    out.push_str(&clean[copied..]);
    out
}

/// Gestaltung fuer den Druck im selben Fenster: Auf dem Bildschirm bleibt der Druckbereich
/// unsichtbar; beim Drucken wird die Oberflaeche ausgeblendet und nur er gezeigt.
/// `hljs_css`: Inhalt von vendor/hljs-github.min.css.
pub fn build_in_page_css(hljs_css: &str) -> String {
    format!(
        r##"
@page {{ size: A4; margin: 0; }}
#print-root {{ display: none; }}
@media print {{
  html, body {{ display: block !important; height: auto !important; overflow: visible !important;
    margin: 0 !important; padding: 0 !important; background: #fff !important; }}
  body > *:not(#print-root) {{ display: none !important; }}
  #print-root {{ display: block !important; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 11pt; color: #24292f; background: #fff; }}
{}
{}
{}
}}
"##,
        hljs_css,
        scope_css(BOX_CSS, "#print-root"),
        scope_css(TYPO_CSS, "#print-root")
    )
}

/// `h.title.toLowerCase().replace(/\s+/g,'-').replace(/[^a-z0-9\-äöüß]/g,'').replace(/^-+|-+$/g,'')`
pub fn title_to_anchor(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut dashed = String::new();
    let mut in_ws = false;
    for c in lower.chars() {
        if c.is_whitespace() {
            if !in_ws {
                dashed.push('-');
            }
            in_ws = true;
        } else {
            in_ws = false;
            dashed.push(c);
        }
    }
    let filtered: String = dashed
        .chars()
        .filter(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | 'ä' | 'ö' | 'ü' | 'ß'))
        .collect();
    filtered.trim_matches('-').to_string()
}

/// Inhaltsverzeichnis. `headings`: (Ebene, Titel) in Dokumentreihenfolge (aus `headings::extract_headings`).
pub fn build_toc_html(headings: &[(u32, String)]) -> String {
    if headings.is_empty() {
        return String::new();
    }
    let mut html = String::from("<nav class=\"toc\" aria-label=\"Inhaltsverzeichnis\">\n");
    html.push_str("<p class=\"toc-title\">Inhaltsverzeichnis</p>\n<ul class=\"toc-list\">\n");
    for (level, title) in headings {
        let indent = level.saturating_sub(1) as f64;
        let anchor = title_to_anchor(title);
        html.push_str(&format!(
            "<li class=\"toc-item toc-level-{level}\" style=\"padding-left:{}em\">",
            crate::excel_wizard::js_number_to_string(indent * 1.2)
        ));
        html.push_str(&format!("<a href=\"#{anchor}\">{}</a></li>\n", escape_html(title)));
    }
    html.push_str("</ul>\n</nav>\n<hr class=\"toc-separator\">\n");
    html
}

/// Kopf, Fuss und Inhalt des Druckbereichs (innerHTML von `#print-root`).
pub fn build_print_root_html(title: &str, filename: &str, toc_html: &str, body_html: &str) -> String {
    format!(
        "<header class=\"print-header\"><span>{}</span><span>{}</span></header><footer class=\"print-footer\"><span></span><span></span></footer><main class=\"print-content\">\n{}{}\n</main>",
        escape_html(title),
        escape_html(filename),
        toc_html,
        body_html
    )
}

pub fn build_print_document(title: &str, filename: &str, body_html: &str, toc_html: &str, katex_css: &str, hljs_css: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<title>{}</title>
<style>
{}
{}

{}

{}

{}

{}

{}
</style>
</head>
<body>
<header class="print-header">
  <span>{}</span>
  <span>{}</span>
</header>
<footer class="print-footer">
  <span></span>
  <span></span>
</footer>
<main class="print-content">
{}{}
</main>
</body>
</html>"##,
        escape_html(title),
        katex_css,
        hljs_css,
        BOX_CSS,
        PAGE_CSS,
        BASE_CSS,
        TYPO_CSS,
        SCREEN_CSS,
        escape_html(title),
        escape_html(filename),
        toc_html,
        body_html
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(items: &[(u32, &str)]) -> Vec<(u32, String)> {
        items.iter().map(|(l, t)| (*l, t.to_string())).collect()
    }

    // ----- buildTocHtml -----
    #[test]
    fn toc_leer() {
        assert_eq!(build_toc_html(&[]), "");
    }

    #[test]
    fn toc_einfach() {
        let toc = build_toc_html(&h(&[(1, "Einleitung"), (2, "Abschnitt 1")]));
        for s in ["Inhaltsverzeichnis", "Einleitung", "Abschnitt 1", "<nav", "<ul", "<li"] {
            assert!(toc.contains(s), "{s}");
        }
    }

    #[test]
    fn toc_anker_links() {
        assert!(build_toc_html(&h(&[(1, "Hallo Welt")])).contains("href=\"#hallo-welt\""));
    }

    #[test]
    fn toc_einrueckung_steigt() {
        let toc = build_toc_html(&h(&[(1, "H1"), (2, "H2"), (3, "H3")]));
        for s in ["toc-level-1", "toc-level-2", "toc-level-3", "padding-left:0em", "padding-left:1.2em", "padding-left:2.4em"] {
            assert!(toc.contains(s), "{s}");
        }
    }

    #[test]
    fn toc_maskiert() {
        let toc = build_toc_html(&h(&[(1, "<Titel> & \"Test\"")]));
        assert!(toc.contains("&lt;Titel&gt;") && toc.contains("&amp;") && toc.contains("&quot;Test&quot;"));
    }

    #[test]
    fn toc_anker_sonderzeichen() {
        assert!(build_toc_html(&h(&[(1, "Abschnitt: Ergebnisse!")])).contains("href=\"#abschnitt-ergebnisse\""));
        assert_eq!(title_to_anchor("  Über -- uns  "), "über----uns");
    }

    // ----- buildPrintDocument -----
    #[test]
    fn dokument_vollstaendig() {
        let html = build_print_document("Test", "test.md", "<p>Inhalt</p>", "", ".katex{}", "");
        for s in ["<!DOCTYPE html>", "<html", "<head>", "<body>", "Test", "<p>Inhalt</p>"] {
            assert!(html.contains(s), "{s}");
        }
    }

    #[test]
    fn dokument_kopf_und_fuss() {
        let html = build_print_document("Mein Dok", "mein-dok.md", "", "", "", "");
        for s in ["print-header", "print-footer", "Mein Dok", "mein-dok.md"] {
            assert!(html.contains(s), "{s}");
        }
    }

    #[test]
    fn dokument_toc_eingebettet() {
        let toc = "<nav class=\"toc\"><p>TOC</p></nav>";
        let html = build_print_document("Titel", "titel.md", "<p>Text</p>", toc, "", "");
        assert!(html.contains("<nav class=\"toc\">") && html.contains("<p>Text</p>"));
    }

    #[test]
    fn dokument_page_css() {
        let html = build_print_document("T", "t.md", "", "", "", "");
        assert!(html.contains("@page") && html.contains("size: A4"));
    }

    #[test]
    fn dokument_maskiert_titel_und_dateiname() {
        let html = build_print_document("<Test> & \"X\"", "a.md", "", "", "", "");
        assert!(html.contains("&lt;Test&gt;") && html.contains("&amp;") && !html.contains("<Test>"));
    }

    #[test]
    fn dokument_katex_css() {
        let html = build_print_document("T", "t.md", "", "", ".katex { display: inline; }", "");
        assert!(html.contains(".katex"));
    }

    #[test]
    fn dokument_codeblock_css() {
        let html = build_print_document("T", "t.md", "", "", "", "");
        assert!(html.contains("pre {") && html.contains("pre code {"));
    }

    // ----- scopeCss -----
    #[test]
    fn scope_praefix_vor_jedem_selektor() {
        let out = scope_css("h1, h2 { color: red; }\np { margin: 0; }", "#root");
        assert!(out.contains("#root h1, #root h2 {"));
        assert!(out.contains("#root p {"));
    }

    #[test]
    fn scope_entfernt_kommentare() {
        let out = scope_css("/* Titel */\nh1 { a: b; }", "#r");
        assert!(!out.contains("Titel"));
        assert!(out.contains("#r h1 {"));
    }

    #[test]
    fn scope_universalselektoren() {
        let out = scope_css("*, *::before, *::after { box-sizing: border-box; }", "#r");
        assert!(out.contains("#r *, #r *::before, #r *::after {"));
    }

    #[test]
    fn scope_deklarationen_unveraendert() {
        let out = scope_css("pre { padding: 10px 14px; white-space: pre-wrap; }", "#r");
        assert!(out.contains("padding: 10px 14px; white-space: pre-wrap;"));
    }

    #[test]
    fn scope_genauer_ausgang() {
        assert_eq!(scope_css("a{x:1}\n b , c {y:2}", "#r"), "\n#r a {x:1}\n#r b, #r c {y:2}");
    }

    // ----- buildInPageCss -----
    #[test]
    fn inpage_druckbereich_unsichtbar() {
        assert!(build_in_page_css("").contains("#print-root { display: none; }"));
    }

    #[test]
    fn inpage_beim_drucken_oberflaeche_aus() {
        let css = build_in_page_css("");
        assert!(css.contains("@media print"));
        assert!(css.contains("body > *:not(#print-root) { display: none !important; }"));
        assert!(css.contains("#print-root { display: block !important;"));
    }

    #[test]
    fn inpage_seite_waechst() {
        let css = build_in_page_css("");
        assert!(css.contains("overflow: visible !important") && css.contains("height: auto !important"));
    }

    #[test]
    fn inpage_gestaltung_nur_im_druckbereich() {
        let css = build_in_page_css("");
        assert!(css.contains("#print-root pre {"));
        assert!(css.contains("#print-root h1, #print-root h2"));
        for line in css.lines() {
            let t = line.trim_start();
            assert!(!(t.starts_with("h1 ") || t.starts_with("h1,") || t.starts_with("h1{")), "{line}");
        }
        assert!(!css.contains("\npre {"));
    }

    #[test]
    fn inpage_seitenformat_a4() {
        assert!(build_in_page_css("").contains("@page { size: A4; margin: 0; }"));
    }
}
