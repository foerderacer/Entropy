//! Vorbild: src/modules/viewers/sheet-io.js
//!
//! Laden und Speichern von Tabellen.
//! .xlsx/.xlsm: im Original ExcelJS, hier eigener Leser (zip + quick-xml) und
//! rust_xlsxwriter zum Schreiben. .xls/.ods: im Original SheetJS, hier calamine zum
//! Lesen und eigene Schreiber. .csv: eigener Leser/Schreiber mit Trennzeichen-Erkennung.
//!
//! Zusaetzlich (Vorbild: src/modules/excel-wizard.js, `XLSX.read`): `read_excel` liefert
//! Blattnamen und Zellwerte fuer den Excel-Import-Assistenten.
//! Und (Vorbild: src/modules/viewers/sheet-editor.js, `value()`): `WorkbookCalc` berechnet
//! Formelwerte fuer das Speichern.

mod biff8;
mod layout;
mod sheetjs;
mod xlsx;
mod xlsx_merge;
mod xml;

use crate::formula::{evaluate, parse, Ctx, FormulaError, Value, ERR};
use crate::sheet_model::{col_to_index, create_sheet, key, parse_input, used_bounds, Cell, CellValue, Range, Source, Style, Workbook};
pub use crate::excel_wizard::{ExcelSheet, ExcelWorkbook};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// Signatur von `computeValue(sheetName, r, c)`.
pub type ComputeValue<'a> = &'a dyn Fn(&str, i64, i64) -> Value;

/// `parseRangeRef`: "A1", "A1:B2", "Blatt!$A$1:$B$2" → Bereich.
pub fn parse_range_ref(reference: &str) -> Option<Range> {
    let re = regex::Regex::new(r"(?i)^\$?([A-Z]+)\$?(\d+)(?::\$?([A-Z]+)\$?(\d+))?$").unwrap();
    let strip = regex::Regex::new(r"^.*!").unwrap();
    let s = strip.replace(reference, "");
    let m = re.captures(&s)?;
    let num = |x: &str| x.parse::<f64>().unwrap_or(f64::NAN);
    let r1 = num(&m[2]) as i64 - 1;
    let c1 = col_to_index(&m[1].to_uppercase());
    Some(Range {
        r1,
        c1,
        r2: m.get(4).map(|x| num(x.as_str()) as i64 - 1).unwrap_or(r1),
        c2: m.get(3).map(|x| col_to_index(&x.as_str().to_uppercase())).unwrap_or(c1),
    })
}

/// `extOf(path)`: Endung in Kleinbuchstaben.
fn ext_of(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[i + 1..].to_lowercase(),
        _ => String::new(),
    }
}

// ---------- CSV ----------

const CP1252: [char; 32] = [
    '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}', '\u{17E}', '\u{178}',
];

/// `decodeText`: UTF-8 (BOM entfernt), sonst Windows-1252.
pub fn decode_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.strip_prefix('\u{FEFF}').unwrap_or(s).to_string(),
        Err(_) => bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { CP1252[(b - 0x80) as usize] } else { b as char }).collect(),
    }
}

/// `detectDelimiter`: haeufigstes Zeichen aus `; , \t` in der ersten Zeile, sonst ','.
pub fn detect_delimiter(text: &str) -> &'static str {
    let first = text.split('\n').next().unwrap_or("");
    let first = first.strip_suffix('\r').unwrap_or(first);
    let mut counts: Vec<(&'static str, usize)> = [";", ",", "\t"].iter().map(|d| (*d, first.matches(d).count())).collect();
    // stabile Sortierung absteigend wie Array.prototype.sort
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    if counts[0].1 > 0 { counts[0].0 } else { "," }
}

