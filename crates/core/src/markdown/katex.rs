//! Vorbild: src/logic/katex-plugin.js
//! KaTeX-Plugin fuer den Parser: Inline-Formeln ($...$) und Display-Formeln ($$...$$).
//!
//! Display-Formeln, wie in Pandoc, GitHub, Obsidian und Typora:
//!   $$ a = b $$            einzeilig, ganze Zeile ist der Block
//!   $$\n a = b\n$$         mehrzeilig, Block endet am naechsten $$
//!   Text $$ a = b $$ Text  mitten im Absatz (als Display-Formel in eigener Zeile)
//!
//! Das Zeichnen selbst (katex.renderToString) bleibt JavaScript und kommt ueber
//! [`super::MarkdownHooks::katex`].

use super::mdit::block::StateBlock;
use super::mdit::common::{escape_html, js_trim, slice};
use super::mdit::inline::StateInline;
use super::mdit::Token;
use super::MarkdownHooks;

const DOLLAR: u32 = 0x24;

/// Index des naechsten unmaskierten `$$` ab `from`, sonst `None`. `\$` zaehlt nicht.
pub fn find_display_close(text: &str, from: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = from;
    while i + 1 < b.len() {
        let c = b[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if c == b'$' && b[i + 1] == b'$' {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Ergebnis von [`match_math_block`]: `last` = letzte belegte Zeile, `error` = Text bei Fehler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathBlockMatch {
    pub content: String,
    pub last: usize,
    pub error: Option<String>,
}

/// Sucht ab `start_line` einen Display-Block. `None`, wenn dort keiner beginnt.
pub fn match_math_block(st: &StateBlock, start_line: usize, end_line: usize) -> Option<MathBlockMatch> {
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return None;
    }
    let first = st.b_marks[start_line] + st.t_shift[start_line];
    let first_max = st.e_marks[start_line];
    if st.ch(first) != DOLLAR || st.ch(first + 1) != DOLLAR {
        return None;
    }
    let first_text = slice(st.src, first + 2, first_max);

    // einzeilig: $$ ... $$
    if let Some(same_line) = find_display_close(first_text, 0) {
        if !js_trim(&first_text[same_line + 2..]).is_empty() {
            return None; // Text dahinter: Absatz mit Inline-Formel
        }
        let content = js_trim(&first_text[..same_line]);
        if content.is_empty() {
            return None;
        }
        return Some(MathBlockMatch { content: content.to_string(), last: start_line, error: None });
    }

    // mehrzeilig: bis zum naechsten $$, hoechstens bis zur Leerzeile
    let mut parts = vec![first_text.to_string()];
    let mut last = start_line;
    for line in start_line + 1..end_line {
        if st.is_empty(line) || st.s_count[line] < st.blk_indent {
            break;
        }
        let from = st.b_marks[line] + st.t_shift[line];
        let text = slice(st.src, from, st.e_marks[line]);
        if let Some(close) = find_display_close(text, 0) {
            if !js_trim(&text[close + 2..]).is_empty() {
                return None; // Text hinter dem Schluss: Absatz-Regel uebernimmt
            }
            parts.push(text[..close].to_string());
            return Some(MathBlockMatch { content: js_trim(&parts.join("\n")).to_string(), last: line, error: None });
        }
        parts.push(text.to_string());
        last = line;
    }
    Some(MathBlockMatch {
        content: js_trim(&parts.join("\n")).to_string(),
        last,
        error: Some("Display-Formel ohne schliessendes $$".to_string()),
    })
}

/// Blockregel `math_block` (nach `blockquote`)
pub fn math_block(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let Some(m) = match_math_block(st, start_line, end_line) else { return false };
    // Ein Absatz darf nur von einem vollstaendigen Block unterbrochen werden
    if silent {
        return m.error.is_none();
    }
    let t = st.push(if m.error.is_some() { "math_block_error" } else { "math_block" }, "math", 0);
    let tok = &mut st.tokens[t];
    tok.content = m.content;
    tok.map = Some([start_line, m.last + 1]);
    tok.markup = "$$".into();
    if let Some(e) = m.error {
        tok.info = e;
    }
    st.line = m.last + 1;
    true
}

/// Inline-Regel `math_display_inline`: `$$ ... $$` innerhalb eines Absatzes
pub fn math_display_inline(st: &mut StateInline, silent: bool) -> bool {
    if st.ch(st.pos) != DOLLAR || st.ch(st.pos + 1) != DOLLAR {
        return false;
    }
    let start = st.pos + 2;
    let close = find_display_close(slice(st.src, start, st.pos_max), 0);
    let content = close.map(|c| js_trim(slice(st.src, start, start + c)).to_string()).unwrap_or_default();
    let Some(close) = close.filter(|_| !content.is_empty()) else {
        // unpaariges $$ bleibt Text und paart sich nicht mit einem spaeteren einzelnen $
        if !silent {
            st.pending.push_str("$$");
        }
        st.pos += 2;
        return true;
    };
    if !silent {
        let t = st.push("math_display_inline", "math", 0);
        st.tokens[t].content = content;
        st.tokens[t].markup = "$$".into();
    }
    st.pos = start + close + 2;
    true
}

/// Inline-Regel `math_inline`: `$ ... $`
pub fn math_inline(st: &mut StateInline, silent: bool) -> bool {
    if st.ch(st.pos) != DOLLAR {
        return false;
    }
    if st.ch(st.pos + 1) == DOLLAR {
        return false;
    }
    let start = st.pos + 1;
    let mut end = start;
    while end < st.pos_max {
        if st.ch(end) == DOLLAR && st.ch(end - 1) != 0x5C {
            break;
        }
        end += 1;
    }
    if end >= st.pos_max {
        return false;
    }
    if !silent {
        let t = st.push("math_inline", "math", 0);
        st.tokens[t].content = slice(st.src, start, end).to_string();
        st.tokens[t].markup = "$".into();
    }
    st.pos = end + 1;
    true
}

fn line_attrs(t: &Token) -> String {
    t.map.map_or(String::new(), |m| format!(" data-line-start=\"{}\" data-line-end=\"{}\"", m[0], m[1]))
}

/// Renderer-Regeln des Plugins; `None` = kein KaTeX-Token
pub fn render(t: &Token, hooks: &dyn MarkdownHooks) -> Option<String> {
    let esc = escape_html;
    Some(match t.ty {
        "math_inline" => match hooks.katex(&t.content, false) {
            Some(h) => h,
            None => format!("<code>{}</code>", esc(&t.content)),
        },
        "math_display_inline" => match hooks.katex(&t.content, true) {
            Some(h) => format!("<span class=\"math-display-inline\">{h}</span>"),
            None => format!("<code>{}</code>", esc(&t.content)),
        },
        "math_block" => match hooks.katex(&t.content, true) {
            Some(h) => format!("<div class=\"katex-display math-block\"{}>{h}</div>\n", line_attrs(t)),
            None => format!("<pre{}><code>{}</code></pre>\n", line_attrs(t), esc(&t.content)),
        },
        "math_block_error" => format!(
            "<div class=\"math-error\"{}><span class=\"katex-error\">{}</span><pre><code>$${}</code></pre></div>\n",
            line_attrs(t),
            esc(&t.info),
            esc(&t.content)
        ),
        _ => return None,
    })
}
