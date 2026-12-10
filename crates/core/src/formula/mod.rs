//! Vorbild: src/logic/formula.js
//!
//! Formel-Engine fuer den Tabellen-Editor: Tokenizer, Parser, Auswertung und
//! Verschieben von Bezuegen (Kopieren, Zeilen/Spalten einfuegen oder loeschen).
//! Funktionsnamen sind englisch wie in der Datei (SUM, IF, ...). Als
//! Argumenttrenner gelten Komma und Semikolon.
//!
//! Die Funktionsbibliothek (im Original das npm-Paket @formulajs/formulajs 4.6.1)
//! liegt in [`formulajs`] und wird wie im Original mit
//! `set_functions(Some(formulajs::table()))` eingesetzt.

pub mod formulajs;
pub mod jsnum;

use crate::sheet_model::{col_to_index, index_to_col};
use std::sync::RwLock;

/// Fehlerwert einer Formel (`#REF!`, `#VALUE!`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaError {
    pub code: String,
}

impl FormulaError {
    pub fn new(code: &str) -> Self {
        FormulaError { code: code.to_string() }
    }
}

impl std::fmt::Display for FormulaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.code)
    }
}

/// Fehlercodes (JS: `ERR.REF`, ...).
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
pub struct ERR;

impl ERR {
    pub const REF: &'static str = "#REF!";
    pub const VALUE: &'static str = "#VALUE!";
    pub const NAME: &'static str = "#NAME?";
    pub const DIV0: &'static str = "#DIV/0!";
    pub const NA: &'static str = "#N/A";
    pub const NUM: &'static str = "#NUM!";
    pub const CIRC: &'static str = "#ZIRKEL!";
    /// `Object.values(ERR)`
    pub const ALL: [&'static str; 7] = ["#REF!", "#VALUE!", "#NAME?", "#DIV/0!", "#N/A", "#NUM!", "#ZIRKEL!"];
}

/// Wert waehrend der Auswertung (JS: null, Zahl, Text, Wahrheitswert, FormulaError, Array).
/// Bereiche sind `Arr` aus Zeilen, die wieder `Arr` sind.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    Null,
    Num(f64),
    Str(String),
    Bool(bool),
    Err(FormulaError),
    Arr(Vec<Value>),
}

