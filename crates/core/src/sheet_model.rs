//! Vorbild: src/logic/sheet-model.js
//!
//! Datenmodell des Tabellen-Editors – reine Logik ohne DOM.
//!
//! Workbook: { sheets: Sheet[] }
//! Sheet: { name, cells: Map<"r,c", Cell>, colWidths: {}, rowHeights: {},
//!          merges: [{r1,c1,r2,c2}], frozen: {rows, cols}, hiddenRows: Set,
//!          filter: { row, c1, c2, hidden: { [col]: string[] } } | null }
//! Cell: { v: Wert (Zahl, Text, Wahrheitswert, null), f: Formel ohne "=", s: Stil }
//! Stil: { bold, italic, color, fill, align, numFmt, border }
//!
//! JSON-Form (serde) = Form der JS-Objekte; `cells` ist ein Objekt mit Schluesseln "r,c",
//! `hiddenRows` ein Array.

use crate::formula::jsnum;
use crate::formula::{rename_sheet_in_formula, shift_formula, translate_formula, Value};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

pub const DEFAULT_COL_WIDTH: f64 = 90.0;
pub const DEFAULT_ROW_HEIGHT: f64 = 22.0;

/// Zahlenformate (JS: `NUM_FORMATS`).
pub struct NumFormats {
    pub general: &'static str,
    pub number: &'static str,
    pub percent: &'static str,
    pub currency: &'static str,
    pub date: &'static str,
}

impl NumFormats {
    /// `NUM_FORMATS[kind]`
    pub fn get(&self, kind: &str) -> Option<&'static str> {
        match kind {
            "general" => Some(self.general),
            "number" => Some(self.number),
            "percent" => Some(self.percent),
            "currency" => Some(self.currency),
            "date" => Some(self.date),
            _ => None,
        }
    }
}

pub const NUM_FORMATS: NumFormats = NumFormats {
    general: "General",
    number: "#,##0.00",
    percent: "0.00%",
    currency: "#,##0.00 \"€\"",
    date: "dd.mm.yyyy",
};

// ---------- Typen ----------

/// Gespeicherter Zellwert (Zahl, Text, Wahrheitswert).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    Bool(bool),
    Num(f64),
    Str(String),
}

impl CellValue {
    pub fn to_value(&self) -> Value {
        match self {
            CellValue::Bool(b) => Value::Bool(*b),
            CellValue::Num(n) => Value::Num(*n),
            CellValue::Str(s) => Value::Str(s.clone()),
        }
    }
}

/// Rahmenseite `{ style, color }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BorderSide {
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Rahmen `{ t, b, l, r }`.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Border {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<BorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<BorderSide>,
}

/// `s.border`: alter Stand `true` oder Seiten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BorderSpec {
    Legacy(bool),
    Sides(Border),
}

/// Zellstil.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valign: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_fmt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<BorderSpec>,
}

impl Style {
    /// `Object.keys(s).length === 0`
    pub fn is_empty(&self) -> bool {
        *self == Style::default()
    }
}

/// Zelle `{ v, f, s, x }` (x: unveraenderte Excel-Stilangaben der Datei, siehe sheet_io).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default)]
    pub v: Option<CellValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<Style>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<serde_json::Value>,
}

impl Cell {
    pub fn value(v: CellValue) -> Cell {
        Cell { v: Some(v), ..Default::default() }
    }
    pub fn formula(f: &str) -> Cell {
        Cell { f: Some(f.to_string()), ..Default::default() }
    }
    /// `cell.v ?? null` als Auswertungswert.
    pub fn v_value(&self) -> Value {
        self.v.as_ref().map(|v| v.to_value()).unwrap_or(Value::Null)
    }
}

/// Bereich `{ r1, c1, r2, c2 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Range {
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Frozen {
    pub rows: i64,
    pub cols: i64,
}

/// Filter `{ row, c1, c2, hidden: { [col]: string[] } }`.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Filter {
    pub row: i64,
    pub c1: i64,
    pub c2: i64,
    #[serde(default)]
    pub hidden: BTreeMap<i64, Vec<String>>,
}

/// Blatt.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub name: String,
    #[serde(default)]
    pub cells: BTreeMap<String, Cell>,
    #[serde(default)]
    pub col_widths: BTreeMap<i64, f64>,
    #[serde(default)]
    pub row_heights: BTreeMap<i64, f64>,
    #[serde(default)]
    pub merges: Vec<Range>,
    #[serde(default)]
    pub frozen: Frozen,
    #[serde(default)]
    pub hidden_rows: BTreeSet<i64>,
    #[serde(default)]
    pub filter: Option<Filter>,
    /// Nummer des Arbeitsblatts in der xlsx-Datei (sheet-io)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ws_id: Option<u32>,
    /// Standard-Zeilenhoehe in px (sheet-io)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_row_h: Option<f64>,
    /// Standard-Spaltenbreite in px (sheet-io)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_col_w: Option<f64>,
}

