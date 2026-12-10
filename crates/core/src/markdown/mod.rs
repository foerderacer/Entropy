//! Vorbild: src/modules/renderer.js (reiner Teil: renderMarkdown, validateLink, slugify, Ueberschriften-IDs,
//! data-line-Attribute, Kontrollkaestchen, Mermaid-Bloecke, Bildmarkierung der Vorschau) mit
//! src/logic/katex-plugin.js (`katex.rs`).
//!
//! Der Parser ist ein Port von markdown-it 14.3.2 + markdown-it-footnote 4.0.0 (`mdit/`, `footnote.rs`),
//! damit Ausgabe und `token.map` (fuer sync-scroll) identisch bleiben.
//! KaTeX und highlight.js bleiben JavaScript; sie kommen ueber [`MarkdownHooks`].

pub mod footnote;
pub mod katex;
pub mod mdit;

use crate::image_paths;
use mdit::common::{escape_html, is_js_space, js_trim, unescape_all};
use mdit::{inline, linkify, mdurl, Env, Token};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Anbindung der JavaScript-Bibliotheken (in Tests: Stubs).
pub trait MarkdownHooks {
    /// `katex.renderToString(tex, { displayMode, throwOnError: false })`;
    /// `None` = KaTeX hat eine Ausnahme geworfen (dann `<code>`-Ersatz wie im JS-`catch`).
    fn katex(&self, tex: &str, display: bool) -> Option<String>;
    /// highlight.js wie `highlight` in renderer.js: HTML oder `""` (Sprache unbekannt; dann escaped der Renderer).
    fn highlight(&self, code: &str, lang: &str) -> String;
}

/// Optionen von `renderMarkdown(source, options)`
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderOptions {
    /// Bildquellen fuer den lokalen Loader vorbereiten (nur in der Vorschau)
    pub preview: bool,
}

// ---------------------------------------------------------------- validateLink / slugify

/// Erlaubt gegenueber markdown-it zusaetzlich file:-Links (lokale Bilder) und data:image/*-Quellen;
/// blockiert weiterhin javascript:, vbscript: und sonstige data:-Inhalte.
pub fn validate_link(url: &str) -> bool {
    let s = js_trim(url);
    let lower: String = s.chars().take(12).collect::<String>().to_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("vbscript:") {
        return false;
    }
    if lower.starts_with("data:") {
        // ^data:image\/(png|jpe?g|gif|webp|bmp|avif|x-icon)[;,]  (i)
        let rest = s[5..].to_lowercase();
        let Some(rest) = rest.strip_prefix("image/") else { return false };
        for t in ["png", "jpeg", "jpg", "gif", "webp", "bmp", "avif", "x-icon"] {
            if let Some(after) = rest.strip_prefix(t) {
                if after.starts_with(';') || after.starts_with(',') {
                    return true;
                }
            }
        }
        return false;
    }
    true
}

/// Ueberschriften-Slug (GitHub-Stil)
pub fn slugify(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(&format!(r"[^\p{{L}}\p{{N}}{}\-]", mdit::common::JS_WS_CLASS)).expect("slugify"));
    let lower = text.to_lowercase();
    let no_marks: String = lower.chars().filter(|c| !matches!(c, '`' | '*' | '_' | '~')).collect();
    let cleaned = re.replace_all(&no_marks, "");
    js_trim(&cleaned).chars().map(|c| if is_js_space(c) { '-' } else { c }).collect()
}

// ---------------------------------------------------------------- Parser-Ablauf (core ruler)

/// Core-Regeln in der Reihenfolge von renderer.js:
/// normalize, block, inline, checkbox, footnote_tail, linkify, text_join, heading_ids.
pub fn parse(source: &str, env: &mut Env) -> Vec<Token> {
    // normalize
    let src = source.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "\u{FFFD}");
    // block
    let mut tokens = mdit::block::parse(&src, env);
    // inline
    for t in tokens.iter_mut() {
        if t.ty == "inline" {
            let content = t.content.clone();
            t.children = inline::parse(&content, env);
        }
    }
    checkbox_rule(&src, &mut tokens);
    footnote::footnote_tail(&mut tokens, env);
    linkify_rule(&mut tokens);
    text_join(&mut tokens);
    heading_ids(&mut tokens);
    tokens
}