/// `parseCsv`
pub fn parse_csv(text: &str, delim: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let d: Vec<char> = delim.chars().collect();
    let is_delim = |ch: char| d.len() == 1 && ch == d[0];
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_q = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_q {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    field.push('"');
                    i += 1;
                } else {
                    in_q = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.is_empty() {
            in_q = true;
        } else if is_delim(ch) {
            row.push(std::mem::take(&mut field));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(ch);
        }
        i += 1;
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn load_csv(bytes: &[u8]) -> Workbook {
    let text = decode_text(bytes);
    let delim = detect_delimiter(&text);
    let mut sheet = create_sheet("Tabelle1");
    for (r, row) in parse_csv(&text, delim).iter().enumerate() {
        for (c, val) in row.iter().enumerate() {
            if val.is_empty() {
                continue;
            }
            let p = parse_input(Some(val));
            let mut cell = if p.f.is_some() { Cell::value(CellValue::Str(val.clone())) } else { Cell { v: p.v.clone(), ..Default::default() } };
            if let Some(nf) = p.num_fmt {
                cell.s = Some(Style { num_fmt: Some(nf.to_string()), ..Default::default() });
            }
            sheet.cells.insert(key(r as i64, c as i64), cell);
        }
    }
    Workbook { sheets: vec![sheet], source: Some(Source { kind: "csv".into(), delim: Some(delim.into()), ..Default::default() }), default_font: None }
}

fn csv_field(v: &Value, delim: &str) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::Err(e) => e.code.clone(),
        Value::Num(_) => {
            let t = v.to_js_string();
            if delim == ";" { t.replacen('.', ",", 1) } else { t }
        }
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        other => other.to_js_string(),
    };
    if s.contains(['"', '\n', '\r']) || s.contains(delim) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn save_csv(wb: &Workbook, compute_value: ComputeValue) -> Vec<u8> {
    let Some(sheet) = wb.sheets.first() else { return b"\n".to_vec() };
    let delim = wb.source.as_ref().and_then(|s| s.delim.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| ",".into());
    let (mut max_r, mut max_c) = (-1i64, -1i64);
    for k in sheet.cells.keys() {
        let (r, c) = crate::sheet_model::split_key(k);
        max_r = max_r.max(r);
        max_c = max_c.max(c);
    }
    let mut lines = Vec::new();
    for r in 0..=max_r {
        let mut fields = Vec::new();
        for c in 0..=max_c {
            let v = match sheet.cells.get(&key(r, c)) {
                Some(cell) if cell.f.is_some() => compute_value(&sheet.name, r, c),
                Some(cell) => cell.v_value(),
                None => Value::Null,
            };
            fields.push(csv_field(&v, &delim));
        }
        lines.push(fields.join(&delim));
    }
    (lines.join("\n") + "\n").into_bytes()
}

// ---------- Oeffentliche Schnittstelle ----------

/// `loadWorkbook(path, bytes)`
pub fn load_workbook(path: &str, bytes: &[u8]) -> Result<Workbook, String> {
    let ext = ext_of(path);
    if ext == "csv" {
        return Ok(load_csv(bytes));
    }
    if ext == "xlsx" || ext == "xlsm" {
        return xlsx::load_xlsx(bytes);
    }
    sheetjs::load_book(bytes, &ext)
}

/// `saveWorkbook(wb, computeValue)` (Format nach `wb.source.type`).
pub fn save_workbook(wb: &Workbook, compute_value: ComputeValue) -> Result<Vec<u8>, String> {
    save_workbook_with_original(wb, compute_value, None)
}

/// Wie `save_workbook`; bei xlsx werden aus `original` (Inhalt der geladenen Datei) Diagramme,
/// Bilder, Kommentare, bedingte Formatierung, Gueltigkeitsregeln, Links und das Farbschema uebernommen.
pub fn save_workbook_with_original(wb: &Workbook, compute_value: ComputeValue, original: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let kind = wb.source.as_ref().map(|s| s.kind.as_str()).unwrap_or("");
    match kind {
        "csv" => Ok(save_csv(wb, compute_value)),
        "xlsx" => xlsx::save_xlsx(wb, compute_value, original),
        other => sheetjs::save_book(wb, compute_value, other),
    }
}

/// `saveLossHint(type)`: Hinweis, was beim Speichern im jeweiligen Format verloren gehen kann.
pub fn save_loss_hint(kind: &str) -> &'static str {
    match kind {
        "csv" => "CSV speichert nur Werte des ersten Blatts. Formeln, Formatierung und weitere Blaetter gehen verloren.",
        "xlsx" => "Diagramme, Bilder und Kommentare bleiben erhalten, verrutschen aber, wenn Zeilen oder Spalten eingefuegt oder geloescht werden.",
        _ => "Formatierung (Schrift, Farben, Rahmen), Diagramme und Bilder gehen beim Speichern in diesem Format verloren.",
    }
}

// ---------- Berechnung (Vorbild: sheet-editor.js value()) ----------

/// Berechnet Zellwerte einer Arbeitsmappe mit Zwischenspeicher und Zirkelerkennung
/// (`#ZIRKEL!`) wie `SheetEditor.value()`.
pub struct WorkbookCalc<'a> {
    wb: &'a Workbook,
    cache: RefCell<HashMap<String, Value>>,
    computing: RefCell<HashSet<String>>,
}

