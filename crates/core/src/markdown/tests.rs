//! Vorbild: test/renderer.test.js, test/renderer-stufe1.test.js, test/renderer-math-images.test.js,
//! test/export-html.test.js (nur renderMarkdown).
//!
//! KaTeX und highlight.js sind hier Stubs: Sie liefern eine KaTeX-aehnliche Huelle
//! (`<span class="katex">`, Fehler wie KaTeX mit `katex-error`/`#cc0000`) und merken sich jeden Aufruf,
//! damit geprueft werden kann, dass die richtige TeX-Quelle im richtigen Modus uebergeben wird.

use super::*;
use std::cell::RefCell;

#[derive(Default)]
struct Stub {
    calls: RefCell<Vec<(String, bool)>>,
}

impl MarkdownHooks for Stub {
    fn katex(&self, tex: &str, display: bool) -> Option<String> {
        self.calls.borrow_mut().push((tex.to_string(), display));
        let inner = if tex.contains("\\foo") {
            format!("<span class=\"katex-error\" title=\"ParseError\" style=\"color:#cc0000\">{}</span>", escape_html(tex))
        } else {
            format!("<span class=\"katex\">{}</span>", escape_html(tex))
        };
        Some(if display { format!("<span class=\"katex-display\">{inner}</span>") } else { inner })
    }
    fn highlight(&self, code: &str, lang: &str) -> String {
        if ["javascript", "js", "python", "py"].contains(&lang) {
            format!("<span class=\"hljs-keyword\">{}</span>", escape_html(code))
        } else {
            String::new()
        }
    }
}

fn rm(src: &str) -> String {
    render_markdown(src, RenderOptions::default(), &Stub::default())
}
fn rm_calls(src: &str) -> (String, Vec<(String, bool)>) {
    let s = Stub::default();
    let h = render_markdown(src, RenderOptions::default(), &s);
    let c = s.calls.borrow().clone();
    (h, c)
}
fn prev(src: &str) -> String {
    render_markdown(src, RenderOptions { preview: true }, &Stub::default())
}
fn count(h: &str, pat: &str) -> usize {
    h.matches(pat).count()
}
fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}
fn err(h: &str) -> bool {
    h.contains("katex-error") || h.contains("#cc0000")
}
/// Display-Formeln: Bloecke (div.math-block) plus Formeln im Absatz
fn displays(h: &str) -> usize {
    re("math-block|math-display-inline").find_iter(h).count()
}

// ---------------------------------------------------------------- renderer.test.js

#[test]
fn data_line_ueberschriften() {
    assert!(rm("# Titel\n\nAbsatz").contains("data-line-start=\"0\""));
}

#[test]
fn data_line_absaetze() {
    let h = rm("Zeile eins\n\nZeile drei");
    assert!(h.contains("data-line-start=\"0\""));
    assert!(h.contains("data-line-start=\"2\""));
}

#[test]
fn data_line_codebloecke() {
    assert!(rm("Text\n\n```js\ncode\n```\n\nEnde").contains("data-line-start=\"2\""));
}

#[test]
fn data_line_tabellen() {
    assert!(rm("| A | B |\n|---|---|\n| 1 | 2 |").contains("data-line-start=\"0\""));
}

#[test]
fn data_line_listeneintraege() {
    assert!(rm("- Eintrag eins\n- Eintrag zwei").contains("data-line-start"));
}

#[test]
fn data_line_bilder_im_absatz() {
    assert!(rm("Text davor\n\n![Bild](bild.png)\n\nText danach").contains("data-line-start=\"2\""));
}

#[test]
fn lange_codebloecke() {
    let mut lines = vec!["Text oben", "", "```"];
    lines.extend(std::iter::repeat_n("code-zeile", 20));
    lines.extend(["```", "", "Text unten"]);
    let h = rm(&lines.join("\n"));
    assert!(h.contains("data-line-start=\"2\""));
    assert!(h.contains("Text unten"));
}

#[test]
fn checkbox_offen() {
    let h = rm("- [ ] Aufgabe");
    assert!(h.contains("type=\"checkbox\""));
    assert!(!h.contains("checked"));
    assert!(h.contains("data-checkbox-line=\"0\""));
}

#[test]
fn checkbox_erledigt() {
    let h = rm("- [x] Erledigt");
    assert!(h.contains("checked"));
    assert!(h.contains("data-checkbox-line=\"0\""));
}

