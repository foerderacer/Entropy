//! Vorbild: markdown-it 14.3.2 lib/parser_block.mjs, lib/rules_block/*.mjs, dazu die Blockregeln
//! aus markdown-it-footnote 4.0.0 (`footnote_def`) und src/logic/katex-plugin.js (`math_block`).
//!
//! Regelreihenfolge (wie nach `md.use(footnote)`, `md.use(katexPlugin)` in renderer.js):
//! table, code, fence, blockquote, math_block, hr, list, footnote_def, reference, html_block,
//! heading, lheading, paragraph.

use super::common::*;
use super::{mdurl, Env, Reference, Token};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule {
    Table,
    Code,
    Fence,
    Blockquote,
    MathBlock,
    Hr,
    List,
    FootnoteDef,
    Reference,
    HtmlBlock,
    Heading,
    LHeading,
    Paragraph,
}

use Rule::*;

const ALL: &[Rule] =
    &[Table, Code, Fence, Blockquote, MathBlock, Hr, List, FootnoteDef, Reference, HtmlBlock, Heading, LHeading, Paragraph];
/// `ruler.getRules('paragraph')` und `('reference')`
const TERM_PARAGRAPH: &[Rule] = &[Table, Fence, Blockquote, MathBlock, Hr, List, FootnoteDef, HtmlBlock, Heading];
/// `ruler.getRules('blockquote')`
const TERM_BLOCKQUOTE: &[Rule] = &[Fence, Blockquote, MathBlock, Hr, List, HtmlBlock, Heading];
/// `ruler.getRules('list')`
const TERM_LIST: &[Rule] = &[Fence, Blockquote, MathBlock, Hr];

/// `StateBlock`
pub struct StateBlock<'a> {
    pub src: &'a str,
    pub env: &'a mut Env,
    pub tokens: Vec<Token>,
    pub b_marks: Vec<usize>,
    pub e_marks: Vec<usize>,
    pub t_shift: Vec<usize>,
    pub s_count: Vec<i64>,
    pub bs_count: Vec<i64>,
    pub blk_indent: i64,
    pub line: usize,
    pub line_max: usize,
    pub tight: bool,
    pub list_indent: i64,
    pub parent_type: &'static str,
    pub level: i32,
}

impl<'a> StateBlock<'a> {
    pub fn new(src: &'a str, env: &'a mut Env) -> Self {
        let mut st = StateBlock {
            src,
            env,
            tokens: Vec::new(),
            b_marks: vec![],
            e_marks: vec![],
            t_shift: vec![],
            s_count: vec![],
            bs_count: vec![],
            blk_indent: 0,
            line: 0,
            line_max: 0,
            tight: false,
            list_indent: -1,
            parent_type: "root",
            level: 0,
        };
        let s = src.as_bytes();
        let len = s.len();
        let (mut start, mut indent, mut offset, mut indent_found) = (0usize, 0usize, 0i64, false);
        let mut pos = 0;
        while pos < len {
            let ch = s[pos];
            if !indent_found {
                if ch == b' ' || ch == b'\t' {
                    indent += 1;
                    if ch == b'\t' {
                        offset += 4 - offset % 4;
                    } else {
                        offset += 1;
                    }
                    pos += 1;
                    continue;
                } else {
                    indent_found = true;
                }
            }
            if ch == b'\n' || pos == len - 1 {
                if ch != b'\n' {
                    pos += 1;
                }
                st.b_marks.push(start);
                st.e_marks.push(pos);
                st.t_shift.push(indent);
                st.s_count.push(offset);
                st.bs_count.push(0);
                indent_found = false;
                indent = 0;
                offset = 0;
                start = pos + 1;
            }
            pos += 1;
        }
        st.b_marks.push(len);
        st.e_marks.push(len);
        st.t_shift.push(0);
        st.s_count.push(0);
        st.bs_count.push(0);
        st.line_max = st.b_marks.len() - 1;
        st
    }

    #[inline]
    pub fn ch(&self, pos: usize) -> u32 {
        byte_at(self.src, pos)
    }

    /// `push(type, tag, nesting)` -> Index des Tokens
    pub fn push(&mut self, ty: &'static str, tag: &'static str, nesting: i32) -> usize {
        let mut token = Token::new(ty, tag, nesting);
        token.block = true;
        if nesting < 0 {
            self.level -= 1;
        }
        token.level = self.level;
        if nesting > 0 {
            self.level += 1;
        }
        self.tokens.push(token);
        self.tokens.len() - 1
    }

    pub fn is_empty(&self, line: usize) -> bool {
        self.b_marks[line] + self.t_shift[line] >= self.e_marks[line]
    }

    pub fn skip_empty_lines(&self, mut from: usize) -> usize {
        while from < self.line_max {
            if self.b_marks[from] + self.t_shift[from] < self.e_marks[from] {
                break;
            }
            from += 1;
        }
        from
    }

    pub fn skip_spaces(&self, mut pos: usize) -> usize {
        while pos < self.src.len() && is_space(self.ch(pos)) {
            pos += 1;
        }
        pos
    }

    pub fn skip_spaces_back(&self, mut pos: usize, min: usize) -> usize {
        if pos <= min {
            return pos;
        }
        while pos > min {
            pos -= 1;
            if !is_space(self.ch(pos)) {
                return pos + 1;
            }
        }
        pos
    }

    pub fn skip_chars(&self, mut pos: usize, code: u32) -> usize {
        while pos < self.src.len() && self.ch(pos) == code {
            pos += 1;
        }
        pos
    }