/// Kontrollkaestchen-Plugin (core, nach `inline`)
fn checkbox_rule(src: &str, tokens: &mut [Token]) {
    static LINE: OnceLock<Regex> = OnceLock::new();
    let line_re = LINE.get_or_init(|| {
        let ws = mdit::common::JS_WS_CLASS;
        Regex::new(&format!(r"^[{ws}]*[-*+][{ws}]+\[([ xX])\]")).expect("checkbox")
    });
    let lines: Vec<&str> = src.split('\n').collect();
    for i in 0..tokens.len() {
        if tokens[i].ty != "list_item_open" {
            continue;
        }
        let Some(map) = tokens[i].map else { continue };
        let line_start = map[0];
        if line_start >= lines.len() {
            continue;
        }
        let Some(cb) = line_re.captures(lines[line_start]) else { continue };
        let checked = &cb[1] != " ";
        let mut inline_idx = i + 1;
        if inline_idx >= tokens.len() {
            continue;
        }
        if tokens[inline_idx].ty == "paragraph_open" {
            if inline_idx + 1 < tokens.len() && tokens[inline_idx + 1].ty == "inline" {
                inline_idx += 1;
            } else {
                continue;
            }
        }
        let inline = &mut tokens[inline_idx];
        if inline.ty != "inline" {
            continue;
        }
        let Some(first) = inline.children.first_mut() else { continue };
        if first.ty == "text" {
            // ^\[([ xX])\]\s*
            let b = first.content.as_bytes();
            if b.len() >= 3 && b[0] == b'[' && matches!(b[1], b' ' | b'x' | b'X') && b[2] == b']' {
                first.content = first.content[3..].trim_start_matches(is_js_space).to_string();
            }
        }
        let mut cbt = Token::new("checkbox_input", "input", 0);
        cbt.attr_set("type", "checkbox");
        cbt.attr_set("data-checkbox-line", &line_start.to_string());
        if checked {
            cbt.attr_set("checked", "");
        }
        inline.children.insert(0, cbt);
    }
}

