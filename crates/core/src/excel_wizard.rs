//! Vorbild: src/modules/excel-wizard.js (reine Teile) und test/excel-wizard.test.js
//!
//! ABWEICHUNG: Das Original liest Excel mit SheetJS im Browser (`sheet['B3'].v`). Hier liefert der
//! Tauri-Befehl `excel_read` ein Arbeitsbuch `{ sheets: [{ name, cells: [[wert|null, ...], ...] }] }`
//! (belegter Bereich ab A1, Werte als Zahl/String/Bool/null). Eine Zelle `cells[r][c]` ist die Zelle
//! Zeile r, Spalte c (0-basiert); fehlende Zeilen/Spalten und `null` sind leere Zellen.
use serde::{Deserialize, Serialize};
use serde_json::Value;

// Grenzen gegen Haenger bei sehr grossen Blaettern
pub const PREVIEW_MAX_ROWS: i64 = 200;
pub const PREVIEW_MAX_COLS: i64 = 50;
pub const IMPORT_MAX_CELLS: i64 = 50000;

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct ExcelSheet {
    pub name: String,
    #[serde(default)]
    pub cells: Vec<Vec<Value>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct ExcelWorkbook {
    #[serde(default)]
    pub sheets: Vec<ExcelSheet>,
}

impl ExcelWorkbook {
    pub fn sheet(&self, name: &str) -> Option<&ExcelSheet> {
        self.sheets.iter().find(|s| s.name == name)
    }
}

/// Bereich mit 0-basierten Zeilen/Spalten (Ende einschliesslich).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start_col: i64,
    pub start_row: i64,
    pub end_col: i64,
    pub end_row: i64,
}

pub fn col_letter_to_index(col: &str) -> i64 {
    let mut result: i64 = 0;
    for ch in col.to_uppercase().chars() {
        result = result * 26 + (ch as i64 - 64);
    }
    result - 1
}

pub fn col_index_to_letter(idx: i64) -> String {
    let mut s = String::new();
    let mut n = idx + 1;
    while n > 0 {
        let rem = (n - 1) % 26;
        s.insert(0, (65 + rem as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn parse_int(digits: &str) -> i64 {
    // parseInt: sehr grosse Zahlen werden zu grossen Gleitkommazahlen; hier saturierend
    digits.parse::<f64>().map(|f| f as i64).unwrap_or(0)
}

/// `/^([A-Z]+)(\d+):([A-Z]+)(\d+)$/` auf `range.trim().toUpperCase()`
pub fn parse_range_string(range: &str) -> Option<Range> {
    let up = range.trim().to_uppercase();
    let (a, b) = up.split_once(':')?;
    fn cell(s: &str) -> Option<(&str, &str)> {
        let i = s.find(|c: char| !c.is_ascii_uppercase())?;
        let (letters, digits) = s.split_at(i);
        if i == 0 || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some((letters, digits))
    }
    let (c1, r1) = cell(a)?;
    let (c2, r2) = cell(b)?;
    Some(Range {
        start_col: col_letter_to_index(c1),
        start_row: parse_int(r1) - 1,
        end_col: col_letter_to_index(c2),
        end_row: parse_int(r2) - 1,
    })
}

/// JS `String(number)`
pub fn js_number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let neg = n < 0.0;
    let e = format!("{:e}", n.abs());
    let (mant, exp) = e.split_once('e').unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let exp: i32 = exp.parse().unwrap();
    let k = digits.len() as i32;
    let nn = exp + 1;
    let body = if k <= nn && nn <= 21 {
        format!("{digits}{}", "0".repeat((nn - k) as usize))
    } else if 0 < nn && nn <= 21 {
        format!("{}.{}", &digits[..nn as usize], &digits[nn as usize..])
    } else if -6 < nn && nn <= 0 {
        format!("0.{}{digits}", "0".repeat((-nn) as usize))
    } else {
        let e = nn - 1;
        let sign = if e < 0 { '-' } else { '+' };
        if k == 1 {
            format!("{digits}e{sign}{}", e.abs())
        } else {
            format!("{}.{}e{sign}{}", &digits[..1], &digits[1..], e.abs())
        }
    };
    if neg { format!("-{body}") } else { body }
}

/// `String(cell.v ?? '')`
pub fn cell_to_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_f64() {
            Some(f) => js_number_to_string(f),
            None => n.to_string(),
        },
        _ => String::new(),
    }
}

fn cell_at(sheet: &ExcelSheet, r: i64, c: i64) -> Option<&Value> {
    if r < 0 || c < 0 {
        return None;
    }
    sheet.cells.get(r as usize).and_then(|row| row.get(c as usize))
}

pub fn slice_sheet_data(sheet: &ExcelSheet, range: &Range) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut r = range.start_row;
    while r <= range.end_row {
        let mut row = Vec::new();
        let mut c = range.start_col;
        while c <= range.end_col {
            row.push(cell_at(sheet, r, c).map(cell_to_string).unwrap_or_default());
            c += 1;
        }
        rows.push(row);
        r += 1;
    }
    rows
}