#[test]
fn checkbox_gross_x() {
    assert!(rm("- [X] Gross").contains("checked"));
}

#[test]
fn checkbox_aufzaehlungszeichen() {
    let h = rm("- [ ] Minus\n* [ ] Stern\n+ [ ] Plus");
    for n in 0..3 {
        assert!(h.contains(&format!("data-checkbox-line=\"{n}\"")));
    }
}

#[test]
fn checkbox_verschachtelt() {
    let h = rm("- [ ] Eltern\n  - [ ] Kind\n    - [x] Enkel");
    for n in 0..3 {
        assert!(h.contains(&format!("data-checkbox-line=\"{n}\"")));
    }
}

#[test]
fn checkbox_einrueckung() {
    let h = rm("- [ ] Ebene 1\n  - [ ] Ebene 2\n- [x] Ebene 1 erledigt");
    assert_eq!(re(r#"data-checkbox-line="\d+""#).find_iter(&h).count(), 3);
}

#[test]
fn checkbox_leere_zeilen() {
    let h = rm("- [ ] Eins\n\n- [ ] Drei");
    assert!(h.contains("data-checkbox-line=\"0\""));
    assert!(h.contains("data-checkbox-line=\"2\""));
}

#[test]
fn checkbox_normale_eintraege() {
    assert_eq!(count(&rm("- Normaler Eintrag\n- [ ] Checkbox"), "type=\"checkbox\""), 1);
}

#[test]
fn rauten_in_backtick_code() {
    let h = rm("```\n# Kein Titel\n```\n\n# Echter Titel");
    assert_eq!(re("<h1[^>]*>").find_iter(&h).count(), 1);
}

#[test]
fn rauten_in_tilden_code() {
    let h = rm("~~~\n# Kein Titel\n~~~\n\n## Echt");
    assert!(!h.contains("<h1"));
    assert!(h.contains("<h2"));
}

#[test]
fn raute_ohne_leerzeichen() {
    let h = rm("#Kein Titel\n\n# Titel");
    assert_eq!(re("<h1[^>]*>").find_iter(&h).count(), 1);
}

// ---------------------------------------------------------------- renderer-stufe1.test.js

#[test]
fn katex_inline() {
    let (h, calls) = rm_calls("Formel: $E=mc^2$ hier");
    assert!(h.contains("katex"));
    assert!(!h.contains("$E=mc^2$"));
    assert_eq!(calls, vec![("E=mc^2".to_string(), false)]);
}

#[test]
fn katex_escaped_dollar() {
    let (h, calls) = rm_calls("Preis: \\$5 Dollar");
    assert!(!h.contains("katex"));
    assert!(calls.is_empty());
}

#[test]
fn katex_block_display() {
    let (h, calls) = rm_calls("$$\nx^2\n$$");
    assert!(h.contains("katex-display"));
    assert_eq!(calls, vec![("x^2".to_string(), true)]);
}

#[test]
fn katex_block_data_line() {
    assert!(rm("Text\n\n$$\nx^2\n$$").contains("data-line-start"));
}

#[test]
fn fussnoten() {
    assert!(rm("Text[^1]\n\n[^1]: Fussnote").contains("footnote"));
}

#[test]
fn highlight_javascript() {
    assert!(rm("```javascript\nconst x = 1;\n```").contains("hljs-"));
}

#[test]
fn highlight_python() {
    assert!(rm("```python\ndef foo():\n  pass\n```").contains("hljs-"));
}

#[test]
fn highlight_unbekannt() {
    let h = rm("```unbekannt\nfoo\n```");
    assert!(h.contains("foo"));
    assert_eq!(h, "<pre><code data-line-start=\"0\" data-line-end=\"3\" class=\"language-unbekannt\">foo\n</code></pre>\n");
}

#[test]
fn mermaid_div() {
    let h = rm("```mermaid\ngraph LR\nA-->B\n```");
    assert!(h.contains("class=\"mermaid\""));
    assert!(h.contains("graph LR"));
    assert_eq!(h, "<div class=\"mermaid\" data-line-start=\"0\" data-line-end=\"4\">graph LR\nA--&gt;B\n</div>\n");
}

#[test]
fn mermaid_data_line() {
    assert!(rm("```mermaid\ngraph LR\nA-->B\n```").contains("data-line-start"));
}

#[test]
fn gfm_tabellen() {
    let h = rm("| A | B |\n|---|---|\n| 1 | 2 |");
    assert!(h.contains("<table"));
    assert!(h.contains("<th"));
}

// ---------------------------------------------------------------- renderer-math-images.test.js

#[test]
fn display_einzeilig() {
    let (h, calls) = rm_calls("$$a = b + c$$");
    assert_eq!(displays(&h), 1);
    assert!(!err(&h));
    assert_eq!(calls, vec![("a = b + c".to_string(), true)]);
}

#[test]
fn display_einzeilig_leerzeichen() {
    let (h, calls) = rm_calls("$$   a = b   $$");
    assert_eq!(displays(&h), 1);
    assert!(!err(&h));
    assert_eq!(calls[0].0, "a = b");
}

#[test]
fn display_mehrzeilig_wie_einzeilig() {
    let strip = |h: String| re(r#" data-line-(start|end)="\d+""#).replace_all(&h, "").to_string();
    assert_eq!(strip(rm("$$\ng = h \\cdot i\n$$")), strip(rm("$$g = h \\cdot i$$")));
}

#[test]
fn display_referenzfall() {
    let md = [
        "Formel einzeilig:",
        "",
        "$$a = b + c$$",
        "",
        "Zwischentext, normaler Absatz mit $x_0$ inline.",
        "",
        "$$d = \\frac{e}{f}$$",
        "",
        "Noch ein Absatz.",
        "",
        "Formel mehrzeilig:",
        "",
        "$$",
        "g = h \\cdot i",
        "$$",
    ]
    .join("\n");
    let (h, calls) = rm_calls(&md);
    assert_eq!(displays(&h), 3);
    assert!(!err(&h));
    assert!(re(r#"<p[^>]*>Zwischentext, normaler Absatz mit <span class="katex">"#).is_match(&h));
    assert!(h.contains("Noch ein Absatz."));
    // Zwischentext steht nicht innerhalb eines Display-Blocks
    for part in h.split("katex-display").skip(1) {
        let block = part.split("</div>").next().unwrap();
        assert!(!block.contains("Zwischentext"));
    }
    assert_eq!(
        calls,
        vec![
            ("a = b + c".to_string(), true),
            ("x_0".to_string(), false),
            ("d = \\frac{e}{f}".to_string(), true),
            ("g = h \\cdot i".to_string(), true),
        ]
    );
}

#[test]
fn display_pfad_formel() {
    let (h, calls) = rm_calls("$$P_{max} = 0{,}25\\cdot v_0 \\cdot \\bar F_0$$");
    assert_eq!(displays(&h), 1);
    assert!(!err(&h));
    assert_eq!(calls[0], ("P_{max} = 0{,}25\\cdot v_0 \\cdot \\bar F_0".to_string(), true));
}

#[test]
fn display_mehrere_hintereinander() {
    let h = rm("$$a=1$$\n$$b=2$$\n$$c=3$$");
    assert_eq!(displays(&h), 3);
    assert!(!err(&h));
}

#[test]
fn display_mehrzeilig_dann_einzeilig() {
    assert_eq!(displays(&rm("$$\na=1\n$$\n\n$$b=2$$")), 2);
}

#[test]
fn display_unterbricht_absatz() {
    let h = rm("Text davor\n$$a=1$$\nText danach");
    assert_eq!(displays(&h), 1);
    assert!(h.contains("Text davor"));
    assert!(h.contains("Text danach"));
}

#[test]
fn display_mitten_im_absatz() {
    let (h, calls) = rm_calls("Vorher $$a=1$$ nachher.");
    assert_eq!(displays(&h), 1);
    assert!(h.contains("Vorher"));
    assert!(h.contains("nachher."));
    assert_eq!(calls, vec![("a=1".to_string(), true)]);
}

#[test]
fn display_mit_text_dahinter() {
    let h = rm("$$a=1$$ und weiter");
    assert_eq!(displays(&h), 1);
    assert!(h.contains("und weiter"));
}

#[test]
fn display_data_line_passt() {
    let h = rm("Text\n\n$$\na\n$$\n\n$$b$$");
    assert!(h.contains("data-line-start=\"2\" data-line-end=\"5\""));
    assert!(h.contains("data-line-start=\"6\" data-line-end=\"7\""));
}

#[test]
fn display_in_liste_und_zitat() {
    assert_eq!(displays(&rm("- Punkt\n\n  $$a=1$$")), 1);
    assert_eq!(displays(&rm("> $$a=1$$")), 1);
}

#[test]
fn display_in_codeblock_bleibt_code() {
    assert!(!rm("```\n$$a$$\n```").contains("katex"));
}

#[test]
fn inline_mathe_unveraendert() {
    assert_eq!(count(&rm("Text $x_0$ und $y$."), "class=\"katex\""), 2);
}

#[test]
fn fehler_bleibt_lokal() {
    let h = rm("$$a=1$$\n\n$$ \\foo $$\n\n$$c=3$$");
    assert_eq!(displays(&h), 3);
    let blocks: Vec<bool> = h.split("<div class=\"katex-display math-block\"").skip(1).map(err).collect();
    assert_eq!(blocks, vec![false, true, false]);
}

#[test]
fn unpaariges_dollar_nur_dieser_block() {
    let md = "$$\nx = 1\n\nNormaler Absatz.\n\n$$b=2$$\n\n$$\nc=3\n$$\n\nSchluss.";
    let h = rm(md);
    assert!(h.contains("math-error"));
    assert_eq!(count(&h, "math-error"), 1);
    assert_eq!(displays(&h), 2);
    assert!(h.contains("<p data-line-start=\"3\" data-line-end=\"4\">Normaler Absatz.</p>"));
    assert!(h.contains("Schluss."));
}

#[test]
fn unpaariges_dollar_am_ende() {
    let h = rm("Text\n\n$$\na = 1");
    assert!(h.contains("math-error"));
    assert!(h.contains("Text"));
}

#[test]
fn zwischentext_nie_mathe() {
    let h = rm("$$a=1$$\n\nZwischentext mit Wörtern.\n\n$$b=2$$");
    assert!(!err(&h));
    assert!(re(r"<p[^>]*>Zwischentext mit Wörtern\.</p>").is_match(&h));
}

#[test]
fn html_im_fehlerblock_escaped() {
    assert!(!rm("$$\n<b>x</b>").contains("<b>x</b>"));
}

#[test]
fn bild_relativ() {
    let h = prev("![a](test.png)");
    assert!(h.contains("data-entropy-src=\"test.png\""));
    assert!(!re(r"\ssrc=").is_match(&h));
}

#[test]
fn bild_punkt_und_absolut() {
    assert!(prev("![b](./test.png)").contains("data-entropy-src=\"./test.png\""));
    assert!(prev("![c](/a/b/test.png)").contains("data-entropy-src=\"/a/b/test.png\""));
}

#[test]
fn bild_file_url() {
    let h = prev("![d](file:///a/b/test.png)");
    assert!(h.contains("<img"));
    assert!(h.contains("data-entropy-src=\"file:///a/b/test.png\""));
    assert!(!h.contains("![d]"));
}

#[test]
fn bild_leerzeichen() {
    assert!(prev("![a](my%20file.png)").contains("data-entropy-src=\"my%20file.png\""));
    assert!(prev("![a](<my file.png>)").contains("data-entropy-src=\"my%20file.png\""));
}

#[test]
fn bild_reference_pfad() {
    let h = prev("5 Reference: ![e][t]\n\n[t]: test.png");
    assert!(h.contains("data-entropy-src=\"test.png\""));
    assert!(h.contains("alt=\"e\""));
}

#[test]
fn bild_reference_data_uri() {
    let uri = format!("data:image/png;base64,{}", "A".repeat(4000));
    let h = prev(&format!("![e][t]\n\n[t]: {uri}"));
    assert!(h.contains("<img"));
    assert!(re(r#"data-entropy-data="[a-z0-9-]+""#).is_match(&h));
    assert!(h.len() < 500);
}

#[test]
fn bild_kleine_data_uri() {
    assert!(prev("![x](data:image/png;base64,iVBORw0KGgo=)").contains("src=\"data:image/png;base64,iVBORw0KGgo=\""));
}

#[test]
fn bild_grosse_data_uri_im_store() {
    let uri = format!("data:image/png;base64,{}", "B".repeat(150000));
    let h = prev(&format!("Text ![x]({uri}) Ende"));
    assert!(h.len() < 500);
    let id = re(r#"data-entropy-data="([^"]+)""#).captures(&h).unwrap()[1].to_string();
    assert_eq!(image_paths::big_data_store_get(&id), Some(uri));
}

#[test]
fn bild_http_bleibt_src() {
    assert!(prev("![x](https://a.de/b.png)").contains("src=\"https://a.de/b.png\""));
}

#[test]
fn bild_ohne_preview() {
    let h = rm("![x](test.png)");
    assert!(h.contains("src=\"test.png\""));
    assert!(!h.contains("data-entropy"));
}

#[test]
fn bild_data_line_bleibt() {
    assert!(prev("Text\n\n![x](t.png)").contains("data-line-start=\"2\""));
}

#[test]
fn validate_link_regeln() {
    assert!(validate_link("file:///a/b.png"));
    assert!(validate_link("data:image/png;base64,AAAA"));
    assert!(!validate_link("javascript:alert(1)"));
    assert!(!validate_link("JavaScript:alert(1)"));
    assert!(!validate_link("data:text/html;base64,AAAA"));
    assert!(!validate_link("data:image/svg+xml;base64,AAAA"));
}

// ---------------------------------------------------------------- export-html.test.js

#[test]
fn export_valides_html() {
    let h = rm("# Test\n\nAbsatz");
    assert!(h.contains("<h1"));
    assert!(h.contains("data-line-start"));
    assert!(h.contains("Test"));
    assert!(h.contains("Absatz"));
}

#[test]
fn export_kontrollkaestchen() {
    let h = rm("- [ ] offen\n- [x] erledigt");
    assert!(h.contains("type=\"checkbox\""));
    assert!(h.contains("checked"));
}

#[test]
fn export_inline_katex() {
    assert!(rm("$x^2$").contains("katex"));
}

#[test]
fn export_highlighting() {
    assert!(rm("```js\nconst x = 1;\n```").contains("hljs-"));
}

// ---------------------------------------------------------------- exakte Ausgabe (gegen markdown-it 14.3.2 + footnote 4 erzeugt)

#[test]
fn exakt_wie_markdown_it() {
    let cases: &[(&str, &str)] = &[
        (
            "# Titel\n\nAbsatz",
            "<h1 id=\"titel\" data-line-start=\"0\" data-line-end=\"1\">Titel</h1>\n<p data-line-start=\"2\" data-line-end=\"3\">Absatz</p>\n",
        ),
        (
            "- [ ] offen\n- [x] erledigt",
            "<ul data-line-start=\"0\" data-line-end=\"2\">\n<li data-line-start=\"0\" data-line-end=\"1\"><input type=\"checkbox\" data-checkbox-line=\"0\"  />offen</li>\n<li data-line-start=\"1\" data-line-end=\"2\"><input type=\"checkbox\" data-checkbox-line=\"1\" checked />erledigt</li>\n</ul>\n",
        ),
        (
            "Text[^1]\n\n[^1]: Fussnote",
            "<p data-line-start=\"0\" data-line-end=\"1\">Text<sup class=\"footnote-ref\"><a href=\"#fn1\" id=\"fnref1\">[1]</a></sup></p>\n<hr class=\"footnotes-sep\">\n<section class=\"footnotes\">\n<ol class=\"footnotes-list\">\n<li id=\"fn1\" class=\"footnote-item\"><p data-line-start=\"2\" data-line-end=\"3\">Fussnote <a href=\"#fnref1\" class=\"footnote-backref\">\u{21a9}\u{FE0E}</a></p>\n</li>\n</ol>\n</section>\n",
        ),
        (
            "| A | B |\n|:-|-:|\n| 1 | 2 |",
            "<table data-line-start=\"0\" data-line-end=\"3\">\n<thead>\n<tr>\n<th style=\"text-align:left\">A</th>\n<th style=\"text-align:right\">B</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td style=\"text-align:left\">1</td>\n<td style=\"text-align:right\">2</td>\n</tr>\n</tbody>\n</table>\n",
        ),
        (
            "Siehe www.example.com und <b>fett</b>",
            "<p data-line-start=\"0\" data-line-end=\"1\">Siehe <a href=\"http://www.example.com\">www.example.com</a> und <b>fett</b></p>\n",
        ),
        (
            "Text\n\n![x](t.png \"T\")",
            "<p data-line-start=\"0\" data-line-end=\"1\">Text</p>\n<p data-line-start=\"2\" data-line-end=\"3\"><img src=\"t.png\" alt=\"x\" title=\"T\" data-line-start=\"2\" data-line-end=\"3\"></p>\n",
        ),
    ];
    for (src, want) in cases {
        assert_eq!(&rm(src), want, "Quelle: {src:?}");
    }
}

#[test]
fn slugify_wie_js() {
    assert_eq!(slugify("Hallo *Welt* 2!"), "hallo-welt-2");
    assert_eq!(slugify("Über `code` & mehr"), "über-code--mehr");
}