    pub fn skip_chars_back(&self, mut pos: usize, code: u32, min: usize) -> usize {
        if pos <= min {
            return pos;
        }
        while pos > min {
            pos -= 1;
            if code != self.ch(pos) {
                return pos + 1;
            }
        }
        pos
    }

    /// `getLines(begin, end, indent, keepLastLF)`
    pub fn get_lines(&self, begin: usize, end: usize, indent: i64, keep_last_lf: bool) -> String {
        if begin >= end {
            return String::new();
        }
        let mut out = String::new();
        for line in begin..end {
            let mut line_indent: i64 = 0;
            let line_start = self.b_marks[line];
            let mut first = line_start;
            let last = if line + 1 < end || keep_last_lf { self.e_marks[line] + 1 } else { self.e_marks[line] };
            let last = last.min(self.src.len());
            while first < last && line_indent < indent {
                let ch = self.ch(first);
                if is_space(ch) {
                    if ch == 0x09 {
                        line_indent += 4 - (line_indent + self.bs_count[line]) % 4;
                    } else {
                        line_indent += 1;
                    }
                } else if first - line_start < self.t_shift[line] {
                    line_indent += 1;
                } else {
                    break;
                }
                first += 1;
            }
            if line_indent > indent {
                for _ in 0..(line_indent - indent) {
                    out.push(' ');
                }
            }
            out.push_str(slice(self.src, first, last));
        }
        out
    }

    fn line_text(&self, line: usize) -> &'a str {
        slice(self.src, self.b_marks[line] + self.t_shift[line], self.e_marks[line])
    }
}

/// Blockregel ausfuehren
fn run(rule: Rule, st: &mut StateBlock, start: usize, end: usize, silent: bool) -> bool {
    match rule {
        Table => table(st, start, end, silent),
        Code => code(st, start, end),
        Fence => fence(st, start, end, silent),
        Blockquote => blockquote(st, start, end, silent),
        MathBlock => crate::markdown::katex::math_block(st, start, end, silent),
        Hr => hr(st, start, silent),
        List => list(st, start, end, silent),
        FootnoteDef => crate::markdown::footnote::footnote_def(st, start, end, silent),
        Reference => reference(st, start, silent),
        HtmlBlock => html_block(st, start, end, silent),
        Heading => heading(st, start, silent),
        LHeading => lheading(st, start, end),
        Paragraph => paragraph(st, start, end),
    }
}

fn terminates(rules: &[Rule], st: &mut StateBlock, line: usize, end: usize) -> bool {
    rules.iter().any(|r| run(*r, st, line, end, true))
}

/// `ParserBlock.tokenize`
pub fn tokenize(st: &mut StateBlock, start_line: usize, end_line: usize) {
    let mut line = start_line;
    let mut has_empty_lines = false;
    while line < end_line {
        line = st.skip_empty_lines(line);
        st.line = line;
        if line >= end_line {
            break;
        }
        if st.s_count[line] < st.blk_indent {
            break;
        }
        if st.level >= 100 {
            st.line = end_line;
            break;
        }
        for r in ALL {
            if run(*r, st, line, end_line, false) {
                break;
            }
        }
        st.tight = !has_empty_lines;
        if st.line > 0 && st.is_empty(st.line - 1) {
            has_empty_lines = true;
        }
        line = st.line;
        if line < end_line && st.is_empty(line) {
            has_empty_lines = true;
            line += 1;
            st.line = line;
        }
    }
}

/// `ParserBlock.parse`
pub fn parse(src: &str, env: &mut Env) -> Vec<Token> {
    if src.is_empty() {
        return Vec::new();
    }
    let mut st = StateBlock::new(src, env);
    let max = st.line_max;
    tokenize(&mut st, 0, max);
    st.tokens
}

// ---------------------------------------------------------------- table

fn escaped_split(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut result = Vec::new();
    let mut is_escaped = false;
    let mut last_pos = 0;
    let mut current = String::new();
    for pos in 0..b.len() {
        let ch = b[pos];
        if ch == b'|' {
            if !is_escaped {
                result.push(current.clone() + &s[last_pos..pos]);
                current.clear();
                last_pos = pos + 1;
            } else {
                current.push_str(&s[last_pos..pos - 1]);
                last_pos = pos;
            }
        }
        is_escaped = ch == b'\\';
    }
    result.push(current + &s[last_pos..]);
    result
}