/// Herkunft der Arbeitsmappe (sheet-io): `{ type: 'xlsx' | 'xls' | 'ods' | 'csv', delim }`.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Source {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delim: Option<String>,
    /// Pfad, aus dem die Arbeitsmappe geladen wurde (setzt das Backend). Beim Speichern als xlsx
    /// werden Diagramme, Bilder, Kommentare usw. aus dieser Datei uebernommen (kein Vorbild im Original).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

/// Standardschrift der Datei `{ name, size }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DefaultFont {
    pub name: String,
    pub size: f64,
}

/// Arbeitsmappe.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_font: Option<DefaultFont>,
}

// ---------- Adressen ----------

pub fn col_to_index(letters: &str) -> i64 {
    let mut n: i64 = 0;
    for ch in letters.to_uppercase().chars() {
        n = n * 26 + (ch as i64 - 64);
    }
    n - 1
}

pub fn index_to_col(i: i64) -> String {
    let mut s = Vec::new();
    let mut i = i + 1;
    while i > 0 {
        let m = (i - 1) % 26;
        s.push((65 + m as u8) as char);
        i = (i - 1) / 26;
    }
    s.iter().rev().collect()
}

pub fn key(r: i64, c: i64) -> String {
    format!("{},{}", r, c)
}

/// Gegenstueck zu `key`: "r,c" → (r, c).
pub fn split_key(k: &str) -> (i64, i64) {
    let (a, b) = k.split_once(',').unwrap_or((k, ""));
    (a.parse().unwrap_or(0), b.parse().unwrap_or(0))
}

pub fn addr(r: i64, c: i64) -> String {
    format!("{}{}", index_to_col(c), r + 1)
}

/// Zeile/Spalte einer Adresse wie "B3" (`{ row, col }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub row: i64,
    pub col: i64,
}

pub fn parse_addr(a: &str) -> Option<Pos> {
    let t: Vec<char> = jsnum::js_trim(a).chars().collect();
    let mut i = 0;
    if i < t.len() && t[i] == '$' {
        i += 1;
    }
    let s = i;
    while i < t.len() && t[i].is_ascii_alphabetic() {
        i += 1;
    }
    let letters: String = t[s..i].iter().collect();
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    if i < t.len() && t[i] == '$' {
        i += 1;
    }
    let ds = i;
    while i < t.len() && t[i].is_ascii_digit() {
        i += 1;
    }
    if i == ds || i != t.len() {
        return None;
    }
    let digits: String = t[ds..].iter().collect();
    Some(Pos { row: digits.parse::<f64>().unwrap_or(f64::MAX) as i64 - 1, col: col_to_index(&letters) })
}

pub fn norm_range(r: &Range) -> Range {
    Range { r1: r.r1.min(r.r2), r2: r.r1.max(r.r2), c1: r.c1.min(r.c2), c2: r.c1.max(r.c2) }
}

// ---------- Modell ----------

pub fn create_sheet(name: &str) -> Sheet {
    Sheet { name: name.to_string(), ..Default::default() }
}

/// Belegte Groesse `{ rows, cols }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub rows: i64,
    pub cols: i64,
}

pub fn used_bounds(sheet: &Sheet) -> Bounds {
    let (mut rows, mut cols) = (0, 0);
    for k in sheet.cells.keys() {
        let (r, c) = split_key(k);
        if r + 1 > rows {
            rows = r + 1;
        }
        if c + 1 > cols {
            cols = c + 1;
        }
    }
    for m in &sheet.merges {
        rows = rows.max(m.r2 + 1);
        cols = cols.max(m.c2 + 1);
    }
    Bounds { rows, cols }
}

pub fn is_empty_cell(cell: Option<&Cell>) -> bool {
    match cell {
        None => true,
        Some(c) => {
            let v_empty = match &c.v {
                None => true,
                Some(CellValue::Str(s)) => s.is_empty(),
                _ => false,
            };
            let f_empty = c.f.as_deref().map(|f| f.is_empty()).unwrap_or(true);
            v_empty && f_empty && c.s.as_ref().map(|s| s.is_empty()).unwrap_or(true)
        }
    }
}

pub fn set_cell(sheet: &mut Sheet, r: i64, c: i64, cell: Cell) {
    if is_empty_cell(Some(&cell)) {
        sheet.cells.remove(&key(r, c));
    } else {
        sheet.cells.insert(key(r, c), cell);
    }
}

pub fn clone_workbook(wb: &Workbook) -> Workbook {
    wb.clone()
}

// ---------- Eingabe und Anzeige ----------

/// Ergebnis von `parse_input`: `{ v }`, `{ f }` oder `{ v, numFmt }`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Input {
    pub v: Option<CellValue>,
    pub f: Option<String>,
    pub num_fmt: Option<&'static str>,
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn strip_minus(s: &str) -> &str {
    s.strip_prefix('-').unwrap_or(s)
}

/// `-?\d+([.,]\d+)?` (sep: erlaubte Trenner)
fn is_simple_num(s: &str, seps: &[char]) -> bool {
    let b = strip_minus(s);
    match b.find(|c: char| seps.contains(&c)) {
        None => all_digits(b),
        Some(i) => all_digits(&b[..i]) && all_digits(&b[i + 1..]),
    }
}