fn has_value(v: &Value) -> bool {
    !matches!(v, Value::Null) && v.as_str() != Some("")
}

/// Tatsaechlich belegter Bereich eines Blatts (Zellen ohne Wert und leere Texte zaehlen nicht).
pub fn used_range(sheet: &ExcelSheet) -> Option<Range> {
    let (mut sr, mut sc, mut er, mut ec) = (i64::MAX, i64::MAX, -1i64, -1i64);
    for (r, row) in sheet.cells.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            if !has_value(v) {
                continue;
            }
            let (r, c) = (r as i64, c as i64);
            sr = sr.min(r);
            er = er.max(r);
            sc = sc.min(c);
            ec = ec.max(c);
        }
    }
    if er < 0 {
        return None;
    }
    Some(Range { start_col: sc, start_row: sr, end_col: ec, end_row: er })
}

pub fn range_to_string(range: &Range) -> String {
    format!(
        "{}{}:{}{}",
        col_index_to_letter(range.start_col),
        range.start_row + 1,
        col_index_to_letter(range.end_col),
        range.end_row + 1
    )
}

pub fn range_cell_count(range: &Range) -> i64 {
    (range.end_row - range.start_row + 1).saturating_mul(range.end_col - range.start_col + 1)
}

/// Vorschau-Ausschnitt (auf PREVIEW_MAX_ROWS/COLS gekuerzt) und ob gekuerzt wurde.
pub fn preview_range(used: &Range) -> (Range, bool) {
    let shown = Range {
        end_row: used.end_row.min(used.start_row + PREVIEW_MAX_ROWS - 1),
        end_col: used.end_col.min(used.start_col + PREVIEW_MAX_COLS - 1),
        ..*used
    };
    let cut = shown.end_row < used.end_row || shown.end_col < used.end_col;
    (shown, cut)
}

pub fn preview_hint(cut: bool) -> String {
    let mut s = "Klick auf Start- und Endzelle waehlt den Bereich.".to_string();
    if cut {
        s.push_str(&format!(" Vorschau gekuerzt auf {PREVIEW_MAX_ROWS} Zeilen und {PREVIEW_MAX_COLS} Spalten."));
    }
    s
}

pub fn generate_markdown_table(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let header = &rows[0];
    let col_count = header.len();
    let header_line = format!("| {} |", header.join(" | "));
    let divider = format!("| {} |", vec!["---"; col_count].join(" | "));
    let mut lines = vec![header_line, divider];
    for row in &rows[1..] {
        let padded: Vec<&str> = (0..col_count).map(|i| row.get(i).map(|s| s.as_str()).unwrap_or("")).collect();
        lines.push(format!("| {} |", padded.join(" | ")));
    }
    format!("\n{}\n", lines.join("\n"))
}

/// Text der Markdown-Vorschau im Dialog (hoechstens 60 Zeilen).
pub fn md_preview_text(md: &str) -> String {
    let lines: Vec<&str> = md.trim().split('\n').collect();
    if lines.len() > 60 {
        format!("{}\n… ({} weitere Zeilen)", lines[..60].join("\n"), lines.len() - 60)
    } else {
        lines.join("\n")
    }
}