fn table(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    if start_line + 2 > end_line {
        return false;
    }
    let mut next_line = start_line + 1;
    if st.s_count[next_line] < st.blk_indent {
        return false;
    }
    if st.s_count[next_line] - st.blk_indent >= 4 {
        return false;
    }
    let mut pos = st.b_marks[next_line] + st.t_shift[next_line];
    if pos >= st.e_marks[next_line] {
        return false;
    }
    let first_ch = st.ch(pos);
    pos += 1;
    if first_ch != 0x7C && first_ch != 0x2D && first_ch != 0x3A {
        return false;
    }
    if pos >= st.e_marks[next_line] {
        return false;
    }
    let second_ch = st.ch(pos);
    pos += 1;
    if second_ch != 0x7C && second_ch != 0x2D && second_ch != 0x3A && !is_space(second_ch) {
        return false;
    }
    if first_ch == 0x2D && is_space(second_ch) {
        return false;
    }
    while pos < st.e_marks[next_line] {
        let ch = st.ch(pos);
        if ch != 0x7C && ch != 0x2D && ch != 0x3A && !is_space(ch) {
            return false;
        }
        pos += 1;
    }
    let line_text = st.line_text(start_line + 1);
    let columns: Vec<&str> = line_text.split('|').collect();
    let mut aligns: Vec<&'static str> = Vec::new();
    for (i, c) in columns.iter().enumerate() {
        let t = js_trim(c);
        if t.is_empty() {
            if i == 0 || i == columns.len() - 1 {
                continue;
            } else {
                return false;
            }
        }
        // ^:?-+:?$
        let tb = t.as_bytes();
        let inner = t.trim_start_matches(':');
        let inner = if inner.len() + 1 < t.len() { return false } else { inner };
        let core = inner.strip_suffix(':').unwrap_or(inner);
        if core.is_empty() || !core.bytes().all(|x| x == b'-') {
            return false;
        }
        if tb[tb.len() - 1] == b':' {
            aligns.push(if tb[0] == b':' { "center" } else { "right" });
        } else if tb[0] == b':' {
            aligns.push("left");
        } else {
            aligns.push("");
        }
    }
    let line_text = js_trim(st.line_text(start_line));
    if !line_text.contains('|') {
        return false;
    }
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    let mut columns = escaped_split(line_text);
    if columns.first().is_some_and(|c| c.is_empty()) {
        columns.remove(0);
    }
    if columns.last().is_some_and(|c| c.is_empty()) {
        columns.pop();
    }
    let column_count = columns.len();
    if column_count == 0 || column_count != aligns.len() {
        return false;
    }
    if silent {
        return true;
    }
    let old_parent_type = st.parent_type;
    st.parent_type = "table";

    let t_open = st.push("table_open", "table", 1);
    let i = st.push("thead_open", "thead", 1);
    st.tokens[i].map = Some([start_line, start_line + 1]);
    let i = st.push("tr_open", "tr", 1);
    st.tokens[i].map = Some([start_line, start_line + 1]);
    for (i, col) in columns.iter().enumerate() {
        let t = st.push("th_open", "th", 1);
        if !aligns[i].is_empty() {
            st.tokens[t].attrs = vec![("style".into(), format!("text-align:{}", aligns[i]))];
        }
        let il = st.push("inline", "", 0);
        st.tokens[il].content = js_trim(col).to_string();
        st.push("th_close", "th", -1);
    }
    st.push("tr_close", "tr", -1);
    st.push("thead_close", "thead", -1);

    let mut tbody: Option<usize> = None;
    let mut autocompleted: i64 = 0;
    next_line = start_line + 2;
    while next_line < end_line {
        if st.s_count[next_line] < st.blk_indent {
            break;
        }
        if terminates(TERM_BLOCKQUOTE, st, next_line, end_line) {
            break;
        }
        let lt = js_trim(st.line_text(next_line));
        if lt.is_empty() {
            break;
        }
        if st.s_count[next_line] - st.blk_indent >= 4 {
            break;
        }
        let mut cols = escaped_split(lt);
        if cols.first().is_some_and(|c| c.is_empty()) {
            cols.remove(0);
        }
        if cols.last().is_some_and(|c| c.is_empty()) {
            cols.pop();
        }
        autocompleted += column_count as i64 - cols.len() as i64;
        if autocompleted > 0x10000 {
            break;
        }
        if next_line == start_line + 2 {
            let t = st.push("tbody_open", "tbody", 1);
            tbody = Some(t);
        }
        let tr = st.push("tr_open", "tr", 1);
        st.tokens[tr].map = Some([next_line, next_line + 1]);
        for i in 0..column_count {
            let t = st.push("td_open", "td", 1);
            if !aligns[i].is_empty() {
                st.tokens[t].attrs = vec![("style".into(), format!("text-align:{}", aligns[i]))];
            }
            let il = st.push("inline", "", 0);
            st.tokens[il].content = cols.get(i).map(|c| js_trim(c).to_string()).unwrap_or_default();
            st.push("td_close", "td", -1);
        }
        st.push("tr_close", "tr", -1);
        next_line += 1;
    }
    if let Some(t) = tbody {
        st.push("tbody_close", "tbody", -1);
        st.tokens[t].map = Some([start_line + 2, next_line]);
    }
    st.push("table_close", "table", -1);
    st.tokens[t_open].map = Some([start_line, next_line]);
    st.parent_type = old_parent_type;
    st.line = next_line;
    true
}

// ---------------------------------------------------------------- code

fn code(st: &mut StateBlock, start_line: usize, end_line: usize) -> bool {
    if st.s_count[start_line] - st.blk_indent < 4 {
        return false;
    }
    let mut next_line = start_line + 1;
    let mut last = next_line;
    while next_line < end_line {
        if st.is_empty(next_line) {
            next_line += 1;
            continue;
        }
        if st.s_count[next_line] - st.blk_indent >= 4 {
            next_line += 1;
            last = next_line;
            continue;
        }
        break;
    }
    st.line = last;
    let content = st.get_lines(start_line, last, 4 + st.blk_indent, false) + "\n";
    let t = st.push("code_block", "code", 0);
    st.tokens[t].content = content;
    st.tokens[t].map = Some([start_line, st.line]);
    true
}

// ---------------------------------------------------------------- fence

