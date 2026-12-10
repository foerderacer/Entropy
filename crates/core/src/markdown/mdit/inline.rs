//! Vorbild: markdown-it 14.3.2 lib/parser_inline.mjs, lib/rules_inline/*.mjs, lib/helpers/parse_link_label.mjs,
//! dazu die Inline-Regeln aus markdown-it-footnote 4.0.0 und src/logic/katex-plugin.js.
//!
//! Regelreihenfolge: text, linkify, newline, escape, math_display_inline, math_inline, backticks,
//! strikethrough, emphasis, link, image, footnote_inline, footnote_ref, autolink, html_inline, entity.
//! Danach: balance_pairs, strikethrough, emphasis, fragments_join.

use super::block::{parse_link_destination, parse_link_title};
use super::common::*;
use super::{linkify, mdurl, Env, Token};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Delimiter {
    pub marker: u32,
    pub length: usize,
    pub token: usize,
    pub end: i64,
    pub open: bool,
    pub close: bool,
}

/// `StateInline`
pub struct StateInline<'a> {
    pub src: &'a str,
    pub env: &'a mut Env,
    pub tokens: Vec<Token>,
    tokens_meta: Vec<Option<usize>>,
    pub pos: usize,
    pub pos_max: usize,
    pub level: i32,
    pub pending: String,
    pending_level: i32,
    cache: HashMap<usize, usize>,
    /// Index in `arena` der aktuellen Begrenzerliste
    delimiters: usize,
    prev_delimiters: Vec<usize>,
    arena: Vec<Vec<Delimiter>>,
    backticks: HashMap<usize, usize>,
    backticks_scanned: bool,
    pub link_level: i32,
}

impl<'a> StateInline<'a> {
    pub fn new(src: &'a str, env: &'a mut Env) -> Self {
        StateInline {
            src,
            env,
            tokens: Vec::new(),
            tokens_meta: Vec::new(),
            pos: 0,
            pos_max: src.len(),
            level: 0,
            pending: String::new(),
            pending_level: 0,
            cache: HashMap::new(),
            delimiters: 0,
            prev_delimiters: Vec::new(),
            arena: vec![Vec::new()],
            backticks: HashMap::new(),
            backticks_scanned: false,
            link_level: 0,
        }
    }

    #[inline]
    pub fn ch(&self, pos: usize) -> u32 {
        byte_at(self.src, pos)
    }

    pub fn push_pending(&mut self) {
        let mut t = Token::new("text", "", 0);
        t.content = std::mem::take(&mut self.pending);
        t.level = self.pending_level;
        self.tokens.push(t);
    }

    /// `push` -> Index des Tokens
    pub fn push(&mut self, ty: &'static str, tag: &'static str, nesting: i32) -> usize {
        if !self.pending.is_empty() {
            self.push_pending();
        }
        let mut token = Token::new(ty, tag, nesting);
        let mut meta = None;
        if nesting < 0 {
            self.level -= 1;
            self.delimiters = self.prev_delimiters.pop().unwrap_or(self.delimiters);
        }
        token.level = self.level;
        if nesting > 0 {
            self.level += 1;
            self.prev_delimiters.push(self.delimiters);
            self.arena.push(Vec::new());
            self.delimiters = self.arena.len() - 1;
            meta = Some(self.delimiters);
        }
        self.pending_level = self.level;
        self.tokens.push(token);
        self.tokens_meta.push(meta);
        self.tokens.len() - 1
    }

    /// `scanDelims(start, canSplitWord)` -> (can_open, can_close, length)
    pub fn scan_delims(&self, start: usize, can_split_word: bool) -> (bool, bool, usize) {
        let max = self.pos_max;
        let marker = self.ch(start);
        let last_char = if start == 0 { 0x20 } else { char_before(self.src, start).map_or(0xFFFD, |c| c as u32) };
        let mut pos = start;
        while pos < max && self.ch(pos) == marker {
            pos += 1;
        }
        let count = pos - start;
        let next_char = if pos < max { char_at(self.src, pos).map_or(0xFFFD, |c| c as u32) } else { 0x20 };
        let punct = |c: u32| is_md_ascii_punct(c) || char::from_u32(c).is_some_and(is_punct_char);
        let is_last_punct = punct(last_char);
        let is_next_punct = punct(next_char);
        let is_last_ws = is_white_space(last_char);
        let is_next_ws = is_white_space(next_char);
        let left = !is_next_ws && (!is_next_punct || is_last_ws || is_last_punct);
        let right = !is_last_ws && (!is_last_punct || is_next_ws || is_next_punct);
        let can_open = left && (can_split_word || !right || is_last_punct);
        let can_close = right && (can_split_word || !left || is_next_punct);
        (can_open, can_close, count)
    }

