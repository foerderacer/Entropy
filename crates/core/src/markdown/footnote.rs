//! Vorbild: markdown-it-footnote 4.0.0 (index.mjs), Abhaengigkeit von src/modules/renderer.js.
//! Fussnoten `[^1]`, Definitionen `[^1]: Text` und Inline-Fussnoten `^[Text]`.

use super::mdit::block::{tokenize, StateBlock};
use super::mdit::common::{is_space, slice};
use super::mdit::inline::{parse, parse_link_label, StateInline};
use super::mdit::{Env, FnMeta, FootnoteItem, Footnotes, Token};
use std::collections::HashMap;

// ---------------------------------------------------------------- Renderer

fn anchor_name(t: &Token) -> String {
    // env.docId wird von Entropy nicht gesetzt
    (t.meta.as_ref().map_or(0, |m| m.id) + 1).to_string()
}

fn caption(t: &Token) -> String {
    let m = t.meta.clone().unwrap_or_default();
    let mut n = (m.id + 1).to_string();
    if m.sub_id > 0 {
        n += &format!(":{}", m.sub_id);
    }
    format!("[{n}]")
}

fn sub(t: &Token) -> String {
    let s = t.meta.as_ref().map_or(0, |m| m.sub_id);
    if s > 0 {
        format!(":{s}")
    } else {
        String::new()
    }
}