fn fence(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let mut pos = st.b_marks[start_line] + st.t_shift[start_line];
    let mut max = st.e_marks[start_line];
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    if pos + 3 > max {
        return false;
    }
    let marker = st.ch(pos);
    if marker != 0x7E && marker != 0x60 {
        return false;
    }
    let mut mem = pos;
    pos = st.skip_chars(pos, marker);
    let len = pos - mem;
    if len < 3 {
        return false;
    }
    let markup = slice(st.src, mem, pos).to_string();
    let params = slice(st.src, pos, max).to_string();
    if marker == 0x60 && params.contains('`') {
        return false;
    }
    if silent {
        return true;
    }
    let mut next_line = start_line;
    let mut have_end_marker = false;
    loop {
        next_line += 1;
        if next_line >= end_line {
            break;
        }
        pos = st.b_marks[next_line] + st.t_shift[next_line];
        mem = pos;
        max = st.e_marks[next_line];
        if pos < max && st.s_count[next_line] < st.blk_indent {
            break;
        }
        if st.ch(pos) != marker {
            continue;
        }
        if st.s_count[next_line] - st.blk_indent >= 4 {
            continue;
        }
        pos = st.skip_chars(pos, marker);
        if pos - mem < len {
            continue;
        }
        pos = st.skip_spaces(pos);
        if pos < max {
            continue;
        }
        have_end_marker = true;
        break;
    }
    let indent = st.s_count[start_line];
    st.line = next_line + usize::from(have_end_marker);
    let content = st.get_lines(start_line + 1, next_line, indent, true);
    let t = st.push("fence", "code", 0);
    st.tokens[t].info = params;
    st.tokens[t].content = content;
    st.tokens[t].markup = markup;
    st.tokens[t].map = Some([start_line, st.line]);
    true
}

// ---------------------------------------------------------------- blockquote

fn blockquote(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let mut pos = st.b_marks[start_line] + st.t_shift[start_line];
    let mut max;
    let old_line_max = st.line_max;
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    if st.ch(pos) != 0x3E {
        return false;
    }
    if silent {
        return true;
    }
    let mut old_b_marks = Vec::new();
    let mut old_bs_count = Vec::new();
    let mut old_s_count = Vec::new();
    let mut old_t_shift = Vec::new();
    let old_parent_type = st.parent_type;
    st.parent_type = "blockquote";
    let mut last_line_empty = false;
    let mut next_line = start_line;
    while next_line < end_line {
        let is_outdented = st.s_count[next_line] < st.blk_indent;
        pos = st.b_marks[next_line] + st.t_shift[next_line];
        max = st.e_marks[next_line];
        if pos >= max {
            break;
        }
        let c = st.ch(pos);
        pos += 1;
        if c == 0x3E && !is_outdented {
            let mut initial = st.s_count[next_line] + 1;
            let space_after_marker;
            let mut adjust_tab = false;
            if st.ch(pos) == 0x20 {
                pos += 1;
                initial += 1;
                space_after_marker = true;
            } else if st.ch(pos) == 0x09 {
                space_after_marker = true;
                if (st.bs_count[next_line] + initial) % 4 == 3 {
                    pos += 1;
                    initial += 1;
                } else {
                    adjust_tab = true;
                }
            } else {
                space_after_marker = false;
            }
            let mut offset = initial;
            old_b_marks.push(st.b_marks[next_line]);
            st.b_marks[next_line] = pos;
            while pos < max {
                let ch = st.ch(pos);
                if is_space(ch) {
                    if ch == 0x09 {
                        offset += 4 - (offset + st.bs_count[next_line] + i64::from(adjust_tab)) % 4;
                    } else {
                        offset += 1;
                    }
                } else {
                    break;
                }
                pos += 1;
            }
            last_line_empty = pos >= max;
            old_bs_count.push(st.bs_count[next_line]);
            st.bs_count[next_line] = st.s_count[next_line] + 1 + i64::from(space_after_marker);
            old_s_count.push(st.s_count[next_line]);
            st.s_count[next_line] = offset - initial;
            old_t_shift.push(st.t_shift[next_line]);
            st.t_shift[next_line] = pos - st.b_marks[next_line];
            next_line += 1;
            continue;
        }
        if last_line_empty {
            break;
        }
        if terminates(TERM_BLOCKQUOTE, st, next_line, end_line) {
            st.line_max = next_line;
            if st.blk_indent != 0 {
                old_b_marks.push(st.b_marks[next_line]);
                old_bs_count.push(st.bs_count[next_line]);
                old_t_shift.push(st.t_shift[next_line]);
                old_s_count.push(st.s_count[next_line]);
                st.s_count[next_line] -= st.blk_indent;
            }
            break;
        }
        old_b_marks.push(st.b_marks[next_line]);
        old_bs_count.push(st.bs_count[next_line]);
        old_t_shift.push(st.t_shift[next_line]);
        old_s_count.push(st.s_count[next_line]);
        st.s_count[next_line] = -1;
        next_line += 1;
    }
    let old_indent = st.blk_indent;
    st.blk_indent = 0;
    let t_o = st.push("blockquote_open", "blockquote", 1);
    st.tokens[t_o].markup = ">".into();
    tokenize(st, start_line, next_line);
    let t_c = st.push("blockquote_close", "blockquote", -1);
    st.tokens[t_c].markup = ">".into();
    st.line_max = old_line_max;
    st.parent_type = old_parent_type;
    st.tokens[t_o].map = Some([start_line, st.line]);
    for i in 0..old_t_shift.len() {
        st.b_marks[i + start_line] = old_b_marks[i];
        st.t_shift[i + start_line] = old_t_shift[i];
        st.s_count[i + start_line] = old_s_count[i];
        st.bs_count[i + start_line] = old_bs_count[i];
    }
    st.blk_indent = old_indent;
    true
}

// ---------------------------------------------------------------- hr

fn hr(st: &mut StateBlock, start_line: usize, silent: bool) -> bool {
    let max = st.e_marks[start_line];
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    let mut pos = st.b_marks[start_line] + st.t_shift[start_line];
    let marker = st.ch(pos);
    pos += 1;
    if marker != 0x2A && marker != 0x2D && marker != 0x5F {
        return false;
    }
    let mut cnt = 1;
    while pos < max {
        let ch = st.ch(pos);
        pos += 1;
        if ch != marker && !is_space(ch) {
            return false;
        }
        if ch == marker {
            cnt += 1;
        }
    }
    if cnt < 3 {
        return false;
    }
    if silent {
        return true;
    }
    st.line = start_line + 1;
    let t = st.push("hr", "hr", 0);
    st.tokens[t].map = Some([start_line, st.line]);
    st.tokens[t].markup = (marker as u8 as char).to_string().repeat(cnt);
    true
}