    fn delims(&mut self) -> &mut Vec<Delimiter> {
        let d = self.delimiters;
        &mut self.arena[d]
    }
}

#[derive(Clone, Copy)]
enum IRule {
    Text,
    Linkify,
    Newline,
    Escape,
    MathDisplayInline,
    MathInline,
    Backticks,
    Strikethrough,
    Emphasis,
    Link,
    Image,
    FootnoteInline,
    FootnoteRef,
    Autolink,
    HtmlInline,
    Entity,
}
use IRule::*;
const RULES: &[IRule] = &[
    Text, Linkify, Newline, Escape, MathDisplayInline, MathInline, Backticks, Strikethrough, Emphasis, Link, Image,
    FootnoteInline, FootnoteRef, Autolink, HtmlInline, Entity,
];

fn run(r: IRule, st: &mut StateInline, silent: bool) -> bool {
    match r {
        Text => text(st, silent),
        Linkify => linkify_rule(st, silent),
        Newline => newline(st, silent),
        Escape => escape(st, silent),
        MathDisplayInline => crate::markdown::katex::math_display_inline(st, silent),
        MathInline => crate::markdown::katex::math_inline(st, silent),
        Backticks => backticks(st, silent),
        Strikethrough => strikethrough(st, silent),
        Emphasis => emphasis(st, silent),
        Link => link(st, silent),
        Image => image(st, silent),
        FootnoteInline => crate::markdown::footnote::footnote_inline(st, silent),
        FootnoteRef => crate::markdown::footnote::footnote_ref(st, silent),
        Autolink => autolink(st, silent),
        HtmlInline => html_inline(st, silent),
        Entity => entity(st, silent),
    }
}

/// `skipToken`
pub fn skip_token(st: &mut StateInline) {
    let pos = st.pos;
    if let Some(p) = st.cache.get(&pos) {
        st.pos = *p;
        return;
    }
    let mut ok = false;
    if st.level < 100 {
        for r in RULES {
            st.level += 1;
            ok = run(*r, st, true);
            st.level -= 1;
            if ok {
                break;
            }
        }
    } else {
        st.pos = st.pos_max;
    }
    if !ok {
        st.pos += char_len_at(st.src, st.pos);
    }
    st.cache.insert(pos, st.pos);
}

/// `tokenize`
pub fn tokenize(st: &mut StateInline) {
    let end = st.pos_max;
    while st.pos < end {
        let mut ok = false;
        if st.level < 100 {
            for r in RULES {
                if run(*r, st, false) {
                    ok = true;
                    break;
                }
            }
        }
        if ok {
            if st.pos >= end {
                break;
            }
            continue;
        }
        let l = char_len_at(st.src, st.pos);
        st.pending.push_str(slice(st.src, st.pos, st.pos + l));
        st.pos += l;
    }
    if !st.pending.is_empty() {
        st.push_pending();
    }
}

/// `ParserInline.parse` -> Tokens
pub fn parse(src: &str, env: &mut Env) -> Vec<Token> {
    let mut st = StateInline::new(src, env);
    tokenize(&mut st);
    balance_pairs(&mut st);
    strikethrough_post(&mut st);
    emphasis_post(&mut st);
    fragments_join(&mut st);
    st.tokens
}

/// helpers/parse_link_label.mjs
pub fn parse_link_label(st: &mut StateInline, start: usize, disable_nested: bool) -> Option<usize> {
    let max = st.pos_max;
    let old_pos = st.pos;
    st.pos = start + 1;
    let mut level = 1;
    let mut found = false;
    while st.pos < max {
        let marker = st.ch(st.pos);
        if marker == 0x5D {
            level -= 1;
            if level == 0 {
                found = true;
                break;
            }
        }
        let prev_pos = st.pos;
        skip_token(st);
        if marker == 0x5B {
            if prev_pos == st.pos - 1 {
                level += 1;
            } else if disable_nested {
                st.pos = old_pos;
                return None;
            }
        }
    }
    let label_end = if found { Some(st.pos) } else { None };
    st.pos = old_pos;
    label_end
}

// ---------------------------------------------------------------- Regeln