/// `^-?\d{1,3}(\.\d{3})+(,\d+)?$`
fn is_grouped_num(s: &str) -> bool {
    let b = strip_minus(s);
    let (int_part, frac) = match b.split_once(',') {
        Some((a, f)) => (a, Some(f)),
        None => (b, None),
    };
    if let Some(f) = frac {
        if !all_digits(f) {
            return false;
        }
    }
    let parts: Vec<&str> = int_part.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let first = parts[0];
    if first.is_empty() || first.len() > 3 || !all_digits(first) {
        return false;
    }
    parts[1..].iter().all(|p| p.len() == 3 && all_digits(p))
}

/// `^(-?\d+(?:[.,]\d+)?)\s?<suffix>$` → Zahl.
fn num_with_suffix(s: &str, suffix: char) -> Option<f64> {
    let body = s.strip_suffix(suffix)?;
    let mut chars = body.chars();
    let body = match chars.next_back() {
        Some(c) if c.is_whitespace() => chars.as_str(),
        _ => body,
    };
    if !is_simple_num(body, &['.', ',']) {
        return None;
    }
    Some(jsnum::parse_float(&body.replacen(',', ".", 1)))
}

/// `Date.UTC(y, m0, d) / 86400000 + 25569`
fn date_utc_serial(y: i64, m0: i64, d: i64) -> f64 {
    // Date.UTC: Jahre 0–99 bedeuten 1900–1999
    let y = if (0..=99).contains(&y) { 1900 + y } else { y };
    crate::formula::formulajs::date::days_from_civil_norm(y, m0, d) as f64 + 25569.0
}

/// Wandelt eine Benutzereingabe in Wert, Formel und ggf. Zahlenformat um.
pub fn parse_input(text: Option<&str>) -> Input {
    let Some(t) = text else { return Input::default() };
    if t.starts_with('=') && t.encode_utf16().count() > 1 {
        return Input { f: Some(t[1..].to_string()), ..Default::default() };
    }
    let s = jsnum::js_trim(t);
    if s.is_empty() {
        return Input::default();
    }
    let num = |v: f64| Input { v: Some(CellValue::Num(v)), ..Default::default() };
    if is_simple_num(s, &[',']) {
        return num(jsnum::parse_float(&s.replacen(',', ".", 1)));
    }
    if is_simple_num(s, &['.']) {
        return num(jsnum::parse_float(s));
    }
    if is_grouped_num(s) {
        return num(jsnum::parse_float(&s.replace('.', "").replacen(',', ".", 1)));
    }
    if let Some(v) = num_with_suffix(s, '%') {
        return Input { v: Some(CellValue::Num(v / 100.0)), f: None, num_fmt: Some(NUM_FORMATS.percent) };
    }
    if let Some(v) = num_with_suffix(s, '€') {
        return Input { v: Some(CellValue::Num(v)), f: None, num_fmt: Some(NUM_FORMATS.currency) };
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() == 3
        && (1..=2).contains(&parts[0].len())
        && (1..=2).contains(&parts[1].len())
        && parts[2].len() == 4
        && parts.iter().all(|p| all_digits(p))
    {
        let (d, m, y): (i64, i64, i64) = (parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].parse().unwrap());
        return Input { v: Some(CellValue::Num(date_utc_serial(y, m - 1, d))), f: None, num_fmt: Some(NUM_FORMATS.date) };
    }
    let up = s.to_uppercase();
    if up == "WAHR" || up == "TRUE" {
        return Input { v: Some(CellValue::Bool(true)), ..Default::default() };
    }
    if up == "FALSCH" || up == "FALSE" {
        return Input { v: Some(CellValue::Bool(false)), ..Default::default() };
    }
    Input { v: Some(CellValue::Str(t.to_string())), ..Default::default() }
}

/// Text fuer das Eingabefeld (Rohinhalt).
pub fn input_text(cell: Option<&Cell>) -> String {
    let Some(cell) = cell else { return String::new() };
    if let Some(f) = cell.f.as_deref().filter(|f| !f.is_empty()) {
        return format!("={}", f);
    }
    let nf = cell.s.as_ref().and_then(|s| s.num_fmt.as_deref());
    match &cell.v {
        None => String::new(),
        Some(CellValue::Num(n)) => {
            if fmt_kind(nf) == "date" {
                return format_date(*n);
            }
            if fmt_kind(nf) == "percent" {
                let p = jsnum::str_to_number(&jsnum::to_fixed(n * 100.0, 10));
                return jsnum::num_to_string(p).replacen('.', ",", 1) + "%";
            }
            jsnum::num_to_string(*n).replacen('.', ",", 1)
        }
        Some(CellValue::Bool(b)) => if *b { "WAHR".into() } else { "FALSCH".into() },
        Some(CellValue::Str(s)) => s.clone(),
    }
}