// ---------------------------------------------------------------- list

fn skip_bullet_list_marker(st: &StateBlock, line: usize) -> Option<usize> {
    let max = st.e_marks[line];
    let mut pos = st.b_marks[line] + st.t_shift[line];
    let marker = st.ch(pos);
    pos += 1;
    if marker != 0x2A && marker != 0x2D && marker != 0x2B {
        return None;
    }
    if pos < max && !is_space(st.ch(pos)) {
        return None;
    }
    Some(pos)
}

fn skip_ordered_list_marker(st: &StateBlock, line: usize) -> Option<usize> {
    let start = st.b_marks[line] + st.t_shift[line];
    let max = st.e_marks[line];
    let mut pos = start;
    if pos + 1 >= max {
        return None;
    }
    let mut ch = st.ch(pos);
    pos += 1;
    if !(0x30..=0x39).contains(&ch) {
        return None;
    }
    loop {
        if pos >= max {
            return None;
        }
        ch = st.ch(pos);
        pos += 1;
        if (0x30..=0x39).contains(&ch) {
            if pos - start >= 10 {
                return None;
            }
            continue;
        }
        if ch == 0x29 || ch == 0x2e {
            break;
        }
        return None;
    }
    if pos < max && !is_space(st.ch(pos)) {
        return None;
    }
    Some(pos)
}

fn mark_tight_paragraphs(st: &mut StateBlock, idx: usize) {
    let level = st.level + 2;
    let l = st.tokens.len().saturating_sub(2);
    let mut i = idx + 2;
    while i < l {
        if st.tokens[i].level == level && st.tokens[i].ty == "paragraph_open" {
            st.tokens[i + 2].hidden = true;
            st.tokens[i].hidden = true;
            i += 2;
        }
        i += 1;
    }
}

fn list(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let mut next_line = start_line;
    let mut tight = true;
    if st.s_count[next_line] - st.blk_indent >= 4 {
        return false;
    }
    if st.list_indent >= 0 && st.s_count[next_line] - st.list_indent >= 4 && st.s_count[next_line] < st.blk_indent {
        return false;
    }
    let mut is_terminating_paragraph = false;
    if silent && st.parent_type == "paragraph" && st.s_count[next_line] >= st.blk_indent {
        is_terminating_paragraph = true;
    }
    let is_ordered;
    let mut marker_value: u64 = 0;
    let mut start = 0;
    let mut pos_after_marker;
    if let Some(p) = skip_ordered_list_marker(st, next_line) {
        pos_after_marker = p;
        is_ordered = true;
        start = st.b_marks[next_line] + st.t_shift[next_line];
        marker_value = slice(st.src, start, pos_after_marker - 1).parse().unwrap_or(0);
        if is_terminating_paragraph && marker_value != 1 {
            return false;
        }
    } else if let Some(p) = skip_bullet_list_marker(st, next_line) {
        pos_after_marker = p;
        is_ordered = false;
    } else {
        return false;
    }
    if is_terminating_paragraph && st.skip_spaces(pos_after_marker) >= st.e_marks[next_line] {
        return false;
    }
    if silent {
        return true;
    }
    let marker_char = st.ch(pos_after_marker - 1);
    let marker_str = (marker_char as u8 as char).to_string();
    let list_tok_idx = st.tokens.len();
    let list_tok = if is_ordered {
        let t = st.push("ordered_list_open", "ol", 1);
        if marker_value != 1 {
            st.tokens[t].attrs = vec![("start".into(), marker_value.to_string())];
        }
        t
    } else {
        st.push("bullet_list_open", "ul", 1)
    };
    st.tokens[list_tok].markup = marker_str.clone();
    let mut prev_empty_end = false;
    let old_parent_type = st.parent_type;
    st.parent_type = "list";
    while next_line < end_line {
        let mut pos = pos_after_marker;
        let max = st.e_marks[next_line];
        let initial = st.s_count[next_line] + pos_after_marker as i64 - (st.b_marks[next_line] + st.t_shift[next_line]) as i64;
        let mut offset = initial;
        while pos < max {
            let ch = st.ch(pos);
            if ch == 0x09 {
                offset += 4 - (offset + st.bs_count[next_line]) % 4;
            } else if ch == 0x20 {
                offset += 1;
            } else {
                break;
            }
            pos += 1;
        }
        let content_start = pos;
        let mut indent_after_marker = if content_start >= max { 1 } else { offset - initial };
        if indent_after_marker > 4 {
            indent_after_marker = 1;
        }
        let indent = initial + indent_after_marker;
        let item = st.push("list_item_open", "li", 1);
        st.tokens[item].markup = marker_str.clone();
        if is_ordered {
            st.tokens[item].info = slice(st.src, start, pos_after_marker - 1).to_string();
        }
        let old_tight = st.tight;
        let old_t_shift = st.t_shift[next_line];
        let old_s_count = st.s_count[next_line];
        let old_list_indent = st.list_indent;
        st.list_indent = st.blk_indent;
        st.blk_indent = indent;
        st.tight = true;
        st.t_shift[next_line] = content_start - st.b_marks[next_line];
        st.s_count[next_line] = offset;
        if content_start >= max && st.is_empty(next_line + 1) {
            st.line = (st.line + 2).min(end_line);
        } else {
            tokenize(st, next_line, end_line);
        }
        if !st.tight || prev_empty_end {
            tight = false;
        }
        prev_empty_end = (st.line - next_line) > 1 && st.is_empty(st.line - 1);
        st.blk_indent = st.list_indent;
        st.list_indent = old_list_indent;
        st.t_shift[next_line] = old_t_shift;
        st.s_count[next_line] = old_s_count;
        st.tight = old_tight;
        let c = st.push("list_item_close", "li", -1);
        st.tokens[c].markup = marker_str.clone();
        st.tokens[item].map = Some([next_line, st.line]);
        next_line = st.line;
        if next_line >= end_line {
            break;
        }
        if st.s_count[next_line] < st.blk_indent {
            break;
        }
        if st.s_count[next_line] - st.blk_indent >= 4 {
            break;
        }
        if terminates(TERM_LIST, st, next_line, end_line) {
            break;
        }
        if is_ordered {
            match skip_ordered_list_marker(st, next_line) {
                Some(p) => pos_after_marker = p,
                None => break,
            }
            start = st.b_marks[next_line] + st.t_shift[next_line];
        } else {
            match skip_bullet_list_marker(st, next_line) {
                Some(p) => pos_after_marker = p,
                None => break,
            }
        }
        if marker_char != st.ch(pos_after_marker - 1) {
            break;
        }
    }
    let c = if is_ordered { st.push("ordered_list_close", "ol", -1) } else { st.push("bullet_list_close", "ul", -1) };
    st.tokens[c].markup = marker_str;
    st.tokens[list_tok].map = Some([start_line, next_line]);
    st.line = next_line;
    st.parent_type = old_parent_type;
    if tight {
        mark_tight_paragraphs(st, list_tok_idx);
    }
    true
}