fn is_terminator_char(ch: u32) -> bool {
    matches!(
        ch,
        0x0A | 0x21 | 0x23 | 0x24 | 0x25 | 0x26 | 0x2A | 0x2B | 0x2D | 0x3A | 0x3C | 0x3D | 0x3E | 0x40 | 0x5B | 0x5C
            | 0x5D | 0x5E | 0x5F | 0x60 | 0x7B | 0x7D | 0x7E
    )
}

fn text(st: &mut StateInline, silent: bool) -> bool {
    let mut pos = st.pos;
    while pos < st.pos_max && !is_terminator_char(st.ch(pos)) {
        pos += 1;
    }
    if pos == st.pos {
        return false;
    }
    if !silent {
        st.pending.push_str(slice(st.src, st.pos, pos));
    }
    st.pos = pos;
    true
}

fn linkify_rule(st: &mut StateInline, silent: bool) -> bool {
    if st.link_level > 0 {
        return false;
    }
    let pos = st.pos;
    let max = st.pos_max;
    if pos + 3 > max {
        return false;
    }
    if st.ch(pos) != 0x3A || st.ch(pos + 1) != 0x2F || st.ch(pos + 2) != 0x2F {
        return false;
    }
    let proto_min = pos - 10.min(st.pending.len()).min(pos);
    let mut proto_start = pos;
    let is_scheme = |c: u32| {
        (0x41..=0x5A).contains(&c) || (0x61..=0x7A).contains(&c) || (0x30..=0x39).contains(&c) || matches!(c, 0x2B | 0x2D | 0x2E)
    };
    while proto_start > proto_min && is_scheme(st.ch(proto_start - 1)) {
        proto_start -= 1;
    }
    let c0 = st.ch(proto_start);
    if proto_start == pos || !((0x41..=0x5A).contains(&c0) || (0x61..=0x7A).contains(&c0)) {
        return false;
    }
    let proto_len = pos - proto_start;
    let Some(link) = linkify::match_at_start(&st.src[proto_start..]) else { return false };
    let mut url = link.url;
    if url.len() <= proto_len {
        return false;
    }
    let trimmed = url.trim_end_matches('*').len();
    url.truncate(trimmed);
    let full_url = mdurl::normalize_link(&url);
    if !crate::markdown::validate_link(&full_url) {
        return false;
    }
    if !silent {
        let keep = st.pending.len().saturating_sub(proto_len);
        st.pending.truncate(keep);
        let o = st.push("link_open", "a", 1);
        st.tokens[o].attrs = vec![("href".into(), full_url)];
        st.tokens[o].markup = "linkify".into();
        st.tokens[o].info = "auto".into();
        let t = st.push("text", "", 0);
        st.tokens[t].content = mdurl::normalize_link_text(&url);
        let c = st.push("link_close", "a", -1);
        st.tokens[c].markup = "linkify".into();
        st.tokens[c].info = "auto".into();
    }
    st.pos += url.len() - proto_len;
    true
}

fn newline(st: &mut StateInline, silent: bool) -> bool {
    let mut pos = st.pos;
    if st.ch(pos) != 0x0A {
        return false;
    }
    let max = st.pos_max;
    if !silent {
        let p = st.pending.as_bytes();
        let n = p.len();
        if n >= 1 && p[n - 1] == b' ' {
            if n >= 2 && p[n - 2] == b' ' {
                let mut ws = n - 2;
                while ws >= 1 && p[ws - 1] == b' ' {
                    ws -= 1;
                }
                st.pending.truncate(ws);
                st.push("hardbreak", "br", 0);
            } else {
                st.pending.truncate(n - 1);
                st.push("softbreak", "br", 0);
            }
        } else {
            st.push("softbreak", "br", 0);
        }
    }
    pos += 1;
    while pos < max && is_space(st.ch(pos)) {
        pos += 1;
    }
    st.pos = pos;
    true
}