/// rules_core/linkify.mjs
fn linkify_rule(block_tokens: &mut [Token]) {
    for bt in block_tokens.iter_mut() {
        if bt.ty != "inline" || !linkify::pretest(&bt.content) {
            continue;
        }
        let tokens = &bt.children;
        let mut replacements: Vec<(usize, Vec<Token>)> = Vec::new();
        let mut html_link_level = 0;
        let mut i = tokens.len() as i64 - 1;
        while i >= 0 {
            let cur = &tokens[i as usize];
            if cur.ty == "link_close" {
                i -= 1;
                while i > 0 && tokens[i as usize].level != cur.level && tokens[i as usize].ty != "link_open" {
                    i -= 1;
                }
                i -= 1;
                continue;
            }
            if cur.ty == "html_inline" {
                if inline::is_link_open(&cur.content) && html_link_level > 0 {
                    html_link_level -= 1;
                }
                if inline::is_link_close(&cur.content) {
                    html_link_level += 1;
                }
            }
            if html_link_level > 0 {
                i -= 1;
                continue;
            }
            if cur.ty == "text" && linkify::test(&cur.content) {
                let text = &cur.content;
                let mut links = linkify::match_all(text);
                let mut nodes = Vec::new();
                let mut level = cur.level;
                let mut last_pos = 0;
                if !links.is_empty() && links[0].index == 0 && i > 0 && tokens[i as usize - 1].ty == "text_special" {
                    links.remove(0);
                }
                for l in &links {
                    let full = mdurl::normalize_link(&l.url);
                    if !validate_link(&full) {
                        continue;
                    }
                    let url_text = if l.schema.is_empty() {
                        let t = mdurl::normalize_link_text(&format!("http://{}", l.text));
                        t.strip_prefix("http://").map(str::to_string).unwrap_or(t)
                    } else if l.schema == "mailto:" && !l.text.to_lowercase().starts_with("mailto:") {
                        let t = mdurl::normalize_link_text(&format!("mailto:{}", l.text));
                        t.strip_prefix("mailto:").map(str::to_string).unwrap_or(t)
                    } else {
                        mdurl::normalize_link_text(&l.text)
                    };
                    if l.index > last_pos {
                        let mut t = Token::new("text", "", 0);
                        t.content = text[last_pos..l.index].to_string();
                        t.level = level;
                        nodes.push(t);
                    }
                    let mut o = Token::new("link_open", "a", 1);
                    o.attrs = vec![("href".into(), full)];
                    o.level = level;
                    level += 1;
                    o.markup = "linkify".into();
                    o.info = "auto".into();
                    nodes.push(o);
                    let mut t = Token::new("text", "", 0);
                    t.content = url_text;
                    t.level = level;
                    nodes.push(t);
                    let mut c = Token::new("link_close", "a", -1);
                    level -= 1;
                    c.level = level;
                    c.markup = "linkify".into();
                    c.info = "auto".into();
                    nodes.push(c);
                    last_pos = l.last_index;
                }
                if last_pos < text.len() {
                    let mut t = Token::new("text", "", 0);
                    t.content = text[last_pos..].to_string();
                    t.level = level;
                    nodes.push(t);
                }
                replacements.push((i as usize, nodes));
            }
            i -= 1;
        }
        if !replacements.is_empty() {
            let mut map: HashMap<usize, Vec<Token>> = replacements.into_iter().collect();
            let old = std::mem::take(&mut bt.children);
            for (k, t) in old.into_iter().enumerate() {
                match map.remove(&k) {
                    Some(nodes) => bt.children.extend(nodes),
                    None => bt.children.push(t),
                }
            }
        }
    }
}

/// rules_core/text_join.mjs
fn text_join(block_tokens: &mut [Token]) {
    for bt in block_tokens.iter_mut() {
        if bt.ty != "inline" {
            continue;
        }
        let old = std::mem::take(&mut bt.children);
        let mut out: Vec<Token> = Vec::with_capacity(old.len());
        for mut t in old {
            if t.ty == "text_special" {
                t.ty = "text";
            }
            if t.ty == "text" {
                if let Some(last) = out.last_mut() {
                    if last.ty == "text" {
                        let c = std::mem::take(&mut last.content);
                        t.content = c + &t.content;
                        *last = t;
                        continue;
                    }
                }
            }
            out.push(t);
        }
        bt.children = out;
    }
}

/// Ueberschriften-IDs (GitHub-Stil), damit Anker-Links eines Inhaltsverzeichnisses greifen
fn heading_ids(tokens: &mut [Token]) {
    let mut used: HashMap<String, usize> = HashMap::new();
    for i in 0..tokens.len() {
        if tokens[i].ty != "heading_open" {
            continue;
        }
        let text = tokens.get(i + 1).map(|t| t.content.clone()).unwrap_or_default();
        let base = slugify(&text);
        let n = used.get(&base).copied().unwrap_or(0);
        used.insert(base.clone(), n + 1);
        let id = if n > 0 { format!("{base}-{n}") } else { base };
        tokens[i].attr_set("id", &id);
    }
}

// ---------------------------------------------------------------- Renderer (lib/renderer.mjs + Regeln)

fn render_attrs(attrs: &[(String, String)]) -> String {
    let mut r = String::new();
    for (k, v) in attrs {
        r.push(' ');
        r.push_str(&escape_html(k));
        r.push_str("=\"");
        r.push_str(&escape_html(v));
        r.push('"');
    }
    r
}