// ---------------------------------------------------------------- reference

/// Ergebnis von parseLinkDestination/parseLinkTitle
pub struct LinkRes {
    pub ok: bool,
    pub pos: usize,
    pub s: String,
    pub can_continue: bool,
    pub marker: u32,
}

/// helpers/parse_link_destination.mjs
pub fn parse_link_destination(s: &str, start: usize, max: usize) -> LinkRes {
    let mut res = LinkRes { ok: false, pos: 0, s: String::new(), can_continue: false, marker: 0 };
    let mut pos = start;
    if byte_at(s, pos) == 0x3C {
        pos += 1;
        while pos < max {
            let code = byte_at(s, pos);
            if code == 0x0A || code == 0x3C {
                return res;
            }
            if code == 0x3E {
                res.pos = pos + 1;
                res.s = unescape_all(slice(s, start + 1, pos));
                res.ok = true;
                return res;
            }
            if code == 0x5C && pos + 1 < max {
                pos += 2;
                continue;
            }
            pos += 1;
        }
        return res;
    }
    let mut level = 0;
    while pos < max {
        let code = byte_at(s, pos);
        if code == 0x20 {
            break;
        }
        if code < 0x20 || code == 0x7F {
            break;
        }
        if code == 0x5C && pos + 1 < max {
            if byte_at(s, pos + 1) == 0x20 {
                pos += 1;
                continue;
            }
            pos += 2;
            continue;
        }
        if code == 0x28 {
            level += 1;
            if level > 32 {
                return res;
            }
        }
        if code == 0x29 {
            if level == 0 {
                break;
            }
            level -= 1;
        }
        pos += 1;
    }
    if start == pos || level != 0 {
        return res;
    }
    // Position nie mitten in einem Zeichen
    while pos < s.len() && !s.is_char_boundary(pos) {
        pos += 1;
    }
    res.s = unescape_all(slice(s, start, pos));
    res.pos = pos;
    res.ok = true;
    res
}

/// helpers/parse_link_title.mjs
pub fn parse_link_title(s: &str, start: usize, max: usize, prev: Option<&LinkRes>) -> LinkRes {
    let mut start = start;
    let mut pos = start;
    let mut st = LinkRes { ok: false, pos: 0, s: String::new(), can_continue: false, marker: 0 };
    if let Some(p) = prev {
        st.s = p.s.clone();
        st.marker = p.marker;
    } else {
        if pos >= max {
            return st;
        }
        let mut marker = byte_at(s, pos);
        if marker != 0x22 && marker != 0x27 && marker != 0x28 {
            return st;
        }
        start += 1;
        pos += 1;
        if marker == 0x28 {
            marker = 0x29;
        }
        st.marker = marker;
    }
    while pos < max {
        let code = byte_at(s, pos);
        if code == st.marker {
            st.pos = pos + 1;
            st.s += &unescape_all(slice(s, start, pos));
            st.ok = true;
            return st;
        } else if code == 0x28 && st.marker == 0x29 {
            return st;
        } else if code == 0x5C && pos + 1 < max {
            pos += 1;
        }
        pos += 1;
    }
    st.can_continue = true;
    st.s += &unescape_all(slice(s, start, pos));
    st
}