fn escape(st: &mut StateInline, silent: bool) -> bool {
    let mut pos = st.pos;
    let max = st.pos_max;
    if st.ch(pos) != 0x5C {
        return false;
    }
    pos += 1;
    if pos >= max {
        return false;
    }
    let ch1 = st.ch(pos);
    if ch1 == 0x0A {
        if !silent {
            st.push("hardbreak", "br", 0);
        }
        pos += 1;
        while pos < max && is_space(st.ch(pos)) {
            pos += 1;
        }
        st.pos = pos;
        return true;
    }
    if ch1 == 0x20 {
        if !silent {
            let t = st.push("text_special", "", 0);
            st.tokens[t].content = "\\".into();
            st.tokens[t].markup = "\\".into();
            st.tokens[t].info = "escape".into();
        }
        st.pos = pos;
        return true;
    }
    let l = char_len_at(st.src, pos);
    let escaped = slice(st.src, pos, pos + l).to_string();
    let orig = format!("\\{escaped}");
    if !silent {
        let esc = b"\\!\"#$%&'()*+,./:;<=>?@[]^_`{|}~-";
        let t = st.push("text_special", "", 0);
        st.tokens[t].content = if ch1 < 128 && esc.contains(&(ch1 as u8)) { escaped } else { orig.clone() };
        st.tokens[t].markup = orig;
        st.tokens[t].info = "escape".into();
    }
    st.pos = pos + l;
    true
}

fn backticks(st: &mut StateInline, silent: bool) -> bool {
    let mut pos = st.pos;
    if st.ch(pos) != 0x60 {
        return false;
    }
    let start = pos;
    pos += 1;
    let max = st.pos_max;
    while pos < max && st.ch(pos) == 0x60 {
        pos += 1;
    }
    let marker = slice(st.src, start, pos).to_string();
    let opener_len = marker.len();
    if st.backticks_scanned && st.backticks.get(&opener_len).copied().unwrap_or(0) <= start {
        if !silent {
            st.pending.push_str(&marker);
        }
        st.pos += opener_len;
        return true;
    }
    let mut match_end = pos;
    while let Some(off) = st.src.get(match_end..).and_then(|t| t.find('`')) {
        let match_start = match_end + off;
        match_end = match_start + 1;
        while match_end < max && st.ch(match_end) == 0x60 {
            match_end += 1;
        }
        let closer_len = match_end - match_start;
        if closer_len == opener_len {
            if !silent {
                let raw = slice(st.src, pos, match_start).replace('\n', " ");
                // .replace(/^ (.+) $/, '$1')
                let content = if raw.len() >= 3
                    && raw.starts_with(' ')
                    && raw.ends_with(' ')
                    && !raw[1..raw.len() - 1].chars().any(|c| matches!(c, '\r' | '\u{2028}' | '\u{2029}'))
                {
                    raw[1..raw.len() - 1].to_string()
                } else {
                    raw
                };
                let t = st.push("code_inline", "code", 0);
                st.tokens[t].markup = marker;
                st.tokens[t].content = content;
            }
            st.pos = match_end;
            return true;
        }
        st.backticks.insert(closer_len, match_start);
    }
    st.backticks_scanned = true;
    if !silent {
        st.pending.push_str(&marker);
    }
    st.pos += opener_len;
    true
}

fn strikethrough(st: &mut StateInline, silent: bool) -> bool {
    let start = st.pos;
    let marker = st.ch(start);
    if silent {
        return false;
    }
    if marker != 0x7E {
        return false;
    }
    let (can_open, can_close, length) = st.scan_delims(st.pos, true);
    let mut len = length;
    if len < 2 {
        return false;
    }
    if len % 2 == 1 {
        let t = st.push("text", "", 0);
        st.tokens[t].content = "~".into();
        len -= 1;
    }
    let mut i = 0;
    while i < len {
        let t = st.push("text", "", 0);
        st.tokens[t].content = "~~".into();
        let token = st.tokens.len() - 1;
        st.delims().push(Delimiter { marker, length: 0, token, end: -1, open: can_open, close: can_close });
        i += 2;
    }
    st.pos += length;
    true
}

fn emphasis(st: &mut StateInline, silent: bool) -> bool {
    let start = st.pos;
    let marker = st.ch(start);
    if silent {
        return false;
    }
    if marker != 0x5F && marker != 0x2A {
        return false;
    }
    let (can_open, can_close, length) = st.scan_delims(st.pos, marker == 0x2A);
    for _ in 0..length {
        let t = st.push("text", "", 0);
        st.tokens[t].content = (marker as u8 as char).to_string();
        let token = st.tokens.len() - 1;
        st.delims().push(Delimiter { marker, length, token, end: -1, open: can_open, close: can_close });
    }
    st.pos += length;
    true
}