impl Value {
    pub fn err(code: &str) -> Value {
        Value::Err(FormulaError::new(code))
    }
    pub fn is_err(&self) -> bool {
        matches!(self, Value::Err(_))
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
    /// `String(v)` in JavaScript.
    pub fn to_js_string(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Num(n) => jsnum::num_to_string(*n),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => if *b { "true".into() } else { "false".into() },
            Value::Err(e) => e.code.clone(),
            Value::Arr(a) => a
                .iter()
                .map(|x| if x.is_null() { String::new() } else { x.to_js_string() })
                .collect::<Vec<_>>()
                .join(","),
        }
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Value::Num(n)
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Str(s.to_string())
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

// ---------- Tokenizer ----------

#[derive(Clone, Debug, PartialEq)]
pub struct ColRef {
    pub abs_c: bool,
    pub col: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RefTok {
    pub abs_c: bool,
    pub col: i64,
    pub abs_r: bool,
    pub row: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokKind {
    Str(String),
    Err(String),
    Sheet(String),
    Num(f64),
    ColRange(ColRef, ColRef),
    Ref(RefTok),
    Bool(bool),
    Name(String),
    Op(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub t: TokKind,
    pub raw: String,
}

fn is_alpha(c: char) -> bool {
    c.is_ascii_alphabetic()
}
fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}
fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// `^[A-Za-z_][A-Za-z0-9_.]*` – Laenge des Treffers.
fn match_ident(r: &[char]) -> usize {
    if r.is_empty() || !is_ident_start(r[0]) {
        return 0;
    }
    let mut i = 1;
    while i < r.len() && is_ident(r[i]) {
        i += 1;
    }
    i
}

/// `^\d+(\.\d+)?([eE][+-]?\d+)?` oder `^\.\d+`.
fn match_number(r: &[char]) -> usize {
    let dig = |i: usize| i < r.len() && r[i].is_ascii_digit();
    let mut i = 0;
    if dig(0) {
        while dig(i) {
            i += 1;
        }
        if i < r.len() && r[i] == '.' && dig(i + 1) {
            i += 1;
            while dig(i) {
                i += 1;
            }
        }
        if i < r.len() && (r[i] == 'e' || r[i] == 'E') {
            let mut j = i + 1;
            if j < r.len() && (r[j] == '+' || r[j] == '-') {
                j += 1;
            }
            if dig(j) {
                while dig(j) {
                    j += 1;
                }
                i = j;
            }
        }
        return i;
    }
    if !r.is_empty() && r[0] == '.' && dig(1) {
        i = 1;
        while dig(i) {
            i += 1;
        }
        return i;
    }
    0
}

/// `(\$?)([A-Za-z]{1,3})` ab Position i: (abs, Buchstaben, Ende).
fn match_col(r: &[char], i: usize) -> Option<(bool, String, usize)> {
    let mut j = i;
    let abs = j < r.len() && r[j] == '$';
    if abs {
        j += 1;
    }
    let s = j;
    while j < r.len() && is_alpha(r[j]) {
        j += 1;
    }
    let n = j - s;
    if n == 0 || n > 3 {
        return None;
    }
    Some((abs, r[s..j].iter().collect(), j))
}

fn match_colrange(r: &[char]) -> Option<(ColRef, ColRef, usize)> {
    let (a_abs, a, j) = match_col(r, 0)?;
    if j >= r.len() || r[j] != ':' {
        return None;
    }
    let (b_abs, b, k) = match_col(r, j + 1)?;
    if k < r.len() && (r[k].is_ascii_alphanumeric() || r[k] == '(') {
        return None;
    }
    Some((ColRef { abs_c: a_abs, col: col_to_index(&a) }, ColRef { abs_c: b_abs, col: col_to_index(&b) }, k))
}

fn match_ref(r: &[char]) -> Option<(RefTok, usize)> {
    let (abs_c, letters, mut j) = match_col(r, 0)?;
    let abs_r = j < r.len() && r[j] == '$';
    if abs_r {
        j += 1;
    }
    let s = j;
    while j < r.len() && r[j].is_ascii_digit() {
        j += 1;
    }
    if j == s {
        return None;
    }
    let digits: String = r[s..j].iter().collect();
    let row = digits.parse::<f64>().unwrap_or(f64::MAX) as i64 - 1;
    Some((RefTok { abs_c, col: col_to_index(&letters), abs_r, row }, j))
}

const ERR_TOKENS: [&str; 7] = ["#REF!", "#VALUE!", "#NAME?", "#DIV/0!", "#N/A", "#NUM!", "#NULL!"];

pub fn tokenize(src: &str) -> Result<Vec<Token>, FormulaError> {
    let s: Vec<char> = src.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let raw = |a: usize, b: usize| -> String { s[a..b.min(s.len())].iter().collect() };
    while i < s.len() {
        let c = s[i];
        if c == ' ' || c == '\t' || c == '\n' {
            i += 1;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            let mut v = String::new();
            while j < s.len() {
                if s[j] == '"' {
                    if j + 1 < s.len() && s[j + 1] == '"' {
                        v.push('"');
                        j += 2;
                        continue;
                    }
                    break;
                }
                v.push(s[j]);
                j += 1;
            }
            tokens.push(Token { t: TokKind::Str(v), raw: raw(i, j + 1) });
            i = j + 1;
            continue;
        }
        if c == '#' {
            let rest: String = s[i..].iter().collect();
            if let Some(e) = ERR_TOKENS.iter().find(|e| rest.starts_with(*e)) {
                tokens.push(Token { t: TokKind::Err(e.to_string()), raw: e.to_string() });
                i += e.chars().count();
                continue;
            }
        }
        // Blattname in Anfuehrungszeichen: 'Mein Blatt'!A1
        if c == '\'' {
            let mut j = i + 1;
            let mut v = String::new();
            while j < s.len() {
                if s[j] == '\'' {
                    if j + 1 < s.len() && s[j + 1] == '\'' {
                        v.push('\'');
                        j += 2;
                        continue;
                    }
                    break;
                }
                v.push(s[j]);
                j += 1;
            }
            if j + 1 < s.len() && s[j + 1] == '!' {
                tokens.push(Token { t: TokKind::Sheet(v), raw: raw(i, j + 2) });
                i = j + 2;
                continue;
            }
            return Err(FormulaError::new(ERR::NAME));
        }
        let rest = &s[i..];
        let n = match_number(rest);
        if n > 0 {
            let txt: String = rest[..n].iter().collect();
            tokens.push(Token { t: TokKind::Num(jsnum::parse_float(&txt)), raw: txt });
            i += n;
            continue;
        }
        let n = match_ident(rest);
        if n > 0 && n < rest.len() && rest[n] == '!' {
            let name: String = rest[..n].iter().collect();
            tokens.push(Token { t: TokKind::Sheet(name.clone()), raw: name + "!" });
            i += n + 1;
            continue;
        }
        if let Some((a, b, n)) = match_colrange(rest) {
            tokens.push(Token { t: TokKind::ColRange(a, b), raw: rest[..n].iter().collect() });
            i += n;
            continue;
        }
        if let Some((rt, n)) = match_ref(rest) {
            let next_ok = !(n < rest.len() && (rest[n].is_ascii_alphanumeric() || rest[n] == '_' || rest[n] == '('));
            if next_ok {
                tokens.push(Token { t: TokKind::Ref(rt), raw: rest[..n].iter().collect() });
                i += n;
                continue;
            }
        }
        let n = match_ident(rest);
        if n > 0 {
            let word: String = rest[..n].iter().collect();
            let up = word.to_uppercase();
            // TRUE() und FALSE() sind auch als Funktion erlaubt
            let mut k = n;
            while k < rest.len() && rest[k].is_whitespace() {
                k += 1;
            }
            let is_call = k < rest.len() && rest[k] == '(';
            if (up == "TRUE" || up == "FALSE") && !is_call {
                tokens.push(Token { t: TokKind::Bool(up == "TRUE"), raw: word });
            } else {
                tokens.push(Token { t: TokKind::Name(up), raw: word });
            }
            i += n;
            continue;
        }
        let two: String = rest.iter().take(2).collect();
        if two == "<>" || two == "<=" || two == ">=" {
            tokens.push(Token { t: TokKind::Op(two.clone()), raw: two });
            i += 2;
            continue;
        }
        if "-+*/^&=<>%():,;".contains(c) {
            let v = if c == ';' { ",".to_string() } else { c.to_string() };
            tokens.push(Token { t: TokKind::Op(v), raw: c.to_string() });
            i += 1;
            continue;
        }
        return Err(FormulaError::new(ERR::NAME));
    }
    Ok(tokens)
}

// ---------- Parser ----------

#[derive(Clone, Debug, PartialEq)]
pub enum Ast {
    Num(f64),
    Str(String),
    Bool(bool),
    Err(String),
    Empty,
    Ref { sheet: Option<String>, r: RefTok },
    Range { sheet: Option<String>, a: RefTok, b: RefTok },
    ColRange { sheet: Option<String>, a: ColRef, b: ColRef },
    Neg(Box<Ast>),
    Pct(Box<Ast>),
    Bin { op: String, left: Box<Ast>, right: Box<Ast> },
    Call { name: String, args: Vec<Ast> },
}

struct Parser {
    tokens: Vec<Token>,
    p: usize,
}

type PResult = Result<Ast, FormulaError>;

impl Parser {
    fn is_op(&self, v: &str) -> bool {
        matches!(self.tokens.get(self.p), Some(Token { t: TokKind::Op(o), .. }) if o == v)
    }
    fn expect_op(&mut self, v: &str) -> Result<(), FormulaError> {
        if !self.is_op(v) {
            return Err(FormulaError::new(ERR::NAME));
        }
        self.p += 1;
        Ok(())
    }
    fn op_now(&self) -> Option<String> {
        match self.tokens.get(self.p) {
            Some(Token { t: TokKind::Op(o), .. }) => Some(o.clone()),
            _ => None,
        }
    }
    fn comparison(&mut self) -> PResult {
        let mut left = self.concat()?;
        while let Some(op) = self.op_now() {
            if !["=", "<>", "<", ">", "<=", ">="].contains(&op.as_str()) {
                break;
            }
            self.p += 1;
            let right = self.concat()?;
            left = Ast::Bin { op, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn concat(&mut self) -> PResult {
        let mut left = self.additive()?;
        while self.is_op("&") {
            self.p += 1;
            let right = self.additive()?;
            left = Ast::Bin { op: "&".into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn additive(&mut self) -> PResult {
        let mut left = self.mult()?;
        while self.is_op("+") || self.is_op("-") {
            let op = self.op_now().unwrap();
            self.p += 1;
            let right = self.mult()?;
            left = Ast::Bin { op, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn mult(&mut self) -> PResult {
        let mut left = self.power()?;
        while self.is_op("*") || self.is_op("/") {
            let op = self.op_now().unwrap();
            self.p += 1;
            let right = self.power()?;
            left = Ast::Bin { op, left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn power(&mut self) -> PResult {
        let mut left = self.unary()?;
        while self.is_op("^") {
            self.p += 1;
            let right = self.unary()?;
            left = Ast::Bin { op: "^".into(), left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }
    fn unary(&mut self) -> PResult {
        if self.is_op("-") {
            self.p += 1;
            return Ok(Ast::Neg(Box::new(self.unary()?)));
        }
        if self.is_op("+") {
            self.p += 1;
            return self.unary();
        }
        let mut node = self.primary()?;
        while self.is_op("%") {
            self.p += 1;
            node = Ast::Pct(Box::new(node));
        }
        Ok(node)
    }
    fn ref_node(&mut self, tok: RefTok, sheet: Option<String>) -> PResult {
        if self.is_op(":") {
            if let Some(Token { t: TokKind::Ref(b), .. }) = self.tokens.get(self.p + 1) {
                let b = b.clone();
                self.p += 2;
                return Ok(Ast::Range { sheet, a: tok, b });
            }
        }
        Ok(Ast::Ref { sheet, r: tok })
    }
    fn primary(&mut self) -> PResult {
        let tok = match self.tokens.get(self.p) {
            Some(t) => t.clone(),
            None => return Err(FormulaError::new(ERR::NAME)),
        };
        match tok.t {
            TokKind::Num(v) => {
                self.p += 1;
                Ok(Ast::Num(v))
            }
            TokKind::Str(v) => {
                self.p += 1;
                Ok(Ast::Str(v))
            }
            TokKind::Bool(v) => {
                self.p += 1;
                Ok(Ast::Bool(v))
            }
            TokKind::Err(v) => {
                self.p += 1;
                Ok(Ast::Err(v))
            }
            TokKind::Sheet(name) => {
                self.p += 1;
                let next = self.tokens.get(self.p).cloned();
                self.p += 1;
                match next {
                    None => Err(FormulaError::new(ERR::REF)),
                    Some(Token { t: TokKind::Ref(r), .. }) => self.ref_node(r, Some(name)),
                    Some(Token { t: TokKind::ColRange(a, b), .. }) => Ok(Ast::ColRange { sheet: Some(name), a, b }),
                    _ => Err(FormulaError::new(ERR::REF)),
                }
            }
            TokKind::Ref(r) => {
                self.p += 1;
                self.ref_node(r, None)
            }
            TokKind::ColRange(a, b) => {
                self.p += 1;
                Ok(Ast::ColRange { sheet: None, a, b })
            }
            TokKind::Name(name) => {
                self.p += 1;
                if !self.is_op("(") {
                    return Err(FormulaError::new(ERR::NAME));
                }
                self.p += 1;
                let mut args = Vec::new();
                if !self.is_op(")") {
                    loop {
                        if self.is_op(",") || self.is_op(")") {
                            args.push(Ast::Empty);
                        } else {
                            args.push(self.comparison()?);
                        }
                        if self.is_op(",") {
                            self.p += 1;
                            continue;
                        }
                        break;
                    }
                }
                self.expect_op(")")?;
                Ok(Ast::Call { name, args })
            }
            TokKind::Op(ref o) if o == "(" => {
                self.p += 1;
                let e = self.comparison()?;
                self.expect_op(")")?;
                Ok(e)
            }
            _ => Err(FormulaError::new(ERR::NAME)),
        }
    }
}

pub fn parse(src: &str) -> Result<Ast, FormulaError> {
    let tokens = tokenize(src)?;
    let mut p = Parser { tokens, p: 0 };
    let ast = p.comparison()?;
    if p.p != p.tokens.len() {
        return Err(FormulaError::new(ERR::NAME));
    }
    Ok(ast)
}

// ---------- Auswertung ----------

/// Eine Funktion der Bibliothek: bekommt die Argumente (wie `fn(...args)`).
pub type LibFn = fn(&[Value]) -> Value;
/// Funktionstabelle: Name (z. B. "SUM", "STDEV.S") → Funktion.
pub type FnTable = fn(&str) -> Option<LibFn>;

static FN_TABLE: RwLock<Option<FnTable>> = RwLock::new(None);

/// Setzt die Funktionstabelle (z. B. `formulajs::table()`; JS: das Modul @formulajs/formulajs).
pub fn set_functions(table: Option<FnTable>) {
    *FN_TABLE.write().unwrap() = table;
}

fn lookup_fn(name: &str) -> Option<LibFn> {
    let t = (*FN_TABLE.read().unwrap())?;
    t(name)
}

/// Kontext der Auswertung (JS: `{ sheet, getValue(sheet, row, col), usedRows(sheet) }`).
pub struct Ctx<'a> {
    pub sheet: String,
    pub get_value: &'a dyn Fn(&str, i64, i64) -> Value,
    pub used_rows: Option<&'a dyn Fn(&str) -> i64>,
}

fn throw(code: &str) -> FormulaError {
    FormulaError::new(code)
}

/// `v[0]?.[0] ?? null` (JS-Indexzugriff, auch auf Text).
fn index0(v: &Value) -> Value {
    match v {
        Value::Arr(a) => a.first().cloned().unwrap_or(Value::Null),
        Value::Str(s) => s.encode_utf16().next().map(|u| Value::Str(String::from_utf16_lossy(&[u]))).unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn to_num(v: &Value) -> Result<f64, FormulaError> {
    match v {
        Value::Err(e) => Err(e.clone()),
        Value::Arr(a) => to_num(&a.first().map(index0).unwrap_or(Value::Null)),
        Value::Null => Ok(0.0),
        Value::Str(s) if s.is_empty() => Err(throw(ERR::VALUE)), // wie Excel: ="" + 1 ergibt #VALUE!
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::Num(n) => Ok(*n),
        Value::Str(s) => {
            let n = jsnum::str_to_number(&s.replacen(',', ".", 1));
            if n.is_nan() {
                Err(throw(ERR::VALUE))
            } else {
                Ok(n)
            }
        }
    }
}

fn scalar(v: &Value) -> Value {
    match v {
        Value::Arr(a) => a.first().map(index0).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

fn compare(a: &Value, b: &Value) -> f64 {
    let a = match scalar(a) { Value::Null => Value::Str(String::new()), x => x };
    let b = match scalar(b) { Value::Null => Value::Str(String::new()), x => x };
    match (&a, &b) {
        (Value::Str(x), Value::Str(y)) => jsnum::locale_compare(&x.to_lowercase(), &y.to_lowercase()) as i32 as f64,
        (Value::Num(x), Value::Num(y)) => x - y,
        (Value::Bool(x), Value::Bool(y)) => (*x as i32 - *y as i32) as f64,
        _ => {
            // Excel-Reihenfolge: Zahl < Text < Wahrheitswert
            let rank = |x: &Value| match x {
                Value::Num(_) => 0,
                Value::Str(_) => 1,
                _ => 2,
            };
            (rank(&a) - rank(&b)) as f64
        }
    }
}

/// Wertet einen Formel-AST aus.
pub fn evaluate(ast: &Ast, ctx: &Ctx) -> Value {
    match eval_node(ast, ctx) {
        Ok(v) => v,
        Err(e) => Value::Err(e),
    }
}

fn to_bool(v: &Value) -> Result<bool, FormulaError> {
    match v {
        Value::Str(s) => {
            let up = s.to_uppercase();
            if up == "TRUE" {
                Ok(true)
            } else if up == "FALSE" {
                Ok(false)
            } else {
                Err(throw(ERR::VALUE))
            }
        }
        Value::Null => Ok(false),
        Value::Num(n) => Ok(*n != 0.0 && !n.is_nan()),
        Value::Bool(b) => Ok(*b),
        Value::Err(_) | Value::Arr(_) => Ok(true),
    }
}

fn eval_node(n: &Ast, ctx: &Ctx) -> Result<Value, FormulaError> {
    Ok(match n {
        Ast::Num(v) => Value::Num(*v),
        Ast::Str(s) => Value::Str(s.clone()),
        Ast::Bool(b) => Value::Bool(*b),
        Ast::Err(e) => Value::err(e),
        Ast::Empty => Value::Null,
        Ast::Ref { sheet, r } => (ctx.get_value)(sheet.as_deref().unwrap_or(&ctx.sheet), r.row, r.col),
        Ast::Range { sheet, a, b } => range_values(ctx, sheet.as_deref().unwrap_or(&ctx.sheet), a.row, a.col, b.row, b.col),
        Ast::ColRange { sheet, a, b } => {
            let sheet = sheet.as_deref().unwrap_or(&ctx.sheet);
            let rows = 1.max(ctx.used_rows.map(|f| f(sheet)).unwrap_or(1));
            range_values(ctx, sheet, 0, a.col, rows - 1, b.col)
        }
        Ast::Neg(a) => Value::Num(-to_num(&eval_node(a, ctx)?)?),
        Ast::Pct(a) => Value::Num(to_num(&eval_node(a, ctx)?)? / 100.0),
        Ast::Bin { op, left, right } => {
            let l = eval_node(left, ctx)?;
            let r = eval_node(right, ctx)?;
            let sl = scalar(&l);
            if sl.is_err() {
                return Ok(sl);
            }
            let sr = scalar(&r);
            if sr.is_err() {
                return Ok(sr);
            }
            match op.as_str() {
                "+" => Value::Num(to_num(&l)? + to_num(&r)?),
                "-" => Value::Num(to_num(&l)? - to_num(&r)?),
                "*" => Value::Num(to_num(&l)? * to_num(&r)?),
                "/" => {
                    let d = to_num(&r)?;
                    if d == 0.0 {
                        return Ok(Value::err(ERR::DIV0));
                    }
                    Value::Num(to_num(&l)? / d)
                }
                "^" => Value::Num(jsnum::math_pow(to_num(&l)?, to_num(&r)?)),
                "&" => {
                    let s = |v: Value| if v.is_null() { String::new() } else { v.to_js_string() };
                    Value::Str(s(sl) + &s(sr))
                }
                "=" => Value::Bool(compare(&l, &r) == 0.0),
                "<>" => Value::Bool(compare(&l, &r) != 0.0),
                "<" => Value::Bool(compare(&l, &r) < 0.0),
                ">" => Value::Bool(compare(&l, &r) > 0.0),
                "<=" => Value::Bool(compare(&l, &r) <= 0.0),
                ">=" => Value::Bool(compare(&l, &r) >= 0.0),
                _ => Value::err(ERR::VALUE),
            }
        }
        Ast::Call { name, args } => {
            // IF und IFERROR werten nur den benoetigten Zweig aus.
            if name == "IF" {
                let cond = scalar(&eval_node(args.first().unwrap_or(&Ast::Empty), ctx)?);
                if cond.is_err() {
                    return Ok(cond);
                }
                let t = to_bool(&cond)?;
                let branch = if t { args.get(1) } else { args.get(2) };
                return match branch {
                    None => Ok(Value::Bool(t)),
                    Some(b) => eval_node(b, ctx),
                };
            }
            if name == "TRUE" || name == "FALSE" {
                return Ok(Value::Bool(name == "TRUE"));
            }
            if name == "IFERROR" || name == "IFNA" {
                let first = args.first().ok_or_else(|| throw(ERR::VALUE))?;
                let v = eval_node(first, ctx)?;
                let hit = |x: &Value| match x {
                    Value::Err(e) => name != "IFNA" || e.code == ERR::NA,
                    _ => false,
                };
                if let Value::Arr(rows) = &v {
                    // Bereich: Fehler werden pro Zelle ersetzt
                    let mut fallback: Option<Value> = None;
                    let mut out = Vec::new();
                    for row in rows {
                        let Value::Arr(cells) = row else { return Err(throw(ERR::VALUE)) };
                        let mut nr = Vec::new();
                        for x in cells {
                            if !hit(x) {
                                nr.push(x.clone());
                                continue;
                            }
                            if fallback.is_none() {
                                fallback = Some(scalar(&eval_node(args.get(1).unwrap_or(&Ast::Empty), ctx)?));
                            }
                            nr.push(fallback.clone().unwrap());
                        }
                        out.push(Value::Arr(nr));
                    }
                    return Ok(Value::Arr(out));
                }
                return if hit(&v) { eval_node(args.get(1).unwrap_or(&Ast::Empty), ctx) } else { Ok(v) };
            }
            let Some(f) = lookup_fn(name) else { return Ok(Value::err(ERR::NAME)) };
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_node(a, ctx)?);
            }
            // Leerer Suchwert findet nichts (wie Excel/LibreOffice), statt leere Zeilen zu treffen
            if ["VLOOKUP", "HLOOKUP", "MATCH", "XLOOKUP"].contains(&name.as_str()) {
                let needle = vals.first().map(scalar).unwrap_or(Value::Null);
                if needle.is_null() {
                    return Ok(Value::err(ERR::NA));
                }
            }
            from_lib(f(&vals))
        }
    })
}

fn from_lib(res: Value) -> Value {
    match res {
        Value::Err(e) => Value::err(if ERR::ALL.contains(&e.code.as_str()) { &e.code } else { ERR::VALUE }),
        Value::Num(n) if !n.is_finite() => Value::err(ERR::NUM),
        Value::Arr(a) => Value::Arr(a.into_iter().map(from_lib_inner).collect()),
        other => other,
    }
}

fn from_lib_inner(v: Value) -> Value {
    match v {
        Value::Err(e) => Value::err(if ERR::ALL.contains(&e.code.as_str()) { &e.code } else { ERR::VALUE }),
        Value::Arr(a) => Value::Arr(a.into_iter().map(from_lib_inner).collect()),
        other => other,
    }
}

/// Datum (Ortszeit-Bestandteile) → Excel-Seriennummer (JS: `dateToSerial(d)`).
pub fn date_to_serial(year: i64, month0: i64, day: i64, hours: i64, minutes: i64, seconds: i64) -> f64 {
    let days = formulajs::date::days_from_civil_norm(year, month0, day) as f64;
    (days * 86400.0 + (hours * 3600 + minutes * 60 + seconds) as f64) / 86400.0 + 25569.0
}

fn range_values(ctx: &Ctx, sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) -> Value {
    let (ra, rb) = if r1 <= r2 { (r1, r2) } else { (r2, r1) };
    let (ca, cb) = if c1 <= c2 { (c1, c2) } else { (c2, c1) };
    let mut out = Vec::new();
    for r in ra..=rb {
        let mut row = Vec::new();
        for c in ca..=cb {
            row.push((ctx.get_value)(sheet, r, c));
        }
        out.push(Value::Arr(row));
    }
    Value::Arr(out)
}

// ---------- Bezuege umschreiben ----------

fn ref_text(abs_c: bool, col: i64, abs_r: bool, row: i64) -> String {
    format!("{}{}{}{}", if abs_c { "$" } else { "" }, index_to_col(col), if abs_r { "$" } else { "" }, row + 1)
}

/// Bezug fuer `rewrite`: Zeile, Spalte, absolute Teile, `col_only` fuer Spaltenbereiche.
#[derive(Clone, Debug)]
pub struct MapRef {
    pub row: i64,
    pub col: i64,
    pub abs_r: bool,
    pub abs_c: bool,
    pub col_only: bool,
}

/// Schreibt alle Zellbezuege einer Formel um. map(ref, sheetName) liefert
/// (row, col) oder None (=> #REF!). sheetName ist None fuer Bezuege ohne Blatt.
fn rewrite(formula: &str, map: impl Fn(&MapRef, Option<&str>) -> Option<(i64, i64)>) -> String {
    let Ok(tokens) = tokenize(formula) else { return formula.to_string() };
    let mut out = String::new();
    let mut pending: Option<String> = None;
    for (i, tok) in tokens.iter().enumerate() {
        match &tok.t {
            TokKind::Sheet(v) => {
                pending = Some(v.clone());
                out.push_str(&tok.raw);
            }
            TokKind::Ref(r) => {
                let m = map(&MapRef { row: r.row, col: r.col, abs_r: r.abs_r, abs_c: r.abs_c, col_only: false }, pending.as_deref());
                match m {
                    Some((row, col)) => out.push_str(&ref_text(r.abs_c, col, r.abs_r, row)),
                    None => out.push_str(ERR::REF),
                }
                // Bereichsende gehoert zum selben Blatt
                let next_colon = matches!(tokens.get(i + 1), Some(Token { t: TokKind::Op(o), .. }) if o == ":");
                if !next_colon {
                    pending = None;
                }
            }
            TokKind::ColRange(a, b) => {
                let ma = map(&MapRef { row: 0, col: a.col, abs_r: true, abs_c: a.abs_c, col_only: true }, pending.as_deref());
                let mb = map(&MapRef { row: 0, col: b.col, abs_r: true, abs_c: b.abs_c, col_only: true }, pending.as_deref());
                match (ma, mb) {
                    (Some(x), Some(y)) => out.push_str(&format!(
                        "{}{}:{}{}",
                        if a.abs_c { "$" } else { "" },
                        index_to_col(x.1),
                        if b.abs_c { "$" } else { "" },
                        index_to_col(y.1)
                    )),
                    _ => out.push_str(ERR::REF),
                }
                pending = None;
            }
            other => {
                if !matches!(other, TokKind::Op(o) if o == ":") {
                    pending = None;
                }
                out.push_str(&tok.raw);
            }
        }
    }
    out
}

/// Verschiebt relative Bezuege um dr Zeilen und dc Spalten (Kopieren/Ausfuellen).
pub fn translate_formula(formula: &str, dr: i64, dc: i64) -> String {
    rewrite(formula, |r, _| {
        let row = if r.abs_r || r.col_only { r.row } else { r.row + dr };
        let col = if r.abs_c { r.col } else { r.col + dc };
        if row < 0 || col < 0 {
            return None;
        }
        Some((row, col))
    })
}

/// Passt Bezuege an, wenn im Blatt `sheet` Zeilen oder Spalten eingefuegt
/// (count > 0) oder geloescht (count < 0) werden. formula_sheet ist das Blatt,
/// in dem die Formel steht. axis: "row" oder "col".
pub fn shift_formula(formula: &str, formula_sheet: &str, sheet: &str, axis: &str, at: i64, count: i64) -> String {
    rewrite(formula, |r, ref_sheet| {
        if ref_sheet.unwrap_or(formula_sheet) != sheet {
            return Some((r.row, r.col));
        }
        if axis == "row" && r.col_only {
            return Some((r.row, r.col));
        }
        let v = if axis == "row" { r.row } else { r.col };
        let mut nv = v;
        if count > 0 {
            if v >= at {
                nv = v + count;
            }
        } else {
            let del = -count;
            if v >= at && v < at + del {
                return None;
            }
            if v >= at + del {
                nv = v - del;
            }
        }
        Some(if axis == "row" { (nv, r.col) } else { (r.row, nv) })
    })
}

/// Benennt einen Blattnamen in allen Bezuegen um.
pub fn rename_sheet_in_formula(formula: &str, old_name: &str, new_name: &str) -> String {
    let Ok(tokens) = tokenize(formula) else { return formula.to_string() };
    tokens
        .iter()
        .map(|t| match &t.t {
            TokKind::Sheet(v) if v == old_name => quote_sheet(new_name) + "!",
            _ => t.raw.clone(),
        })
        .collect()
}

pub fn quote_sheet(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    if !c.is_empty() && match_ident(&c) == c.len() {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

#[cfg(test)]
mod tests;