fn reference(st: &mut StateBlock, start_line: usize, silent: bool) -> bool {
    let pos0 = st.b_marks[start_line] + st.t_shift[start_line];
    let max0 = st.e_marks[start_line];
    let mut next_line = start_line + 1;
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    if st.ch(pos0) != 0x5B {
        return false;
    }
    fn get_next_line(st: &mut StateBlock, next_line: usize) -> Option<String> {
        let end_line = st.line_max;
        if next_line >= end_line || st.is_empty(next_line) {
            return None;
        }
        let mut is_continuation = false;
        if st.s_count[next_line] - st.blk_indent > 3 {
            is_continuation = true;
        }
        if st.s_count[next_line] < 0 {
            is_continuation = true;
        }
        if !is_continuation {
            let old_parent_type = st.parent_type;
            st.parent_type = "reference";
            let terminate = terminates(TERM_PARAGRAPH, st, next_line, end_line);
            st.parent_type = old_parent_type;
            if terminate {
                return None;
            }
        }
        let pos = st.b_marks[next_line] + st.t_shift[next_line];
        let max = st.e_marks[next_line];
        Some(slice(st.src, pos, max + 1).to_string())
    }
    let mut s = slice(st.src, pos0, max0 + 1).to_string();
    let mut max = s.len();
    let mut label_end: Option<usize> = None;
    let mut pos = 1;
    while pos < max {
        let ch = byte_at(&s, pos);
        if ch == 0x5B {
            return false;
        } else if ch == 0x5D {
            label_end = Some(pos);
            break;
        } else if ch == 0x0A {
            if let Some(lc) = get_next_line(st, next_line) {
                s += &lc;
                max = s.len();
                next_line += 1;
            }
        } else if ch == 0x5C {
            pos += 1;
            if pos < max && byte_at(&s, pos) == 0x0A {
                if let Some(lc) = get_next_line(st, next_line) {
                    s += &lc;
                    max = s.len();
                    next_line += 1;
                }
            }
        }
        pos += 1;
    }
    let Some(label_end) = label_end else { return false };
    if byte_at(&s, label_end + 1) != 0x3A {
        return false;
    }
    pos = label_end + 2;
    while pos < max {
        let ch = byte_at(&s, pos);
        if ch == 0x0A {
            if let Some(lc) = get_next_line(st, next_line) {
                s += &lc;
                max = s.len();
                next_line += 1;
            }
        } else if is_space(ch) {
        } else {
            break;
        }
        pos += 1;
    }
    let dest = parse_link_destination(&s, pos, max);
    if !dest.ok {
        return false;
    }
    let href = mdurl::normalize_link(&dest.s);
    if !crate::markdown::validate_link(&href) {
        return false;
    }
    pos = dest.pos;
    let dest_end_pos = pos;
    let dest_end_line_no = next_line;
    let start = pos;
    while pos < max {
        let ch = byte_at(&s, pos);
        if ch == 0x0A {
            if let Some(lc) = get_next_line(st, next_line) {
                s += &lc;
                max = s.len();
                next_line += 1;
            }
        } else if is_space(ch) {
        } else {
            break;
        }
        pos += 1;
    }
    let mut title_res = parse_link_title(&s, pos, max, None);
    while title_res.can_continue {
        let Some(lc) = get_next_line(st, next_line) else { break };
        s += &lc;
        pos = max;
        max = s.len();
        next_line += 1;
        title_res = parse_link_title(&s, pos, max, Some(&title_res));
    }
    let mut title;
    if pos < max && start != pos && title_res.ok {
        title = title_res.s;
        pos = title_res.pos;
    } else {
        title = String::new();
        pos = dest_end_pos;
        next_line = dest_end_line_no;
    }
    while pos < max && is_space(byte_at(&s, pos)) {
        pos += 1;
    }
    if pos < max && byte_at(&s, pos) != 0x0A && !title.is_empty() {
        title = String::new();
        pos = dest_end_pos;
        next_line = dest_end_line_no;
        while pos < max && is_space(byte_at(&s, pos)) {
            pos += 1;
        }
    }
    if pos < max && byte_at(&s, pos) != 0x0A {
        return false;
    }
    let label = normalize_reference(&s[1..label_end]);
    if label.is_empty() {
        return false;
    }
    if silent {
        return true;
    }
    let refs = st.env.references.get_or_insert_with(HashMap::new);
    refs.entry(label).or_insert(Reference { title, href });
    st.line = next_line;
    true
}

// ---------------------------------------------------------------- html_block

struct HtmlSeq {
    open: Regex,
    close: Regex,
    can_terminate: bool,
}

fn html_sequences() -> &'static [HtmlSeq] {
    static SEQ: OnceLock<Vec<HtmlSeq>> = OnceLock::new();
    SEQ.get_or_init(|| {
        let ws = format!("[{JS_WS_CLASS}]");
        let r = |s: &str| Regex::new(s).expect("html_block regex");
        vec![
            HtmlSeq {
                open: r(&format!("(?i)^<(script|pre|style|textarea)(?:{ws}|>|$)")),
                close: r("(?i)</(script|pre|style|textarea)>"),
                can_terminate: true,
            },
            HtmlSeq { open: r("^<!--"), close: r("-->"), can_terminate: true },
            HtmlSeq { open: r(r"^<\?"), close: r(r"\?>"), can_terminate: true },
            HtmlSeq { open: r("^<![A-Za-z]"), close: r(">"), can_terminate: true },
            HtmlSeq { open: r(r"^<!\[CDATA\["), close: r(r"\]\]>"), can_terminate: true },
            HtmlSeq {
                open: r(&format!("(?i)^</?({})(?:{ws}|/?>|$)", BLOCK_NAMES.join("|"))),
                close: r("^$"),
                can_terminate: true,
            },
            HtmlSeq { open: html_open_close_tag_line_re().clone(), close: r("^$"), can_terminate: false },
        ]
    })
}