fn link(st: &mut StateInline, silent: bool) -> bool {
    let mut href = String::new();
    let mut title = String::new();
    let mut parse_reference = true;
    if st.ch(st.pos) != 0x5B {
        return false;
    }
    let old_pos = st.pos;
    let max = st.pos_max;
    let label_start = st.pos + 1;
    let Some(label_end) = parse_link_label(st, st.pos, true) else { return false };
    let mut pos = label_end + 1;
    if pos < max && st.ch(pos) == 0x28 {
        parse_reference = false;
        pos += 1;
        while pos < max {
            let code = st.ch(pos);
            if !is_space(code) && code != 0x0A {
                break;
            }
            pos += 1;
        }
        if pos >= max {
            return false;
        }
        let res = parse_link_destination(st.src, pos, st.pos_max);
        if res.ok {
            href = mdurl::normalize_link(&res.s);
            if crate::markdown::validate_link(&href) {
                pos = res.pos;
            } else {
                href = String::new();
            }
            let start = pos;
            while pos < max {
                let code = st.ch(pos);
                if !is_space(code) && code != 0x0A {
                    break;
                }
                pos += 1;
            }
            let res = parse_link_title(st.src, pos, st.pos_max, None);
            if pos < max && start != pos && res.ok {
                title = res.s;
                pos = res.pos;
                while pos < max {
                    let code = st.ch(pos);
                    if !is_space(code) && code != 0x0A {
                        break;
                    }
                    pos += 1;
                }
            }
        }
        if pos >= max || st.ch(pos) != 0x29 {
            parse_reference = true;
        }
        pos += 1;
    }
    if parse_reference {
        if st.env.references.is_none() {
            return false;
        }
        let mut label: Option<String> = None;
        if pos < max && st.ch(pos) == 0x5B {
            let start = pos + 1;
            match parse_link_label(st, pos, false) {
                Some(p) => {
                    label = Some(slice(st.src, start, p).to_string());
                    pos = p + 1;
                }
                None => pos = label_end + 1,
            }
        } else {
            pos = label_end + 1;
        }
        let label = label.filter(|l| !l.is_empty()).unwrap_or_else(|| slice(st.src, label_start, label_end).to_string());
        let r = st.env.references.as_ref().and_then(|m| m.get(&normalize_reference(&label))).cloned();
        let Some(r) = r else {
            st.pos = old_pos;
            return false;
        };
        href = r.href;
        title = r.title;
    }
    if !silent {
        st.pos = label_start;
        st.pos_max = label_end;
        let o = st.push("link_open", "a", 1);
        st.tokens[o].attrs = vec![("href".into(), href)];
        if !title.is_empty() {
            st.tokens[o].attrs.push(("title".into(), title));
        }
        st.link_level += 1;
        tokenize(st);
        st.link_level -= 1;
        st.push("link_close", "a", -1);
    }
    st.pos = pos;
    st.pos_max = max;
    true
}

fn image(st: &mut StateInline, silent: bool) -> bool {
    let mut href = String::new();
    let title;
    let old_pos = st.pos;
    let max = st.pos_max;
    if st.ch(st.pos) != 0x21 || st.ch(st.pos + 1) != 0x5B {
        return false;
    }
    let label_start = st.pos + 2;
    let Some(label_end) = parse_link_label(st, st.pos + 1, false) else { return false };
    let mut pos = label_end + 1;
    if pos < max && st.ch(pos) == 0x28 {
        pos += 1;
        while pos < max {
            let code = st.ch(pos);
            if !is_space(code) && code != 0x0A {
                break;
            }
            pos += 1;
        }
        if pos >= max {
            return false;
        }
        let res = parse_link_destination(st.src, pos, st.pos_max);
        if res.ok {
            href = mdurl::normalize_link(&res.s);
            if crate::markdown::validate_link(&href) {
                pos = res.pos;
            } else {
                href = String::new();
            }
        }
        let start = pos;
        while pos < max {
            let code = st.ch(pos);
            if !is_space(code) && code != 0x0A {
                break;
            }
            pos += 1;
        }
        let res = parse_link_title(st.src, pos, st.pos_max, None);
        if pos < max && start != pos && res.ok {
            title = res.s;
            pos = res.pos;
            while pos < max {
                let code = st.ch(pos);
                if !is_space(code) && code != 0x0A {
                    break;
                }
                pos += 1;
            }
        } else {
            title = String::new();
        }
        if pos >= max || st.ch(pos) != 0x29 {
            st.pos = old_pos;
            return false;
        }
        pos += 1;
    } else {
        if st.env.references.is_none() {
            return false;
        }
        let mut label: Option<String> = None;
        if pos < max && st.ch(pos) == 0x5B {
            let start = pos + 1;
            match parse_link_label(st, pos, false) {
                Some(p) => {
                    label = Some(slice(st.src, start, p).to_string());
                    pos = p + 1;
                }
                None => pos = label_end + 1,
            }
        } else {
            pos = label_end + 1;
        }
        let label = label.filter(|l| !l.is_empty()).unwrap_or_else(|| slice(st.src, label_start, label_end).to_string());
        let r = st.env.references.as_ref().and_then(|m| m.get(&normalize_reference(&label))).cloned();
        let Some(r) = r else {
            st.pos = old_pos;
            return false;
        };
        href = r.href;
        title = r.title;
    }
    if !silent {
        let content = slice(st.src, label_start, label_end).to_string();
        let children = parse(&content, st.env);
        let t = st.push("image", "img", 0);
        let tok = &mut st.tokens[t];
        tok.attrs = vec![("src".into(), href), ("alt".into(), String::new())];
        tok.children = children;
        tok.content = content;
        if !title.is_empty() {
            tok.attrs.push(("title".into(), title));
        }
    }
    st.pos = pos;
    st.pos_max = max;
    true
}