/// `renderToken`
fn render_token(tokens: &[Token], idx: usize) -> String {
    let t = &tokens[idx];
    let mut r = String::new();
    if t.hidden {
        return r;
    }
    if t.block && t.nesting != -1 && idx > 0 && tokens[idx - 1].hidden {
        r.push('\n');
    }
    r.push_str(if t.nesting == -1 { "</" } else { "<" });
    r.push_str(t.tag);
    r.push_str(&render_attrs(&t.attrs));
    let mut need_lf = false;
    if t.block {
        need_lf = true;
        if t.nesting == 1 && idx + 1 < tokens.len() {
            let next = &tokens[idx + 1];
            if next.ty == "inline" || next.hidden || (next.nesting == -1 && next.tag == t.tag) {
                need_lf = false;
            }
        }
    }
    r.push_str(if need_lf { ">\n" } else { ">" });
    r
}

/// `renderInlineAsText`
fn render_inline_as_text(tokens: &[Token]) -> String {
    let mut r = String::new();
    for t in tokens {
        match t.ty {
            "text" => r.push_str(&t.content),
            "image" => r.push_str(&render_inline_as_text(&t.children)),
            "html_inline" | "html_block" => r.push_str(&t.content),
            "softbreak" | "hardbreak" => r.push('\n'),
            _ => {}
        }
    }
    r
}

const DATA_LINE_RULES: &[&str] = &[
    "paragraph_open",
    "heading_open",
    "blockquote_open",
    "bullet_list_open",
    "ordered_list_open",
    "list_item_open",
    "table_open",
    "hr",
    "html_block",
];

/// Vorschau: Bildquellen, die der Browser nicht selbst laden kann (lokale Dateien, file:-URLs,
/// grosse data:-URIs), werden nicht als src ausgegeben, sondern als data-entropy-src bzw. data-entropy-data.
fn mark_preview_image(t: &mut Token) {
    let src = t.attr_get("src").unwrap_or("").to_string();
    let drop = |t: &mut Token| t.attrs.retain(|a| a.0 != "src");
    let lower: String = src.chars().take(8).collect::<String>().to_lowercase();
    if lower.starts_with("data:") {
        if src.encode_utf16().count() < image_paths::BIG_DATA_URI {
            return;
        }
        let id = image_paths::hash_string(&src);
        image_paths::big_data_store_set(&id, &src);
        t.attr_set("data-entropy-data", &id);
        drop(t);
        return;
    }
    if lower.starts_with("//") || lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("blob:") {
        return;
    }
    t.attr_set("data-entropy-src", &src);
    drop(t);
}