fn html_block(st: &mut StateBlock, start_line: usize, end_line: usize, silent: bool) -> bool {
    let pos = st.b_marks[start_line] + st.t_shift[start_line];
    let max = st.e_marks[start_line];
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    if st.ch(pos) != 0x3C {
        return false;
    }
    let mut line_text = slice(st.src, pos, max);
    let seqs = html_sequences();
    let Some(seq) = seqs.iter().find(|s| s.open.is_match(line_text)) else { return false };
    if silent {
        return seq.can_terminate;
    }
    let mut next_line = start_line + 1;
    let ends_on_blank = seq.close.is_match("");
    if !seq.close.is_match(line_text) {
        while next_line < end_line {
            if st.s_count[next_line] < st.blk_indent && (ends_on_blank || !st.is_empty(next_line)) {
                break;
            }
            let p = st.b_marks[next_line] + st.t_shift[next_line];
            let m = st.e_marks[next_line];
            line_text = slice(st.src, p, m);
            if seq.close.is_match(line_text) {
                if !line_text.is_empty() {
                    next_line += 1;
                }
                break;
            }
            next_line += 1;
        }
    }
    st.line = next_line;
    let content = st.get_lines(start_line, next_line, st.blk_indent, true);
    let t = st.push("html_block", "", 0);
    st.tokens[t].map = Some([start_line, next_line]);
    st.tokens[t].content = content;
    true
}

// ---------------------------------------------------------------- heading

const HEADINGS: [&str; 6] = ["h1", "h2", "h3", "h4", "h5", "h6"];

fn heading(st: &mut StateBlock, start_line: usize, silent: bool) -> bool {
    let mut pos = st.b_marks[start_line] + st.t_shift[start_line];
    let mut max = st.e_marks[start_line];
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    let mut ch = st.ch(pos);
    if ch != 0x23 || pos >= max {
        return false;
    }
    let mut level = 1;
    pos += 1;
    ch = st.ch(pos);
    while ch == 0x23 && pos < max && level <= 6 {
        level += 1;
        pos += 1;
        ch = st.ch(pos);
    }
    if level > 6 || (pos < max && !is_space(ch)) {
        return false;
    }
    if silent {
        return true;
    }
    max = st.skip_spaces_back(max, pos);
    let tmp = st.skip_chars_back(max, 0x23, pos);
    if tmp > pos && is_space(st.ch(tmp - 1)) {
        max = tmp;
    }
    st.line = start_line + 1;
    let tag = HEADINGS[level - 1];
    let o = st.push("heading_open", tag, 1);
    st.tokens[o].markup = "#".repeat(level);
    st.tokens[o].map = Some([start_line, st.line]);
    let content = ascii_trim(slice(st.src, pos, max)).to_string();
    let i = st.push("inline", "", 0);
    st.tokens[i].content = content;
    st.tokens[i].map = Some([start_line, st.line]);
    let c = st.push("heading_close", tag, -1);
    st.tokens[c].markup = "#".repeat(level);
    true
}

fn lheading(st: &mut StateBlock, start_line: usize, end_line: usize) -> bool {
    if st.s_count[start_line] - st.blk_indent >= 4 {
        return false;
    }
    let old_parent_type = st.parent_type;
    st.parent_type = "paragraph";
    let mut level = 0;
    let mut marker = 0;
    let mut next_line = start_line + 1;
    while next_line < end_line && !st.is_empty(next_line) {
        if st.s_count[next_line] - st.blk_indent > 3 {
            next_line += 1;
            continue;
        }
        if st.s_count[next_line] >= st.blk_indent {
            let mut pos = st.b_marks[next_line] + st.t_shift[next_line];
            let max = st.e_marks[next_line];
            if pos < max {
                marker = st.ch(pos);
                if marker == 0x2D || marker == 0x3D {
                    pos = st.skip_chars(pos, marker);
                    pos = st.skip_spaces(pos);
                    if pos >= max {
                        level = if marker == 0x3D { 1 } else { 2 };
                        break;
                    }
                }
            }
        }
        if st.s_count[next_line] < 0 {
            next_line += 1;
            continue;
        }
        if terminates(TERM_PARAGRAPH, st, next_line, end_line) {
            break;
        }
        next_line += 1;
    }
    if level == 0 {
        st.parent_type = old_parent_type;
        return false;
    }
    let content = ascii_trim(&st.get_lines(start_line, next_line, st.blk_indent, false)).to_string();
    st.line = next_line + 1;
    let tag = HEADINGS[level - 1];
    let mk = (marker as u8 as char).to_string();
    let o = st.push("heading_open", tag, 1);
    st.tokens[o].markup = mk.clone();
    st.tokens[o].map = Some([start_line, st.line]);
    let i = st.push("inline", "", 0);
    st.tokens[i].content = content;
    st.tokens[i].map = Some([start_line, st.line - 1]);
    let c = st.push("heading_close", tag, -1);
    st.tokens[c].markup = mk;
    st.parent_type = old_parent_type;
    true
}

fn paragraph(st: &mut StateBlock, start_line: usize, end_line: usize) -> bool {
    let old_parent_type = st.parent_type;
    let mut next_line = start_line + 1;
    st.parent_type = "paragraph";
    while next_line < end_line && !st.is_empty(next_line) {
        if st.s_count[next_line] - st.blk_indent > 3 {
            next_line += 1;
            continue;
        }
        if st.s_count[next_line] < 0 {
            next_line += 1;
            continue;
        }
        if terminates(TERM_PARAGRAPH, st, next_line, end_line) {
            break;
        }
        next_line += 1;
    }
    let content = ascii_trim(&st.get_lines(start_line, next_line, st.blk_indent, false)).to_string();
    st.line = next_line;
    let o = st.push("paragraph_open", "p", 1);
    st.tokens[o].map = Some([start_line, st.line]);
    let i = st.push("inline", "", 0);
    st.tokens[i].content = content;
    st.tokens[i].map = Some([start_line, st.line]);
    st.push("paragraph_close", "p", -1);
    st.parent_type = old_parent_type;
    true
}