fn is_email(url: &str) -> bool {
    // ^([a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*)$
    let Some((name, host)) = url.split_once('@') else { return false };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b)) {
        return false;
    }
    host.split('.').all(|label| {
        let b = label.as_bytes();
        !b.is_empty()
            && b.len() <= 63
            && b[0].is_ascii_alphanumeric()
            && b[b.len() - 1].is_ascii_alphanumeric()
            && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
    })
}

fn is_autolink(url: &str) -> bool {
    // ^([a-zA-Z][a-zA-Z0-9+.-]{1,31}):([^<>\x00-\x20]*)$
    let Some(colon) = url.find(':') else { return false };
    let scheme = url[..colon].as_bytes();
    if scheme.len() < 2 || scheme.len() > 32 || !scheme[0].is_ascii_alphabetic() {
        return false;
    }
    if !scheme[1..].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-')) {
        return false;
    }
    url[colon + 1..].bytes().all(|c| c > 0x20 && c != b'<' && c != b'>')
}

fn autolink(st: &mut StateInline, silent: bool) -> bool {
    let mut pos = st.pos;
    if st.ch(pos) != 0x3C {
        return false;
    }
    let start = st.pos;
    let max = st.pos_max;
    loop {
        pos += 1;
        if pos >= max {
            return false;
        }
        let ch = st.ch(pos);
        if ch == 0x3C {
            return false;
        }
        if ch == 0x3E {
            break;
        }
    }
    let url = slice(st.src, start + 1, pos).to_string();
    let full = if is_autolink(&url) {
        mdurl::normalize_link(&url)
    } else if is_email(&url) {
        mdurl::normalize_link(&format!("mailto:{url}"))
    } else {
        return false;
    };
    if !crate::markdown::validate_link(&full) {
        return false;
    }
    if !silent {
        let o = st.push("link_open", "a", 1);
        st.tokens[o].attrs = vec![("href".into(), full)];
        st.tokens[o].markup = "autolink".into();
        st.tokens[o].info = "auto".into();
        let t = st.push("text", "", 0);
        st.tokens[t].content = mdurl::normalize_link_text(&url);
        let c = st.push("link_close", "a", -1);
        st.tokens[c].markup = "autolink".into();
        st.tokens[c].info = "auto".into();
    }
    st.pos += url.len() + 2;
    true
}

/// `/^<a[>\s]/i`
pub fn is_link_open(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0] == b'<' && (b[1] | 0x20) == b'a' && (b[2] == b'>' || char_at(s, 2).is_some_and(is_js_space))
}
/// `/^<\/a\s*>/i`
pub fn is_link_close(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 4 || b[0] != b'<' || b[1] != b'/' || (b[2] | 0x20) != b'a' {
        return false;
    }
    let rest = s[3..].trim_start_matches(is_js_space);
    rest.starts_with('>')
}