impl<'a> WorkbookCalc<'a> {
    /// Setzt wie sheet-editor.js beim Laden (`setFunctions(formulajs)`) die Funktionsbibliothek.
    pub fn new(wb: &'a Workbook) -> Self {
        crate::formula::set_functions(Some(crate::formula::formulajs::table()));
        WorkbookCalc { wb, cache: RefCell::new(HashMap::new()), computing: RefCell::new(HashSet::new()) }
    }

    fn sheet_by_name(&self, name: &str) -> Option<&'a crate::sheet_model::Sheet> {
        let low = name.to_lowercase();
        self.wb.sheets.iter().find(|s| s.name.to_lowercase() == low)
    }

    /// `value(sheetName, r, c)`
    pub fn value(&self, sheet_name: &str, r: i64, c: i64) -> Value {
        let Some(sheet) = self.sheet_by_name(sheet_name) else { return Value::Err(FormulaError::new(ERR::REF)) };
        let Some(cell) = sheet.cells.get(&key(r, c)) else { return Value::Null };
        let Some(f) = &cell.f else { return cell.v_value() };
        let ck = format!("{}|{},{}", sheet.name, r, c);
        if let Some(v) = self.cache.borrow().get(&ck) {
            return v.clone();
        }
        if self.computing.borrow().contains(&ck) {
            return Value::Err(FormulaError::new(ERR::CIRC));
        }
        self.computing.borrow_mut().insert(ck.clone());
        let get = |s: &str, rr: i64, cc: i64| self.value(s, rr, cc);
        let rows = |s: &str| used_bounds(self.sheet_by_name(s).unwrap_or(sheet)).rows;
        let mut v = match parse(f) {
            Ok(ast) => evaluate(&ast, &Ctx { sheet: sheet.name.clone(), get_value: &get, used_rows: Some(&rows) }),
            Err(e) => Value::Err(e),
        };
        if let Value::Arr(a) = &v {
            v = match a.first() {
                Some(Value::Arr(row)) => row.first().cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
        }
        self.computing.borrow_mut().remove(&ck);
        self.cache.borrow_mut().insert(ck, v.clone());
        v
    }
}

// ---------- Excel-Import-Assistent (Vorbild: excel-wizard.js, XLSX.read) ----------

/// Zellen (Zeile, Spalte, Wert) → Raster ab A1 bis zur letzten belegten Zeile/Spalte, Luecken `null`.
fn grid(cells: Vec<(i64, i64, serde_json::Value)>) -> Vec<Vec<serde_json::Value>> {
    let cells: Vec<_> = cells.into_iter().filter(|(_, _, v)| !v.is_null()).collect();
    let rows = cells.iter().map(|(r, _, _)| r + 1).max().unwrap_or(0).max(0) as usize;
    let cols = cells.iter().map(|(_, c, _)| c + 1).max().unwrap_or(0).max(0) as usize;
    let mut out = vec![vec![serde_json::Value::Null; cols]; rows];
    for (r, c, v) in cells {
        if r >= 0 && c >= 0 {
            out[r as usize][c as usize] = v;
        }
    }
    out
}

/// Liest Blattnamen und Zellwerte (xlsx, xlsm, xls, ods, csv) fuer den Excel-Import-Assistenten.
/// Ergebnis (Vertrag von `excel_read`): `{ sheets: [{ name, cells: [[wert|null, ...], ...] }] }`,
/// belegter Bereich ab A1, Werte Zahl/String/Bool/null, Fehlerwerte als Text.
// ABWEICHUNG: Das Original liest im Browser mit SheetJS (`XLSX.read`); hier calamine.
pub fn read_excel(path: &str, bytes: &[u8]) -> Result<ExcelWorkbook, String> {
    if ext_of(path) == "csv" {
        // ABWEICHUNG: CSV mit dem eigenen Leser (SheetJS hat einen eigenen CSV-Parser)
        let wb = load_csv(bytes);
        let s = &wb.sheets[0];
        let mut cells = Vec::new();
        for (k, cell) in &s.cells {
            let (r, c) = crate::sheet_model::split_key(k);
            let v = match &cell.v {
                Some(CellValue::Num(n)) => serde_json::json!(n),
                Some(CellValue::Bool(b)) => serde_json::json!(b),
                Some(CellValue::Str(t)) => serde_json::json!(t),
                None => serde_json::Value::Null,
            };
            cells.push((r, c, v));
        }
        return Ok(ExcelWorkbook { sheets: vec![ExcelSheet { name: "Sheet1".into(), cells: grid(cells) }] });
    }
    sheetjs::read_values(bytes)
}

#[cfg(test)]
mod tests;