/// Regel fuer einen Token-Typ (gemeinsame Regeltabelle von `render` und `renderInline`).
fn render_rule(tokens: &mut [Token], idx: usize, env: &mut Env, hooks: &dyn MarkdownHooks) -> String {
    let ty = tokens[idx].ty;
    if DATA_LINE_RULES.contains(&ty) {
        // addDataLineRule
        if let Some(m) = tokens[idx].map {
            tokens[idx].attr_set("data-line-start", &m[0].to_string());
            tokens[idx].attr_set("data-line-end", &m[1].to_string());
            if ty == "paragraph_open" {
                env.parent_map = Some(m);
            }
        }
        if ty == "html_block" {
            return tokens[idx].content.clone();
        }
        return render_token(tokens, idx);
    }
    if let Some(h) = katex::render(&tokens[idx], hooks) {
        return h;
    }
    if let Some(h) = footnote::render(&tokens[idx]) {
        return h;
    }
    match ty {
        "text" => escape_html(&tokens[idx].content),
        "code_inline" => {
            let t = &tokens[idx];
            format!("<code{}>{}</code>", render_attrs(&t.attrs), escape_html(&t.content))
        }
        "code_block" => {
            let t = &tokens[idx];
            format!("<pre{}><code>{}</code></pre>\n", render_attrs(&t.attrs), escape_html(&t.content))
        }
        "fence" => {
            let t = &mut tokens[idx];
            if let Some(m) = t.map {
                t.attr_set("data-line-start", &m[0].to_string());
                t.attr_set("data-line-end", &m[1].to_string());
            }
            if js_trim(&t.info) == "mermaid" {
                let line_attrs =
                    t.map.map_or(String::new(), |m| format!(" data-line-start=\"{}\" data-line-end=\"{}\"", m[0], m[1]));
                return format!("<div class=\"mermaid\"{line_attrs}>{}</div>\n", escape_html(&t.content));
            }
            render_fence(t, hooks)
        }
        "image" => {
            let t = &mut tokens[idx];
            if let Some(m) = env.parent_map {
                t.attr_set("data-line-start", &m[0].to_string());
                t.attr_set("data-line-end", &m[1].to_string());
            }
            if env.preview {
                mark_preview_image(t);
            }
            let alt = render_inline_as_text(&t.children);
            if let Some(i) = t.attr_index("alt") {
                t.attrs[i].1 = alt;
            }
            render_token(tokens, idx)
        }
        "hardbreak" => "<br>\n".to_string(),
        "softbreak" => "\n".to_string(),
        "html_inline" => tokens[idx].content.clone(),
        "checkbox_input" => {
            let t = &tokens[idx];
            let line = t.attr_get("data-checkbox-line").unwrap_or("");
            let checked = t.attr_get("checked").is_some();
            format!("<input type=\"checkbox\" data-checkbox-line=\"{line}\" {} />", if checked { "checked" } else { "" })
        }
        _ => render_token(tokens, idx),
    }
}

/// Standard-`fence` von markdown-it mit `options.highlight`
fn render_fence(t: &Token, hooks: &dyn MarkdownHooks) -> String {
    let info = if t.info.is_empty() { String::new() } else { js_trim(&unescape_all(&t.info)).to_string() };
    let lang_name = info.split(is_js_space).next().unwrap_or("").to_string();
    let mut highlighted = hooks.highlight(&t.content, &lang_name);
    if highlighted.is_empty() {
        highlighted = escape_html(&t.content);
    }
    if highlighted.starts_with("<pre") {
        return highlighted + "\n";
    }
    if !info.is_empty() {
        let mut attrs = t.attrs.clone();
        match attrs.iter().position(|a| a.0 == "class") {
            None => attrs.push(("class".into(), format!("language-{lang_name}"))),
            Some(i) => attrs[i].1 = format!("{} language-{lang_name}", attrs[i].1),
        }
        return format!("<pre><code{}>{highlighted}</code></pre>\n", render_attrs(&attrs));
    }
    format!("<pre><code{}>{highlighted}</code></pre>\n", render_attrs(&t.attrs))
}

fn render_inline(tokens: &mut [Token], env: &mut Env, hooks: &dyn MarkdownHooks) -> String {
    let mut r = String::new();
    for i in 0..tokens.len() {
        r.push_str(&render_rule(tokens, i, env, hooks));
    }
    r
}

/// `Renderer.render`
pub fn render(tokens: &mut [Token], env: &mut Env, hooks: &dyn MarkdownHooks) -> String {
    let mut r = String::new();
    for i in 0..tokens.len() {
        if tokens[i].ty == "inline" {
            let mut children = std::mem::take(&mut tokens[i].children);
            r.push_str(&render_inline(&mut children, env, hooks));
            tokens[i].children = children;
        } else {
            r.push_str(&render_rule(tokens, i, env, hooks));
        }
    }
    r
}

/// `renderMarkdown(source, options)`.
/// `options.preview`: Bildquellen fuer den lokalen Loader vorbereiten (nur in der Vorschau).
pub fn render_markdown(source: &str, options: RenderOptions, hooks: &dyn MarkdownHooks) -> String {
    if options.preview {
        image_paths::big_data_store_clear();
    }
    let mut env = Env { preview: options.preview, ..Default::default() };
    let mut tokens = parse(source, &mut env);
    render(&mut tokens, &mut env, hooks)
}

#[cfg(test)]
mod tests;