fn html_inline(st: &mut StateInline, silent: bool) -> bool {
    let max = st.pos_max;
    let pos = st.pos;
    if st.ch(pos) != 0x3C || pos + 2 >= max {
        return false;
    }
    let ch = st.ch(pos + 1);
    let lc = ch | 0x20;
    if ch != 0x21 && ch != 0x3F && ch != 0x2F && !(0x61..=0x7a).contains(&lc) {
        return false;
    }
    let Some(m) = html_tag_re().find(&st.src[pos..]) else { return false };
    let len = m.end();
    if !silent {
        let content = st.src[pos..pos + len].to_string();
        let t = st.push("html_inline", "", 0);
        if is_link_open(&content) {
            st.link_level += 1;
        }
        if is_link_close(&content) {
            st.link_level -= 1;
        }
        st.tokens[t].content = content;
    }
    st.pos += len;
    true
}

fn entity(st: &mut StateInline, silent: bool) -> bool {
    let pos = st.pos;
    let max = st.pos_max;
    if st.ch(pos) != 0x26 || pos + 1 >= max {
        return false;
    }
    let b = st.src.as_bytes();
    if st.ch(pos + 1) == 0x23 {
        // ^&#((?:x[a-f0-9]{1,6}|[0-9]{1,7}));  (i)
        let mut j = pos + 2;
        let hex = b.get(j).is_some_and(|c| (c | 0x20) == b'x');
        if hex {
            j += 1;
        }
        let ds = j;
        while j < b.len() && (if hex { b[j].is_ascii_hexdigit() } else { b[j].is_ascii_digit() }) {
            j += 1;
        }
        let n = j - ds;
        let ok_len = if hex { (1..=6).contains(&n) } else { (1..=7).contains(&n) };
        if ok_len && b.get(j) == Some(&b';') {
            if !silent {
                let digits = &st.src[ds..j];
                let code = if hex { u32::from_str_radix(digits, 16) } else { digits.parse() }.unwrap_or(0);
                let t = st.push("text_special", "", 0);
                st.tokens[t].content = if is_valid_entity_code(code) { from_code_point(code) } else { from_code_point(0xFFFD) };
                st.tokens[t].markup = st.src[pos..=j].to_string();
                st.tokens[t].info = "entity".into();
            }
            st.pos += j + 1 - pos;
            return true;
        }
    } else {
        // ^&([a-z][a-z0-9]{1,31});  (i)
        let mut j = pos + 1;
        if b.get(j).is_some_and(u8::is_ascii_alphabetic) {
            j += 1;
            let rs = j;
            while j < b.len() && b[j].is_ascii_alphanumeric() && j - rs < 31 {
                j += 1;
            }
            if j - rs >= 1 && b.get(j) == Some(&b';') {
                let m = &st.src[pos..=j];
                let decoded = decode_html_strict(m);
                if decoded != m {
                    if !silent {
                        let m = m.to_string();
                        let t = st.push("text_special", "", 0);
                        st.tokens[t].content = decoded;
                        st.tokens[t].markup = m;
                        st.tokens[t].info = "entity".into();
                    }
                    st.pos += j + 1 - pos;
                    return true;
                }
            }
        }
    }
    false
}

// ---------------------------------------------------------------- Nachbearbeitung

fn process_delimiters(d: &mut [Delimiter]) {
    let max = d.len();
    if max == 0 {
        return;
    }
    let mut openers_bottom: HashMap<u32, [i64; 6]> = HashMap::new();
    let mut header_idx = 0usize;
    let mut last_token_idx: i64 = -2;
    let mut jumps: Vec<i64> = Vec::with_capacity(max);
    for closer_idx in 0..max {
        jumps.push(0);
        if d[header_idx].marker != d[closer_idx].marker || last_token_idx != d[closer_idx].token as i64 - 1 {
            header_idx = closer_idx;
        }
        last_token_idx = d[closer_idx].token as i64;
        if !d[closer_idx].close {
            continue;
        }
        let marker = d[closer_idx].marker;
        let ob = openers_bottom.entry(marker).or_insert([-1; 6]);
        let slot = (if d[closer_idx].open { 3 } else { 0 }) + d[closer_idx].length % 3;
        let min_opener_idx = ob[slot];
        let mut opener_idx: i64 = header_idx as i64 - jumps[header_idx] - 1;
        let mut new_min_opener_idx = opener_idx;
        while opener_idx > min_opener_idx {
            let oi = opener_idx as usize;
            let opener = d[oi];
            if opener.marker == marker && opener.open && opener.end < 0 {
                let closer = d[closer_idx];
                let mut is_odd_match = false;
                if (opener.close || closer.open)
                    && (opener.length + closer.length) % 3 == 0
                    && (opener.length % 3 != 0 || closer.length % 3 != 0)
                {
                    is_odd_match = true;
                }
                if !is_odd_match {
                    let last_jump = if oi > 0 && !d[oi - 1].open { jumps[oi - 1] + 1 } else { 0 };
                    jumps[closer_idx] = closer_idx as i64 - opener_idx + last_jump;
                    jumps[oi] = last_jump;
                    d[closer_idx].open = false;
                    d[oi].end = closer_idx as i64;
                    d[oi].close = false;
                    new_min_opener_idx = -1;
                    last_token_idx = -2;
                    break;
                }
            }
            opener_idx -= jumps[oi] + 1;
        }
        if new_min_opener_idx != -1 {
            let slot = (if d[closer_idx].open { 3 } else { 0 }) + d[closer_idx].length % 3;
            openers_bottom.get_mut(&marker).expect("ob")[slot] = new_min_opener_idx;
        }
    }
}