/// Art eines Zahlenformats: general | percent | currency | date | number.
pub fn fmt_kind(num_fmt: Option<&str>) -> &'static str {
    let Some(nf) = num_fmt else { return "general" };
    if nf.is_empty() || nf == "General" || nf == "@" {
        return "general";
    }
    if nf.contains('%') {
        return "percent";
    }
    if nf.contains(['€', '$', '£']) {
        return "currency";
    }
    // Text in Anfuehrungszeichen entfernen: /"[^"]*"/g
    let mut stripped = String::new();
    let mut rest = nf;
    while let Some(i) = rest.find('"') {
        match rest[i + 1..].find('"') {
            Some(j) => {
                stripped.push_str(&rest[..i]);
                rest = &rest[i + 1 + j + 1..];
            }
            None => break,
        }
    }
    stripped.push_str(rest);
    let low: Vec<char> = stripped.to_lowercase().chars().collect();
    let low_s: String = low.iter().collect();
    let dy = low.iter().enumerate().any(|(i, c)| (*c == 'd' || *c == 'y') && (i == 0 || (low[i - 1] != '"' && low[i - 1] != '\\')));
    let mm = ["mm.", "mm/", "mm-", ".mm", "/mm", "-mm", "h:mm"].iter().any(|p| low_s.contains(p));
    if dy || mm {
        return "date";
    }
    if nf.contains('0') {
        return "number";
    }
    "general"
}

fn decimals_of(num_fmt: Option<&str>) -> usize {
    let s = num_fmt.unwrap_or("");
    let b = s.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'0' && i + 1 < b.len() && b[i + 1] == b'.' {
            let n = b[i + 2..].iter().take_while(|c| **c == b'0').count();
            if n > 0 {
                return n;
            }
        }
    }
    0
}

/// Datum der Seriennummer als "TT.MM.JJJJ".
pub fn format_date(serial: f64) -> String {
    let ms = jsnum::math_round((serial - 25569.0) * 86400000.0);
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return "NaN.NaN.NaN".into();
    }
    let days = (ms / 86400000.0).floor() as i64;
    let (y, m, d) = crate::formula::formulajs::date::civil_from_days(days);
    format!("{:02}.{:02}.{}", d, m, y)
}

/// Anzeigetext eines berechneten Werts mit Zahlenformat.
pub fn format_value(v: &Value, num_fmt: Option<&str>) -> String {
    let n = match v {
        Value::Null => return String::new(),
        Value::Err(e) => return e.code.clone(),
        Value::Bool(b) => return if *b { "WAHR".into() } else { "FALSCH".into() },
        Value::Num(n) => *n,
        other => return other.to_js_string(),
    };
    let kind = fmt_kind(num_fmt);
    let dec = decimals_of(num_fmt);
    match kind {
        "percent" => jsnum::de_num(n * 100.0, dec, dec) + " %",
        "currency" => jsnum::de_num(n, dec, dec) + " €",
        "date" => format_date(n),
        "number" => {
            if num_fmt.unwrap_or("").contains(',') {
                jsnum::de_num(n, dec, dec)
            } else {
                jsnum::to_fixed(n, dec).replacen('.', ",", 1)
            }
        }
        _ => {
            if n.is_finite() && n.fract() == 0.0 {
                return jsnum::num_to_string(n);
            }
            jsnum::num_to_string(jsnum::round_precision(n, 12)).replacen('.', ",", 1)
        }
    }
}

// ---------- Zeilen und Spalten ----------

fn shift_cell_map(sheet: &mut Sheet, axis: &str, at: i64, count: i64) {
    let mut next = BTreeMap::new();
    for (k, cell) in std::mem::take(&mut sheet.cells) {
        let (mut r, mut c) = split_key(&k);
        let v = if axis == "row" { r } else { c };
        if count < 0 && v >= at && v < at - count {
            continue;
        }
        let nv = if v >= at { v + count } else { v };
        if axis == "row" {
            r = nv;
        } else {
            c = nv;
        }
        next.insert(key(r, c), cell);
    }
    sheet.cells = next;
}

fn shift_sizes(obj: &BTreeMap<i64, f64>, at: i64, count: i64) -> BTreeMap<i64, f64> {
    let mut out = BTreeMap::new();
    for (&i, &w) in obj {
        if count < 0 && i >= at && i < at - count {
            continue;
        }
        out.insert(if i >= at { i + count } else { i }, w);
    }
    out
}

fn shift_merges(sheet: &mut Sheet, axis: &str, at: i64, count: i64) {
    let row = axis == "row";
    sheet.merges = sheet
        .merges
        .iter()
        .map(|m| {
            let mut n = *m;
            let (a, b) = if row { (n.r1, n.r2) } else { (n.c1, n.c2) };
            let (na, nb) = if count > 0 {
                (if a >= at { a + count } else { a }, if b >= at { b + count } else { b })
            } else {
                let del = -count;
                let map = |v: i64, is_end: bool| {
                    if v < at {
                        v
                    } else if v >= at + del {
                        v - del
                    } else if is_end {
                        at - 1
                    } else {
                        at
                    }
                };
                (map(a, false), map(b, true))
            };
            if row {
                n.r1 = na;
                n.r2 = nb;
            } else {
                n.c1 = na;
                n.c2 = nb;
            }
            n
        })
        .filter(|m| m.r2 >= m.r1 && m.c2 >= m.c1 && (m.r2 > m.r1 || m.c2 > m.c1))
        .collect();
}