/// `n.toLocaleString('de-DE')` fuer ganze Zahlen
pub fn format_de(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// Text bei zu grossem Bereich.
pub fn too_large_text(cells: i64) -> String {
    format!("(Bereich zu gross: {} Zellen, hoechstens {})", format_de(cells), format_de(IMPORT_MAX_CELLS))
}

// ---------- Hash (SHA-256 ueber JSON.stringify(rows)) ----------

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-256 (Hex) ueber `JSON.stringify(rows)` (UTF-8), wie im Original.
pub fn hash_rows(rows: &[Vec<String>]) -> String {
    let text = serde_json::to_string(rows).unwrap_or_default();
    sha256(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// UUID v4 aus Zufallszahlen in [0,1) (Rueckfall des Originals mit `Math.random()`).
/// In der Oberflaeche wird bevorzugt `crypto.randomUUID()` benutzt.
pub fn generate_uuid(mut random: impl FnMut() -> f64) -> String {
    "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx"
        .chars()
        .map(|c| match c {
            'x' | 'y' => {
                let r = (random() * 16.0) as u32;
                let d = if c == 'x' { r } else { (r & 0x3) | 0x8 };
                std::char::from_digit(d, 16).unwrap()
            }
            c => c,
        })
        .collect()
}

// ---------- Sidecar ----------

/// `.{name}.entropy.json` neben der Markdown-Datei (Trenner nur `/`, wie im Original).
pub fn sidecar_path(md_path: &str) -> String {
    match md_path.rfind('/') {
        Some(i) => format!("{}/.{}.entropy.json", &md_path[..i], &md_path[i + 1..]),
        None => format!(".{md_path}.entropy.json"),
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExcelImport {
    pub id: String,
    pub source: String,
    pub sheet: String,
    pub range: String,
    pub hash: String,
    #[serde(default)]
    pub auto_update: bool,
    #[serde(default)]
    pub insert_line: i64,
    #[serde(default)]
    pub insert_length: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct Sidecar {
    #[serde(rename = "excelImports", default)]
    pub excel_imports: Vec<ExcelImport>,
    /// Unbekannte Felder bleiben erhalten.
    #[serde(flatten)]
    pub rest: serde_json::Map<String, Value>,
}

/// `JSON.stringify(data, null, 2)`
pub fn sidecar_to_json(s: &Sidecar) -> String {
    serde_json::to_string_pretty(s).unwrap_or_default()
}

pub fn sidecar_from_json(text: &str) -> Option<Sidecar> {
    serde_json::from_str(text).ok()
}

fn js_slice_index(len: usize, n: i64) -> usize {
    if n < 0 { (len as i64 + n).max(0) as usize } else { (n as usize).min(len) }
}

/// Ersetzt die zuvor eingefuegte Tabelle im Text (applyUpdate). Liefert den neuen Text und die neue Zeilenzahl.
pub fn apply_update_text(content: &str, insert_line: i64, insert_length: i64, new_rows: &[Vec<String>]) -> (String, i64) {
    let lines: Vec<&str> = content.split('\n').collect();
    let start = insert_line - 1;
    let end = start + insert_length;
    let new_md = generate_markdown_table(new_rows);
    let new_lines: Vec<&str> = new_md.split('\n').collect();
    let a = js_slice_index(lines.len(), start);
    let b = js_slice_index(lines.len(), end);
    let mut updated: Vec<&str> = lines[..a].to_vec();
    updated.extend(new_lines.iter().copied());
    updated.extend(lines[b..].iter().copied());
    (updated.join("\n"), new_lines.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sheet(cells: Value) -> ExcelSheet {
        serde_json::from_value(json!({ "name": "S", "cells": cells })).unwrap()
    }
    fn rows(v: &[&[&str]]) -> Vec<Vec<String>> {
        v.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn col_letter_to_index_faelle() {
        assert_eq!(col_letter_to_index("A"), 0);
        assert_eq!(col_letter_to_index("B"), 1);
        assert_eq!(col_letter_to_index("Z"), 25);
        assert_eq!(col_letter_to_index("AA"), 26);
        assert_eq!(col_letter_to_index("AZ"), 51);
        assert_eq!(col_letter_to_index("d"), 3);
    }

    #[test]
    fn col_index_to_letter_faelle() {
        assert_eq!(col_index_to_letter(0), "A");
        assert_eq!(col_index_to_letter(25), "Z");
        assert_eq!(col_index_to_letter(26), "AA");
        assert_eq!(col_letter_to_index(&col_index_to_letter(0)), 0);
        assert_eq!(col_letter_to_index(&col_index_to_letter(26)), 26);
    }

    #[test]
    fn parse_range_string_faelle() {
        let r = |a, b, c, d| Some(Range { start_col: a, start_row: b, end_col: c, end_row: d });
        assert_eq!(parse_range_string("A1:D10"), r(0, 0, 3, 9));
        assert_eq!(parse_range_string("A1:A1"), r(0, 0, 0, 0));
        assert_eq!(parse_range_string("B2:C5"), r(1, 1, 2, 4));
        assert_eq!(parse_range_string("a1:d10"), r(0, 0, 3, 9));
        assert_eq!(parse_range_string("ungueltig"), None);
        assert_eq!(parse_range_string(""), None);
        assert_eq!(parse_range_string("A1:10"), None);
    }

    fn sheet3() -> ExcelSheet {
        sheet(json!([["Name", "Alter"], ["Alice", 30], ["Bob", 25]]))
    }

    #[test]
    fn slice_3x2() {
        let r = slice_sheet_data(&sheet3(), &parse_range_string("A1:B3").unwrap());
        assert_eq!(r, rows(&[&["Name", "Alter"], &["Alice", "30"], &["Bob", "25"]]));
    }

    #[test]
    fn slice_leere_zellen_leer() {
        let sparse = sheet(json!([["x"]]));
        let r = slice_sheet_data(&sparse, &parse_range_string("A1:B1").unwrap());
        assert_eq!(r[0], vec!["x", ""]);
    }

    #[test]
    fn slice_einzelne_zelle() {
        let r = slice_sheet_data(&sheet3(), &parse_range_string("A1:A1").unwrap());
        assert_eq!(r.len(), 1);
        assert_eq!(r[0], vec!["Name"]);
    }

    #[test]
    fn markdown_tabelle_mit_header_und_trennlinie() {
        let md = generate_markdown_table(&rows(&[&["Name", "Alter"], &["Alice", "30"], &["Bob", "25"]]));
        let lines: Vec<&str> = md.trim().split('\n').collect();
        assert_eq!(lines, vec!["| Name | Alter |", "| --- | --- |", "| Alice | 30 |", "| Bob | 25 |"]);
        assert_eq!(md, "\n| Name | Alter |\n| --- | --- |\n| Alice | 30 |\n| Bob | 25 |\n");
    }

    #[test]
    fn markdown_nur_headerzeile() {
        let md = generate_markdown_table(&rows(&[&["A", "B"]]));
        let lines: Vec<&str> = md.trim().split('\n').collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains("---"));
    }

    #[test]
    fn markdown_leeres_array() {
        assert_eq!(generate_markdown_table(&[]), "");
    }

    #[test]
    fn markdown_sonderzeichen_bleiben() {
        let md = generate_markdown_table(&rows(&[&["Titel"], &["Text mit | Pipe"]]));
        assert!(md.contains("Text mit | Pipe"));
    }

    #[test]
    fn markdown_kurze_zeilen_werden_aufgefuellt() {
        let md = generate_markdown_table(&rows(&[&["A", "B"], &["x"]]));
        assert!(md.contains("| x |  |"));
    }

    #[test]
    fn hash_ist_sha256_hex() {
        let h = hash_rows(&rows(&[&["a", "b"], &["c", "d"]]));
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }

    #[test]
    fn hash_gleiche_daten_gleich_verschiedene_verschieden() {
        let r = rows(&[&["x", "y"]]);
        assert_eq!(hash_rows(&r), hash_rows(&r));
        assert_ne!(hash_rows(&rows(&[&["a"]])), hash_rows(&rows(&[&["b"]])));
    }

    #[test]
    fn sha256_testvektoren() {
        let hex = |d: &[u8]| sha256(d).iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        // JSON.stringify([["a"]]) = [["a"]]
        assert_eq!(hash_rows(&rows(&[&["a"]])), hex(br#"[["a"]]"#));
    }

    #[test]
    fn uuid_v4_format_und_eindeutig() {
        let mut state: u64 = 12345;
        let mut rng = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 11) as f64) / ((1u64 << 53) as f64)
        };
        let u = generate_uuid(&mut rng);
        let b: Vec<char> = u.chars().collect();
        assert_eq!(b.len(), 36);
        assert_eq!((b[8], b[13], b[18], b[23]), ('-', '-', '-', '-'));
        assert_eq!(b[14], '4');
        assert!(matches!(b[19], '8' | '9' | 'a' | 'b'));
        assert!(u.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
        let set: std::collections::HashSet<String> = (0..100).map(|_| generate_uuid(&mut rng)).collect();
        assert_eq!(set.len(), 100);
    }

    #[test]
    fn sidecar_pfade() {
        assert_eq!(sidecar_path("/home/user/bericht.md"), "/home/user/.bericht.md.entropy.json");
        assert_eq!(sidecar_path("bericht.md"), ".bericht.md.entropy.json");
        assert_eq!(sidecar_path("/a/b/c/d.md"), "/a/b/c/.d.md.entropy.json");
    }

    #[test]
    fn used_range_ignoriert_leere_zellen() {
        // A1, B5, D12 belegt; Z900000-Aequivalent entfaellt (leerer Text), C2 ohne Wert (null)
        let mut cells: Vec<Vec<Value>> = vec![vec![Value::Null; 4]; 12];
        cells[0][0] = json!("WET26");
        cells[4][1] = json!("Gr. 3");
        cells[11][3] = json!(30);
        cells[1][2] = Value::Null;
        cells[8][0] = json!("");
        let s = ExcelSheet { name: "S".into(), cells };
        let r = used_range(&s).unwrap();
        assert_eq!(range_to_string(&r), "A1:D12");
        assert_eq!(range_cell_count(&r), 48);
    }

    #[test]
    fn used_range_leeres_blatt() {
        assert_eq!(used_range(&sheet(json!([]))), None);
        assert_eq!(used_range(&sheet(json!([[null, ""]]))), None);
    }

    #[test]
    fn bereiche_ueber_der_importgrenze() {
        assert!(range_cell_count(&parse_range_string("A1:T1048576").unwrap()) > IMPORT_MAX_CELLS);
    }

    #[test]
    fn zahlen_wie_js() {
        assert_eq!(js_number_to_string(30.0), "30");
        assert_eq!(js_number_to_string(0.1), "0.1");
        assert_eq!(js_number_to_string(-2.5), "-2.5");
        assert_eq!(js_number_to_string(1e21), "1e+21");
        assert_eq!(js_number_to_string(1.5e-7), "1.5e-7");
        assert_eq!(js_number_to_string(123456789012.0), "123456789012");
        assert_eq!(cell_to_string(&json!(true)), "true");
    }

    #[test]
    fn vorschau_texte() {
        assert_eq!(format_de(1048576), "1.048.576");
        assert_eq!(too_large_text(1048576 * 20), "(Bereich zu gross: 20.971.520 Zellen, hoechstens 50.000)");
        let (r, cut) = preview_range(&Range { start_col: 0, start_row: 0, end_col: 60, end_row: 300 });
        assert!(cut);
        assert_eq!((r.end_col, r.end_row), (49, 199));
        assert!(preview_hint(true).ends_with("Vorschau gekuerzt auf 200 Zeilen und 50 Spalten."));
        let many = (0..70).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
        assert!(md_preview_text(&many).ends_with("… (10 weitere Zeilen)"));
    }

    #[test]
    fn sidecar_roundtrip_und_update() {
        let s = Sidecar {
            excel_imports: vec![ExcelImport {
                id: "i".into(), source: "/a.xlsx".into(), sheet: "S".into(), range: "A1:B2".into(),
                hash: "h".into(), auto_update: true, insert_line: 3, insert_length: 4,
            }],
            rest: Default::default(),
        };
        let json = sidecar_to_json(&s);
        assert!(json.contains("\"excelImports\"") && json.contains("\"autoUpdate\": true"));
        assert_eq!(sidecar_from_json(&json), Some(s));
        let content = "a\nb\n\n| x |\n| --- |\n\nende";
        let (t, n) = apply_update_text(content, 3, 4, &rows(&[&["y"]]));
        assert_eq!(n, 4);
        assert_eq!(t, "a\nb\n\n| y |\n| --- |\n\nende");
    }
}