fn meta_lists(st: &StateInline) -> Vec<usize> {
    let mut v = vec![st.delimiters];
    v.extend(st.tokens_meta.iter().flatten().copied());
    v
}

fn balance_pairs(st: &mut StateInline) {
    for a in meta_lists(st) {
        process_delimiters(&mut st.arena[a]);
    }
}

fn strike_post_one(st: &mut StateInline, a: usize) {
    let delims = st.arena[a].clone();
    let mut lone = Vec::new();
    for sd in &delims {
        if sd.marker != 0x7E || sd.end == -1 {
            continue;
        }
        let ed = delims[sd.end as usize];
        let t = &mut st.tokens[sd.token];
        t.ty = "s_open";
        t.tag = "s";
        t.nesting = 1;
        t.markup = "~~".into();
        t.content.clear();
        let t = &mut st.tokens[ed.token];
        t.ty = "s_close";
        t.tag = "s";
        t.nesting = -1;
        t.markup = "~~".into();
        t.content.clear();
        if st.tokens[ed.token - 1].ty == "text" && st.tokens[ed.token - 1].content == "~" {
            lone.push(ed.token - 1);
        }
    }
    while let Some(i) = lone.pop() {
        let mut j = i + 1;
        while j < st.tokens.len() && st.tokens[j].ty == "s_close" {
            j += 1;
        }
        j -= 1;
        if i != j {
            st.tokens.swap(i, j);
        }
    }
}

fn strikethrough_post(st: &mut StateInline) {
    for a in meta_lists(st) {
        strike_post_one(st, a);
    }
}

fn emph_post_one(st: &mut StateInline, a: usize) {
    let d = st.arena[a].clone();
    let mut i = d.len() as i64 - 1;
    while i >= 0 {
        let iu = i as usize;
        let sd = d[iu];
        if (sd.marker != 0x5F && sd.marker != 0x2A) || sd.end == -1 {
            i -= 1;
            continue;
        }
        let ed = d[sd.end as usize];
        let is_strong = iu > 0
            && d[iu - 1].end == sd.end + 1
            && d[iu - 1].marker == sd.marker
            && d[iu - 1].token + 1 == sd.token
            && d[(sd.end + 1) as usize].token == ed.token + 1;
        let ch = (sd.marker as u8 as char).to_string();
        let t = &mut st.tokens[sd.token];
        t.ty = if is_strong { "strong_open" } else { "em_open" };
        t.tag = if is_strong { "strong" } else { "em" };
        t.nesting = 1;
        t.markup = if is_strong { ch.repeat(2) } else { ch.clone() };
        t.content.clear();
        let t = &mut st.tokens[ed.token];
        t.ty = if is_strong { "strong_close" } else { "em_close" };
        t.tag = if is_strong { "strong" } else { "em" };
        t.nesting = -1;
        t.markup = if is_strong { ch.repeat(2) } else { ch };
        t.content.clear();
        if is_strong {
            st.tokens[d[iu - 1].token].content.clear();
            st.tokens[d[(sd.end + 1) as usize].token].content.clear();
            i -= 1;
        }
        i -= 1;
    }
}

fn emphasis_post(st: &mut StateInline) {
    for a in meta_lists(st) {
        emph_post_one(st, a);
    }
}

fn fragments_join(st: &mut StateInline) {
    let tokens = std::mem::take(&mut st.tokens);
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut level = 0;
    for mut t in tokens {
        if t.nesting < 0 {
            level -= 1;
        }
        t.level = level;
        if t.nesting > 0 {
            level += 1;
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
    st.tokens = out;
}