/// Fuegt `count` Zeilen/Spalten ab Index `at` ein (count > 0) oder loescht sie
/// (count < 0). Passt Formeln in allen Blaettern an. axis: "row" | "col".
pub fn insert_delete(wb: &mut Workbook, sheet_index: usize, axis: &str, at: i64, count: i64) {
    let sheet = &mut wb.sheets[sheet_index];
    shift_cell_map(sheet, axis, at, count);
    if axis == "row" {
        sheet.row_heights = shift_sizes(&sheet.row_heights, at, count);
        let mut hidden = BTreeSet::new();
        for &r in &sheet.hidden_rows {
            if count < 0 && r >= at && r < at - count {
                continue;
            }
            hidden.insert(if r >= at { r + count } else { r });
        }
        sheet.hidden_rows = hidden;
    } else {
        sheet.col_widths = shift_sizes(&sheet.col_widths, at, count);
    }
    shift_merges(sheet, axis, at, count);
    let name = sheet.name.clone();
    for s in wb.sheets.iter_mut() {
        let sname = s.name.clone();
        for cell in s.cells.values_mut() {
            if let Some(f) = cell.f.as_mut().filter(|f| !f.is_empty()) {
                *f = shift_formula(f, &sname, &name, axis, at, count);
            }
        }
    }
}

pub fn rename_sheet(wb: &mut Workbook, index: usize, new_name: &str) {
    let old = std::mem::replace(&mut wb.sheets[index].name, new_name.to_string());
    for s in wb.sheets.iter_mut() {
        for cell in s.cells.values_mut() {
            if let Some(f) = cell.f.as_mut().filter(|f| !f.is_empty()) {
                *f = rename_sheet_in_formula(f, &old, new_name);
            }
        }
    }
}

// ---------- Bereiche ----------

/// Kopierte Zellen `{ origin: { row, col }, rows }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub origin: Pos,
    pub rows: Vec<Vec<Option<Cell>>>,
}

/// Kopiert Zellen eines Bereichs (fuer Zwischenablage).
pub fn copy_range(sheet: &Sheet, range: &Range) -> Clip {
    let r = norm_range(range);
    let mut rows = Vec::new();
    for i in r.r1..=r.r2 {
        let mut row = Vec::new();
        for j in r.c1..=r.c2 {
            row.push(sheet.cells.get(&key(i, j)).cloned());
        }
        rows.push(row);
    }
    Clip { origin: Pos { row: r.r1, col: r.c1 }, rows }
}

/// Fuegt kopierte Zellen ab (row, col) ein, verschiebt relative Formelbezuege.
pub fn paste_cells(sheet: &mut Sheet, clip: &Clip, row: i64, col: i64) {
    let dr = row - clip.origin.row;
    let dc = col - clip.origin.col;
    for (i, cells) in clip.rows.iter().enumerate() {
        for (j, cell) in cells.iter().enumerate() {
            let (rr, cc) = (row + i as i64, col + j as i64);
            let Some(cell) = cell else {
                sheet.cells.remove(&key(rr, cc));
                continue;
            };
            let mut copy = cell.clone();
            if let Some(f) = copy.f.as_mut().filter(|f| !f.is_empty()) {
                *f = translate_formula(f, dr, dc);
            }
            set_cell(sheet, rr, cc, copy);
        }
    }
}

/// keep_style: JS-Standardwert `true`.
pub fn clear_range(sheet: &mut Sheet, range: &Range, keep_style: Option<bool>) {
    let keep_style = keep_style.unwrap_or(true);
    let r = norm_range(range);
    for i in r.r1..=r.r2 {
        for j in r.c1..=r.c2 {
            let Some(cell) = sheet.cells.get(&key(i, j)) else { continue };
            if keep_style && cell.s.is_some() {
                let s = cell.s.clone();
                set_cell(sheet, i, j, Cell { v: None, s, ..Default::default() });
            } else {
                sheet.cells.remove(&key(i, j));
            }
        }
    }
}

/// Fuellt die oberste Zeile des Bereichs nach unten aus (Strg+D).
pub fn fill_down(sheet: &mut Sheet, range: &Range) {
    let r = norm_range(range);
    for j in r.c1..=r.c2 {
        let src = sheet.cells.get(&key(r.r1, j)).cloned();
        for i in r.r1 + 1..=r.r2 {
            let Some(src) = &src else {
                sheet.cells.remove(&key(i, j));
                continue;
            };
            let mut copy = src.clone();
            if let Some(f) = copy.f.as_mut().filter(|f| !f.is_empty()) {
                *f = translate_formula(f, i - r.r1, 0);
            }
            set_cell(sheet, i, j, copy);
        }
    }
}