/// Renderer-Regeln des Plugins; `None` = kein Fussnoten-Token
pub fn render(t: &Token) -> Option<String> {
    Some(match t.ty {
        "footnote_ref" => {
            let id = anchor_name(t);
            format!("<sup class=\"footnote-ref\"><a href=\"#fn{id}\" id=\"fnref{id}{}\">{}</a></sup>", sub(t), caption(t))
        }
        "footnote_block_open" => {
            "<hr class=\"footnotes-sep\">\n<section class=\"footnotes\">\n<ol class=\"footnotes-list\">\n".to_string()
        }
        "footnote_block_close" => "</ol>\n</section>\n".to_string(),
        "footnote_open" => format!("<li id=\"fn{}{}\" class=\"footnote-item\">", anchor_name(t), sub(t)),
        "footnote_close" => "</li>\n".to_string(),
        "footnote_anchor" => {
            format!(" <a href=\"#fnref{}{}\" class=\"footnote-backref\">\u{21a9}\u{FE0E}</a>", anchor_name(t), sub(t))
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------- Parser

/// Blockregel `footnote_def` (vor `reference`)
pub fn footnote_def(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let start = st.b_marks[start_line] + st.t_shift[start_line];
    let max = st.e_marks[start_line];
    if start + 4 > max {
        return false;
    }
    if st.ch(start) != 0x5B || st.ch(start + 1) != 0x5E {
        return false;
    }
    let mut pos = start + 2;
    while pos < max {
        if st.ch(pos) == 0x20 {
            return false;
        }
        if st.ch(pos) == 0x5D {
            break;
        }
        pos += 1;
    }
    if pos == start + 2 {
        return false;
    }
    pos += 1;
    if pos >= max || st.ch(pos) != 0x3A {
        return false;
    }
    if silent {
        return true;
    }
    pos += 1;
    let label = slice(st.src, start + 2, pos - 2).to_string();
    let fns = st.env.footnotes.get_or_insert_with(Footnotes::default);
    fns.refs.get_or_insert_with(HashMap::new).insert(format!(":{label}"), -1);

    let mut open = Token::new("footnote_reference_open", "", 1);
    open.meta = Some(FnMeta { label: Some(label), ..Default::default() });
    open.level = st.level;
    st.level += 1;
    st.tokens.push(open);

    let old_b_mark = st.b_marks[start_line];
    let old_t_shift = st.t_shift[start_line];
    let old_s_count = st.s_count[start_line];
    let old_parent_type = st.parent_type;
    let pos_after_colon = pos;
    let initial = st.s_count[start_line] + pos as i64 - (st.b_marks[start_line] + st.t_shift[start_line]) as i64;
    let mut offset = initial;
    while pos < max {
        let ch = st.ch(pos);
        if is_space(ch) {
            if ch == 0x09 {
                offset += 4 - offset % 4;
            } else {
                offset += 1;
            }
        } else {
            break;
        }
        pos += 1;
    }
    st.t_shift[start_line] = pos - pos_after_colon;
    st.s_count[start_line] = offset - initial;
    st.b_marks[start_line] = pos_after_colon;
    st.blk_indent += 4;
    st.parent_type = "footnote";
    if st.s_count[start_line] < st.blk_indent {
        st.s_count[start_line] += st.blk_indent;
    }
    tokenize(st, start_line, end_line);
    st.parent_type = old_parent_type;
    st.blk_indent -= 4;
    st.t_shift[start_line] = old_t_shift;
    st.s_count[start_line] = old_s_count;
    st.b_marks[start_line] = old_b_mark;

    let mut close = Token::new("footnote_reference_close", "", -1);
    st.level -= 1;
    close.level = st.level;
    st.tokens.push(close);
    true
}

/// Inline-Regel `footnote_inline` (`^[...]`)
pub fn footnote_inline(st: &mut StateInline, silent: bool) -> bool {
    let max = st.pos_max;
    let start = st.pos;
    if start + 2 >= max {
        return false;
    }
    if st.ch(start) != 0x5E || st.ch(start + 1) != 0x5B {
        return false;
    }
    let label_start = start + 2;
    let Some(label_end) = parse_link_label(st, start + 1, false) else { return false };
    if !silent {
        let content = slice(st.src, label_start, label_end).to_string();
        let fns = st.env.footnotes.get_or_insert_with(Footnotes::default);
        let id = fns.list.get_or_insert_with(Vec::new).len();
        let tokens = parse(&content, st.env);
        let t = st.push("footnote_ref", "", 0);
        st.tokens[t].meta = Some(FnMeta { id, ..Default::default() });
        let list = st.env.footnotes.get_or_insert_with(Footnotes::default).list.get_or_insert_with(Vec::new);
        set_item(list, id, FootnoteItem { content: Some(content), tokens: Some(tokens), ..Default::default() });
    }
    st.pos = label_end + 1;
    st.pos_max = max;
    true
}

fn set_item(list: &mut Vec<FootnoteItem>, id: usize, item: FootnoteItem) {
    while list.len() <= id {
        list.push(FootnoteItem::default());
    }
    list[id] = item;
}

/// Inline-Regel `footnote_ref` (`[^label]`)
pub fn footnote_ref(st: &mut StateInline, silent: bool) -> bool {
    let max = st.pos_max;
    let start = st.pos;
    if start + 3 > max {
        return false;
    }
    if st.env.footnotes.as_ref().is_none_or(|f| f.refs.is_none()) {
        return false;
    }
    if st.ch(start) != 0x5B || st.ch(start + 1) != 0x5E {
        return false;
    }
    let mut pos = start + 2;
    while pos < max {
        let c = st.ch(pos);
        if c == 0x20 || c == 0x0A {
            return false;
        }
        if c == 0x5D {
            break;
        }
        pos += 1;
    }
    if pos == start + 2 || pos >= max {
        return false;
    }
    pos += 1;
    let label = slice(st.src, start + 2, pos - 1).to_string();
    let key = format!(":{label}");
    let Some(r) = st.env.footnotes.as_ref().and_then(|f| f.refs.as_ref()).and_then(|r| r.get(&key)).copied() else {
        return false;
    };
    if !silent {
        let fns = st.env.footnotes.as_mut().expect("footnotes");
        let list = fns.list.get_or_insert_with(Vec::new);
        let id = if r < 0 {
            let id = list.len();
            list.push(FootnoteItem { label: Some(label.clone()), count: 0, ..Default::default() });
            fns.refs.as_mut().expect("refs").insert(key, id as i64);
            id
        } else {
            r as usize
        };
        let list = fns.list.as_mut().expect("list");
        let sub_id = list[id].count;
        list[id].count += 1;
        let t = st.push("footnote_ref", "", 0);
        st.tokens[t].meta = Some(FnMeta { id, sub_id, label: Some(label) });
    }
    st.pos = pos;
    st.pos_max = max;
    true
}

/// Core-Regel `footnote_tail`: Fussnoten ans Ende haengen
pub fn footnote_tail(tokens: &mut Vec<Token>, env: &mut Env) {
    let Some(fns) = env.footnotes.as_mut() else { return };
    let mut ref_tokens: HashMap<String, Vec<Token>> = HashMap::new();
    let mut inside = false;
    let mut current: Vec<Token> = Vec::new();
    let mut current_label = String::new();
    let mut kept = Vec::with_capacity(tokens.len());
    for tok in std::mem::take(tokens) {
        if tok.ty == "footnote_reference_open" {
            inside = true;
            current = Vec::new();
            current_label = tok.meta.as_ref().and_then(|m| m.label.clone()).unwrap_or_default();
            continue;
        }
        if tok.ty == "footnote_reference_close" {
            inside = false;
            ref_tokens.insert(format!(":{current_label}"), std::mem::take(&mut current));
            continue;
        }
        if inside {
            current.push(tok);
        } else {
            kept.push(tok);
        }
    }
    *tokens = kept;
    let Some(list) = fns.list.as_mut() else { return };
    tokens.push(Token::new("footnote_block_open", "", 1));
    let mut last_tokens: Option<Vec<Token>> = None;
    for (i, item) in list.iter_mut().enumerate() {
        let mut fo = Token::new("footnote_open", "", 1);
        fo.meta = Some(FnMeta { id: i, sub_id: 0, label: item.label.clone() });
        tokens.push(fo);
        if let Some(inl) = item.tokens.take() {
            let mut po = Token::new("paragraph_open", "p", 1);
            po.block = true;
            let mut ti = Token::new("inline", "", 0);
            ti.children = inl;
            ti.content = item.content.clone().unwrap_or_default();
            let mut pc = Token::new("paragraph_close", "p", -1);
            pc.block = true;
            last_tokens = Some(vec![po, ti, pc]);
        } else if let Some(l) = &item.label {
            // JS: tokens = refTokens[...] (behaelt sonst den Wert der vorigen Runde)
            last_tokens = ref_tokens.get(&format!(":{l}")).cloned();
        }
        if let Some(t) = &last_tokens {
            tokens.extend(t.iter().cloned());
        }
        let last_paragraph = if tokens.last().is_some_and(|t| t.ty == "paragraph_close") { tokens.pop() } else { None };
        let n = if item.count > 0 { item.count } else { 1 };
        for j in 0..n {
            let mut a = Token::new("footnote_anchor", "", 0);
            a.meta = Some(FnMeta { id: i, sub_id: j, label: item.label.clone() });
            tokens.push(a);
        }
        if let Some(p) = last_paragraph {
            tokens.push(p);
        }
        tokens.push(Token::new("footnote_close", "", -1));
    }
    tokens.push(Token::new("footnote_block_close", "", -1));
}