/// Text der Zellen als Tab-getrennte Zeilen (fuer externe Programme).
pub fn range_to_tsv<T>(rows: &[Vec<T>], display: impl Fn(usize, usize) -> String) -> String {
    rows.iter()
        .enumerate()
        .map(|(i, row)| (0..row.len()).map(|j| display(i, j).replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
    let t = text.replace("\r\n", "\n").replace('\r', "\n");
    let t = t.strip_suffix('\n').unwrap_or(&t);
    t.split('\n').map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

fn sort_rank(v: &Value) -> i32 {
    match v {
        Value::Null => 3,
        Value::Str(s) if s.is_empty() => 3,
        Value::Num(_) => 0,
        Value::Str(_) => 1,
        _ => 2,
    }
}

/// Sortiert die Zeilen eines Bereichs nach einer Spalte. Formeln wandern mit ihrer Zeile.
pub fn sort_range(sheet: &mut Sheet, range: &Range, col: i64, ascending: bool, value_of: impl Fn(i64, i64) -> Value) {
    let r = norm_range(range);
    struct Row {
        cells: Vec<Option<Cell>>,
        sort_val: Value,
        from: i64,
    }
    let mut rows = Vec::new();
    for i in r.r1..=r.r2 {
        let cells = (r.c1..=r.c2).map(|j| sheet.cells.get(&key(i, j)).cloned()).collect();
        rows.push(Row { cells, sort_val: value_of(i, col), from: i });
    }
    rows.sort_by(|a, b| {
        let (ra, rb) = (sort_rank(&a.sort_val), sort_rank(&b.sort_val));
        if ra == 3 || rb == 3 {
            return ra.cmp(&rb); // leere Zellen immer ans Ende
        }
        let mut d = (ra - rb) as f64;
        if d == 0.0 {
            if ra == 0 {
                let (Value::Num(x), Value::Num(y)) = (&a.sort_val, &b.sort_val) else { unreachable!() };
                d = x - y;
            } else {
                d = jsnum::locale_compare_de_numeric_base(&a.sort_val.to_js_string(), &b.sort_val.to_js_string()) as i32 as f64;
            }
        }
        let d = if ascending { d } else { -d };
        d.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
    });
    // Wie in Excel: Formeln wandern mit ihrer Zeile, relative Bezuege folgen.
    for (idx, row) in rows.into_iter().enumerate() {
        let target = r.r1 + idx as i64;
        for (j, cell) in row.cells.into_iter().enumerate() {
            let k = key(target, r.c1 + j as i64);
            let Some(mut cell) = cell else {
                sheet.cells.remove(&k);
                continue;
            };
            if target != row.from {
                if let Some(f) = cell.f.as_mut().filter(|f| !f.is_empty()) {
                    *f = translate_formula(f, target - row.from, 0);
                }
            }
            sheet.cells.insert(k, cell);
        }
    }
}

/// Berechnet die durch den Filter versteckten Zeilen.
pub fn apply_filter(sheet: &mut Sheet, display_of: impl Fn(i64, i64) -> String) {
    sheet.hidden_rows = BTreeSet::new();
    let Some(f) = sheet.filter.clone() else { return };
    let rows = used_bounds(sheet).rows;
    for r in f.row + 1..rows {
        for (col, hidden) in &f.hidden {
            if !hidden.is_empty() && hidden.contains(&display_of(r, *col)) {
                sheet.hidden_rows.insert(r);
                break;
            }
        }
    }
}

/// Findet die Zusammenfuehrung, die (r, c) enthaelt.
pub fn merge_at(sheet: &Sheet, r: i64, c: i64) -> Option<&Range> {
    sheet.merges.iter().find(|m| r >= m.r1 && r <= m.r2 && c >= m.c1 && c <= m.c2)
}

pub fn merge_range(sheet: &mut Sheet, range: &Range) {
    let r = norm_range(range);
    if r.r1 == r.r2 && r.c1 == r.c2 {
        return;
    }
    sheet.merges.retain(|m| m.r2 < r.r1 || m.r1 > r.r2 || m.c2 < r.c1 || m.c1 > r.c2);
    // Nur die linke obere Zelle behaelt ihren Inhalt.
    for i in r.r1..=r.r2 {
        for j in r.c1..=r.c2 {
            if i == r.r1 && j == r.c1 {
                continue;
            }
            sheet.cells.remove(&key(i, j));
        }
    }
    sheet.merges.push(r);
}

pub fn unmerge_range(sheet: &mut Sheet, range: &Range) {
    let r = norm_range(range);
    sheet.merges.retain(|m| m.r2 < r.r1 || m.r1 > r.r2 || m.c2 < r.c1 || m.c1 > r.c2);
}

/// base: JS-Standardwert "Tabelle".
pub fn unique_sheet_name(wb: &Workbook, base: Option<&str>) -> String {
    let base = base.unwrap_or("Tabelle");
    let mut i = wb.sheets.len() + 1;
    let names: std::collections::HashSet<String> = wb.sheets.iter().map(|s| s.name.to_lowercase()).collect();
    while names.contains(&format!("{}{}", base, i).to_lowercase()) {
        i += 1;
    }
    format!("{}{}", base, i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::Value;

    fn sv(s: &Sheet, r: i64, c: i64) -> Option<&Cell> {
        s.cells.get(&key(r, c))
    }

    #[test]
    fn adressen() {
        assert_eq!(col_to_index("A"), 0);
        assert_eq!(col_to_index("Z"), 25);
        assert_eq!(col_to_index("AA"), 26);
        assert_eq!(index_to_col(27), "AB");
        assert_eq!(index_to_col(col_to_index("XFD")), "XFD");
        assert_eq!(parse_addr(" $B$3 "), Some(Pos { row: 2, col: 1 }));
        assert_eq!(parse_addr("B"), None);
    }

    #[test]
    fn eingabe_erkennt_deutsche_zahlen_prozent_datum_formeln() {
        let num = |v: f64| Input { v: Some(CellValue::Num(v)), ..Default::default() };
        assert_eq!(parse_input(Some("1,5")), num(1.5));
        assert_eq!(parse_input(Some("1.234,5")), num(1234.5));
        assert_eq!(parse_input(Some("12%")), Input { v: Some(CellValue::Num(0.12)), f: None, num_fmt: Some(NUM_FORMATS.percent) });
        assert_eq!(parse_input(Some("=A1+1")), Input { f: Some("A1+1".into()), ..Default::default() });
        assert_eq!(parse_input(Some("31.10.2026")).num_fmt, Some(NUM_FORMATS.date));
        assert_eq!(parse_input(Some("31.10.2026")).v, Some(CellValue::Num(46326.0)));
        assert_eq!(parse_input(Some("Hallo")), Input { v: Some(CellValue::Str("Hallo".into())), ..Default::default() });
        assert_eq!(parse_input(Some("wahr")).v, Some(CellValue::Bool(true)));
        assert_eq!(parse_input(Some("5 €")).num_fmt, Some(NUM_FORMATS.currency));
        assert_eq!(parse_input(None), Input::default());
    }

    #[test]
    fn formatiert_werte() {
        assert_eq!(format_value(&Value::Num(1234.5), Some(NUM_FORMATS.number)), "1.234,50");
        assert_eq!(format_value(&Value::Num(0.125), Some(NUM_FORMATS.percent)), "12,50 %");
        assert_eq!(format_value(&Value::Num(3.0), Some(NUM_FORMATS.currency)), "3,00 €");
        assert_eq!(format_value(&Value::Num(46326.0), Some(NUM_FORMATS.date)), "31.10.2026");
        assert_eq!(format_value(&Value::Num(0.1 + 0.2), None), "0,3");
        assert_eq!(fmt_kind(Some("m/d/yy")), "date");
        assert_eq!(fmt_kind(Some("0.0")), "number");
        assert_eq!(format_value(&Value::Num(2.5), Some("0.0")), "2,5");
        assert_eq!(format_value(&Value::err("#N/A"), None), "#N/A");
        assert_eq!(format_value(&Value::Bool(true), None), "WAHR");
    }

    #[test]
    fn eingabetext() {
        let c = Cell { v: Some(CellValue::Num(0.125)), s: Some(Style { num_fmt: Some(NUM_FORMATS.percent.into()), ..Default::default() }), ..Default::default() };
        assert_eq!(input_text(Some(&c)), "12,5%");
        assert_eq!(input_text(Some(&Cell::value(CellValue::Num(1.5)))), "1,5");
        assert_eq!(input_text(Some(&Cell::formula("A1"))), "=A1");
        assert_eq!(input_text(Some(&Cell::value(CellValue::Bool(false)))), "FALSCH");
    }

    #[test]
    fn fuegt_zeilen_ein_und_passt_formeln_an() {
        let mut wb = Workbook { sheets: vec![create_sheet("S1")], ..Default::default() };
        {
            let s = &mut wb.sheets[0];
            s.cells.insert(key(0, 0), Cell::value(CellValue::Num(1.0)));
            s.cells.insert(key(1, 0), Cell::value(CellValue::Num(2.0)));
            s.cells.insert(key(2, 0), Cell::formula("SUM(A1:A2)"));
        }
        insert_delete(&mut wb, 0, "row", 1, 1);
        let s = &wb.sheets[0];
        assert_eq!(sv(s, 2, 0).unwrap().v, Some(CellValue::Num(2.0)));
        assert_eq!(sv(s, 3, 0).unwrap().f.as_deref(), Some("SUM(A1:A3)"));
        insert_delete(&mut wb, 0, "row", 0, -1);
        assert_eq!(sv(&wb.sheets[0], 2, 0).unwrap().f.as_deref(), Some("SUM(#REF!:A2)"));
    }

    #[test]
    fn fuellt_nach_unten_aus_und_fuegt_kopien_relativ_ein() {
        let mut s = create_sheet("S1");
        s.cells.insert(key(0, 1), Cell::formula("A1*2"));
        fill_down(&mut s, &Range { r1: 0, c1: 1, r2: 2, c2: 1 });
        assert_eq!(sv(&s, 2, 1).unwrap().f.as_deref(), Some("A3*2"));
        let clip = copy_range(&s, &Range { r1: 0, c1: 1, r2: 0, c2: 1 });
        paste_cells(&mut s, &clip, 5, 3);
        assert_eq!(sv(&s, 5, 3).unwrap().f.as_deref(), Some("C6*2"));
    }

    #[test]
    fn sortiert_leere_zellen_ans_ende() {
        let mut s = create_sheet("S1");
        for (i, v) in [Some(3.0), None, Some(1.0), Some(2.0)].iter().enumerate() {
            if let Some(v) = v {
                s.cells.insert(key(i as i64, 0), Cell::value(CellValue::Num(*v)));
            }
        }
        let snap = s.clone();
        sort_range(&mut s, &Range { r1: 0, c1: 0, r2: 3, c2: 0 }, 0, false, |r, c| snap.cells.get(&key(r, c)).map(|c| c.v_value()).unwrap_or(Value::Null));
        let got: Vec<Option<CellValue>> = (0..4).map(|r| sv(&s, r, 0).and_then(|c| c.v.clone())).collect();
        assert_eq!(got, vec![Some(CellValue::Num(3.0)), Some(CellValue::Num(2.0)), Some(CellValue::Num(1.0)), None]);
    }

    #[test]
    fn nimmt_formeln_beim_sortieren_mit_ihrer_zeile_mit() {
        let mut s = create_sheet("S1");
        s.cells.insert(key(0, 0), Cell::value(CellValue::Num(1.0)));
        s.cells.insert(key(0, 1), Cell::formula("A1*2"));
        s.cells.insert(key(1, 0), Cell::value(CellValue::Num(5.0)));
        s.cells.insert(key(1, 1), Cell::formula("A2*2"));
        let snap = s.clone();
        sort_range(&mut s, &Range { r1: 0, c1: 0, r2: 1, c2: 1 }, 0, false, |r, c| snap.cells.get(&key(r, c)).map(|c| c.v_value()).unwrap_or(Value::Null));
        assert_eq!(sv(&s, 0, 0).unwrap().v, Some(CellValue::Num(5.0)));
        assert_eq!(sv(&s, 0, 1).unwrap().f.as_deref(), Some("A1*2"));
        assert_eq!(sv(&s, 1, 1).unwrap().f.as_deref(), Some("A2*2"));
    }

    #[test]
    fn verbindet_zellen_und_behaelt_nur_oben_links() {
        let mut s = create_sheet("S1");
        s.cells.insert(key(0, 0), Cell::value(CellValue::Str("a".into())));
        s.cells.insert(key(0, 1), Cell::value(CellValue::Str("b".into())));
        merge_range(&mut s, &Range { r1: 0, c1: 0, r2: 1, c2: 1 });
        assert_eq!(s.merges.len(), 1);
        assert!(!s.cells.contains_key(&key(0, 1)));
        assert!(merge_at(&s, 1, 1).is_some());
        unmerge_range(&mut s, &Range { r1: 1, c1: 1, r2: 1, c2: 1 });
        assert!(s.merges.is_empty());
    }

    #[test]
    fn liest_tab_getrennten_text() {
        assert_eq!(parse_tsv("a\tb\r\nc\td\n"), vec![vec!["a", "b"], vec!["c", "d"]]);
        let rows = vec![vec![1, 2], vec![3, 4]];
        assert_eq!(range_to_tsv(&rows, |i, j| format!("x\t{}{}", i, j)), "x 00\tx 01\nx 10\tx 11");
    }

    #[test]
    fn filter_und_namen() {
        let mut s = create_sheet("S1");
        for (i, t) in ["Kopf", "a", "b", "a"].iter().enumerate() {
            s.cells.insert(key(i as i64, 0), Cell::value(CellValue::Str(t.to_string())));
        }
        let mut hidden = BTreeMap::new();
        hidden.insert(0, vec!["a".to_string()]);
        s.filter = Some(Filter { row: 0, c1: 0, c2: 0, hidden });
        let snap = s.clone();
        apply_filter(&mut s, |r, c| format_value(&snap.cells.get(&key(r, c)).map(|c| c.v_value()).unwrap_or(Value::Null), None));
        assert_eq!(s.hidden_rows.iter().copied().collect::<Vec<_>>(), vec![1, 3]);
        let wb = Workbook { sheets: vec![create_sheet("Tabelle2")], ..Default::default() };
        assert_eq!(unique_sheet_name(&wb, None), "Tabelle3");
    }

    #[test]
    fn json_form() {
        let mut s = create_sheet("S1");
        s.cells.insert(key(0, 0), Cell::value(CellValue::Num(1.0)));
        s.col_widths.insert(2, 120.0);
        s.hidden_rows.insert(4);
        let wb = Workbook { sheets: vec![s], source: Some(Source { kind: "csv".into(), delim: Some(";".into()), ..Default::default() }), default_font: None };
        let j = serde_json::to_value(&wb).unwrap();
        assert_eq!(
            j,
            serde_json::json!({
                "sheets": [{ "name": "S1", "cells": { "0,0": { "v": 1.0 } }, "colWidths": { "2": 120.0 }, "rowHeights": {},
                  "merges": [], "frozen": { "rows": 0, "cols": 0 }, "hiddenRows": [4], "filter": null }],
                "source": { "type": "csv", "delim": ";" }
            })
        );
        let back: Workbook = serde_json::from_value(j).unwrap();
        assert_eq!(back, wb);
    }
}
