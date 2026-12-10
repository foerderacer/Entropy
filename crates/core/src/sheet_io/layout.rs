//! Vorbild: src/modules/viewers/sheet-io.js `loadSheetJSBook` (`ws['!cols']` → wpx,
//! `ws['!rows']` → hpx, `c.z` → numFmt, `ws['!merges']`), dort von SheetJS gelesen.
//!
//! calamine liefert Spaltenbreiten, Zeilenhoehen, Zahlenformate und (bei .ods) verbundene
//! Zellen nicht. Dieses Modul liest sie direkt aus der Datei (Zusatz ab 1.0.5):
//! .xls ueber die BIFF8-Datensaetze im Strom „Workbook“, .ods ueber `content.xml`/`styles.xml`.

use super::xml::{self, El};
use crate::sheet_model::Range;
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read};

/// Darstellung eines Blatts.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Layout {
    /// Spaltenbreiten in px
    pub cols: BTreeMap<i64, f64>,
    /// Zeilenhoehen in px
    pub rows: BTreeMap<i64, f64>,
    /// Zahlenformate (Excel-Schreibweise) je Zelle (Zeile, Spalte)
    pub fmts: HashMap<(i64, i64), String>,
    /// Verbundene Zellen (nur .ods; .xls liefert calamine selbst)
    pub merges: Vec<Range>,
}

// ---------------------------------------------------------------- XLS (BIFF8)

/// Eingebaute Zahlenformate von SheetJS (`SSF._table`) fuer .xls.
fn xls_builtin(id: u16) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 => "\"$\"#,##0_);\\(\"$\"#,##0\\)",
        6 => "\"$\"#,##0_);[Red]\\(\"$\"#,##0\\)",
        7 => "\"$\"#,##0.00_);\\(\"$\"#,##0.00\\)",
        8 => "\"$\"#,##0.00_);[Red]\\(\"$\"#,##0.00\\)",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "m/d/yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        41 => "_(* #,##0_);_(* \\(#,##0\\);_(* \"-\"_);_(@_)",
        42 => "_(\"$\"* #,##0_);_(\"$\"* \\(#,##0\\);_(\"$\"* \"-\"_);_(@_)",
        43 => "_(* #,##0.00_);_(* \\(#,##0.00\\);_(* \"-\"??_);_(@_)",
        44 => "_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]))
}

/// BIFF8-Zeichenkette ohne Laengenfeld: Flags + Zeichen.
fn biff_chars(b: &[u8], at: usize, cch: usize) -> String {
    let Some(&flags) = b.get(at) else { return String::new() };
    let mut i = at + 1;
    if flags & 0x08 != 0 {
        i += 2; // Rich-Text-Laufanzahl
    }
    if flags & 0x04 != 0 {
        i += 4; // Fernost-Zusatz
    }
    if flags & 0x01 != 0 {
        let u: Vec<u16> = (0..cch).filter_map(|k| u16_at(b, i + 2 * k)).collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().skip(i).take(cch).map(|&c| c as char).collect()
    }
}

/// Datensaetze ab `start` bis EOF: (Typ, Inhalt).
fn records(stream: &[u8], start: usize) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    let mut i = start;
    while i + 4 <= stream.len() {
        let t = u16_at(stream, i).unwrap_or(0);
        let len = u16_at(stream, i + 2).unwrap_or(0) as usize;
        let end = (i + 4 + len).min(stream.len());
        out.push((t, &stream[i + 4..end]));
        i = end;
        if t == 0x000A {
            break;
        }
    }
    out
}

/// Breite in Zeichen (COLINFO `coldx / 256`) → px wie beim xlsx-Leser (`width * 7 + 5`).
// ABWEICHUNG: SheetJS rechnet mit anderer Zeichenbreite (Spalten wurden zu breit) und liest aus
// .ods keine Breiten/Hoehen; hier fuer alle Formate gleich, damit Speichern nichts verschiebt.
fn xls_width_px(chars: f64) -> f64 {
    (chars * 7.0 + 5.0).round()
}

/// Darstellung aller Arbeitsblaetter einer .xls-Datei: (Name, Layout).
pub(crate) fn xls_layout(bytes: &[u8]) -> Vec<(String, Layout)> {
    let Ok(mut c) = cfb::CompoundFile::open(Cursor::new(bytes)) else { return vec![] };
    let mut stream = Vec::new();
    let opened = c.open_stream("/Workbook").or_else(|_| c.open_stream("/Book"));
    let Ok(mut s) = opened else { return vec![] };
    if s.read_to_end(&mut stream).is_err() {
        return vec![];
    }
    let globals = records(&stream, 0);
    if globals.iter().any(|(t, _)| *t == 0x002F) {
        return vec![]; // verschluesselt
    }
    let mut formats: HashMap<u16, String> = HashMap::new();
    let mut xfs: Vec<u16> = Vec::new();
    let mut sheets: Vec<(String, usize)> = Vec::new();
    for (t, p) in &globals {
        match t {
            0x041E => {
                if let (Some(id), Some(cch)) = (u16_at(p, 0), u16_at(p, 2)) {
                    formats.insert(id, biff_chars(p, 4, cch as usize));
                }
            }
            0x00E0 => xfs.push(u16_at(p, 2).unwrap_or(0)),
            0x0085 => {
                let (Some(pos), Some(&dt), Some(&cch)) = (u32_at(p, 0), p.get(5), p.get(6)) else { continue };
                if dt == 0 {
                    sheets.push((biff_chars(p, 7, cch as usize), pos as usize));
                }
            }
            _ => {}
        }
    }
    let fmt_of = |ixfe: u16| -> Option<String> {
        let id = *xfs.get(ixfe as usize)?;
        let f = formats.get(&id).cloned().or_else(|| xls_builtin(id).map(String::from))?;
        if f == "General" || f.is_empty() { None } else { Some(f) }
    };
    let mut out = Vec::new();
    for (name, pos) in sheets {
        let mut lay = Layout::default();
        for (t, p) in records(&stream, pos) {
            match t {
                // COLINFO
                0x007D => {
                    let (Some(first), Some(last), Some(dx)) = (u16_at(p, 0), u16_at(p, 2), u16_at(p, 4)) else { continue };
                    let px = xls_width_px(dx as f64 / 256.0);
                    for col in first..=last.min(255) {
                        lay.cols.insert(col as i64, px);
                    }
                }
                // ROW
                0x0208 => {
                    let (Some(rw), Some(h), Some(flags)) = (u16_at(p, 0), u16_at(p, 6), u32_at(p, 12)) else { continue };
                    let twips = (h & 0x7FFF) as f64;
                    if flags & 0x40 != 0 || twips != 255.0 {
                        lay.rows.insert(rw as i64, (twips / 20.0 * 4.0 / 3.0).round());
                    }
                }
                // NUMBER, RK, LABELSST, FORMULA, BOOLERR, LABEL
                0x0203 | 0x027E | 0x00FD | 0x0006 | 0x0205 | 0x0204 => {
                    let (Some(rw), Some(col), Some(ixfe)) = (u16_at(p, 0), u16_at(p, 2), u16_at(p, 4)) else { continue };
                    if let Some(f) = fmt_of(ixfe) {
                        lay.fmts.insert((rw as i64, col as i64), f);
                    }
                }
                // MULRK
                0x00BD => {
                    let (Some(rw), Some(first)) = (u16_at(p, 0), u16_at(p, 2)) else { continue };
                    let n = p.len().saturating_sub(6) / 6;
                    for k in 0..n {
                        if let Some(f) = u16_at(p, 4 + 6 * k).and_then(&fmt_of) {
                            lay.fmts.insert((rw as i64, first as i64 + k as i64), f);
                        }
                    }
                }
                _ => {}
            }
        }
        out.push((name, lay));
    }
    out
}

// ---------------------------------------------------------------- ODS

/// Laenge (z. B. "2.258cm", "0.1776in", "12pt", "100px") → px bei 96 dpi.
fn length_px(s: &str) -> Option<f64> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic())?;
    let v: f64 = s[..split].parse().ok()?;
    Some(match &s[split..] {
        "px" => v,
        "in" => v * 96.0,
        "cm" => v / 2.54 * 96.0,
        "mm" => v / 25.4 * 96.0,
        "pt" => v * 96.0 / 72.0,
        "pc" => v * 16.0,
        _ => return None,
    })
}

/// Text in einem Zahlenformat: Trennzeichen bleiben, alles andere in Anfuehrungszeichen.
fn fmt_text(t: &str) -> String {
    if t.chars().all(|c| " .,/-:()".contains(c)) {
        t.to_string()
    } else {
        format!("\"{}\"", t.replace('"', ""))
    }
}

fn digits(e: &El) -> String {
    let dec: usize = e.attr("decimal-places").and_then(|x| x.parse().ok()).unwrap_or(0);
    let min_int: usize = e.attr("min-integer-digits").and_then(|x| x.parse().ok()).unwrap_or(1);
    let int = if e.attr("grouping") == Some("true") {
        let zeros = "0".repeat(min_int.max(1));
        if zeros.len() >= 4 { zeros } else { format!("{}{}", &"#,###"[..5 - zeros.len()], zeros) }
    } else {
        "0".repeat(min_int.max(1))
    };
    if dec > 0 { format!("{int}.{}", "0".repeat(dec)) } else { int }
}

/// ODF-Zahlenstil → Excel-Zahlenformat.
fn ods_number_format(style: &El) -> Option<String> {
    if style.name == "text-style" {
        return Some("@".into());
    }
    if style.name == "boolean-style" {
        return None;
    }
    let long = |e: &El| e.attr("style") == Some("long");
    let mut out = String::new();
    for e in style.els() {
        let part = match e.name.as_str() {
            "number" => digits(e),
            "scientific-number" => {
                let exp: usize = e.attr("min-exponent-digits").and_then(|x| x.parse().ok()).unwrap_or(2);
                format!("{}E+{}", digits(e), "0".repeat(exp))
            }
            "fraction" => "# ?/?".into(),
            "text" => {
                let t = e.text();
                if style.name == "percentage-style" && t.trim() == "%" { t } else { fmt_text(&t) }
            }
            "currency-symbol" => format!("\"{}\"", e.text().replace('"', "")),
            "day" => if long(e) { "dd" } else { "d" }.into(),
            "month" => match (e.attr("textual") == Some("true"), long(e)) {
                (true, true) => "mmmm".into(),
                (true, false) => "mmm".into(),
                (false, true) => "mm".into(),
                (false, false) => "m".into(),
            },
            "year" => if long(e) { "yyyy" } else { "yy" }.into(),
            "day-of-week" => if long(e) { "dddd" } else { "ddd" }.into(),
            "hours" => {
                let h = if long(e) { "hh" } else { "h" };
                if style.attr("truncate-on-overflow") == Some("false") { format!("[{h}]") } else { h.into() }
            }
            "minutes" => if long(e) { "mm" } else { "m" }.into(),
            "seconds" => {
                let s = if long(e) { "ss" } else { "s" };
                let dec: usize = e.attr("decimal-places").and_then(|x| x.parse().ok()).unwrap_or(0);
                if dec > 0 { format!("{s}.{}", "0".repeat(dec)) } else { s.into() }
            }
            "am-pm" => "AM/PM".into(),
            _ => String::new(),
        };
        out.push_str(&part);
    }
    // Standardformat ohne feste Nachkommastellen = "General"
    let plain = style.name == "number-style" && style.els().count() == 1 && style.child("number").map(|n| n.attr("decimal-places").is_none() && n.attr("grouping") != Some("true")).unwrap_or(false);
    if out.is_empty() || plain { None } else { Some(out) }
}

/// Stile aus `<office:automatic-styles>` und `<office:styles>`.
#[derive(Default)]
struct OdsStyles {
    /// Zahlenstile: Name → Excel-Format
    numbers: HashMap<String, Option<String>>,
    /// Zellstile: Name → (Zahlenstil, Elternstil)
    cells: HashMap<String, (Option<String>, Option<String>)>,
    col_width: HashMap<String, f64>,
    row_height: HashMap<String, f64>,
}

impl OdsStyles {
    fn add(&mut self, container: &El) {
        for s in container.els() {
            let name = s.attr("name").unwrap_or("").to_string();
            if s.name.ends_with("-style") && s.name != "default-style" {
                self.numbers.insert(name, ods_number_format(s));
                continue;
            }
            if s.name != "style" {
                continue;
            }
            match s.attr("family") {
                Some("table-cell") => {
                    self.cells.insert(name, (s.attr("data-style-name").map(String::from), s.attr("parent-style-name").map(String::from)));
                }
                Some("table-column") => {
                    if let Some(w) = s.child("table-column-properties").and_then(|p| p.attr("column-width")).and_then(length_px) {
                        self.col_width.insert(name, w.round());
                    }
                }
                Some("table-row") => {
                    if let Some(h) = s.child("table-row-properties").and_then(|p| p.attr("row-height")).and_then(length_px) {
                        self.row_height.insert(name, h.round());
                    }
                }
                _ => {}
            }
        }
    }
    fn cell_format(&self, style: &str) -> Option<String> {
        let mut cur = Some(style.to_string());
        for _ in 0..10 {
            let (data, parent) = self.cells.get(cur.as_deref()?)?;
            if let Some(d) = data {
                return self.numbers.get(d).cloned().flatten();
            }
            cur = parent.clone();
        }
        None
    }
}

fn zip_text(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Grenze fuer wiederholte leere Zeilen/Spalten (ODS fuellt bis zum Blattende auf).
const MAX_REPEAT: i64 = 1000;

/// Darstellung aller Tabellen einer .ods-Datei: (Name, Layout).
pub(crate) fn ods_layout(bytes: &[u8]) -> Vec<(String, Layout)> {
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(bytes)) else { return vec![] };
    let Some(content) = zip_text(&mut z, "content.xml").and_then(|t| xml::parse(&t).ok()) else { return vec![] };
    let mut styles = OdsStyles::default();
    if let Some(st) = zip_text(&mut z, "styles.xml").and_then(|t| xml::parse(&t).ok()) {
        for k in ["styles", "automatic-styles"] {
            if let Some(c) = st.child(k) {
                styles.add(c);
            }
        }
    }
    if let Some(c) = content.child("automatic-styles") {
        styles.add(c);
    }
    let Some(sheet_root) = content.child("body").and_then(|b| b.child("spreadsheet")) else { return vec![] };
    let mut out = Vec::new();
    for table in sheet_root.children_named("table") {
        let mut lay = Layout::default();
        // Spalten (auch in Gruppen)
        let mut col_defaults: Vec<Option<String>> = Vec::new();
        let mut c = 0i64;
        fn columns<'a>(e: &'a El, out: &mut Vec<&'a El>) {
            for x in e.els() {
                match x.name.as_str() {
                    "table-column" => out.push(x),
                    "table-columns" | "table-header-columns" | "table-column-group" => columns(x, out),
                    _ => {}
                }
            }
        }
        let mut cols = Vec::new();
        columns(table, &mut cols);
        for col in cols {
            let rep: i64 = col.attr("number-columns-repeated").and_then(|x| x.parse().ok()).unwrap_or(1);
            let w = col.attr("style-name").and_then(|s| styles.col_width.get(s)).copied();
            let def = col.attr("default-cell-style-name").map(String::from);
            for _ in 0..rep.min(MAX_REPEAT) {
                if let Some(w) = w {
                    lay.cols.insert(c, w);
                }
                col_defaults.push(def.clone());
                c += 1;
            }
            if rep > MAX_REPEAT {
                c += rep - MAX_REPEAT;
            }
        }
        // Zeilen (auch in Gruppen)
        fn rows<'a>(e: &'a El, out: &mut Vec<&'a El>) {
            for x in e.els() {
                match x.name.as_str() {
                    "table-row" => out.push(x),
                    "table-rows" | "table-header-rows" | "table-row-group" => rows(x, out),
                    _ => {}
                }
            }
        }
        let mut rlist = Vec::new();
        rows(table, &mut rlist);
        let mut r = 0i64;
        for row in rlist {
            let rep: i64 = row.attr("number-rows-repeated").and_then(|x| x.parse().ok()).unwrap_or(1);
            let h = row.attr("style-name").and_then(|s| styles.row_height.get(s)).copied();
            let has_cells = row.els().any(|x| x.name == "table-cell" && (x.attr("value-type").is_some() || !x.children.is_empty()));
            for k in 0..rep.min(MAX_REPEAT) {
                if let Some(h) = h {
                    lay.rows.insert(r + k, h);
                }
                if !has_cells {
                    continue;
                }
                let mut c = 0i64;
                for cell in row.els() {
                    if cell.name != "table-cell" && cell.name != "covered-table-cell" {
                        continue;
                    }
                    let crep: i64 = cell.attr("number-columns-repeated").and_then(|x| x.parse().ok()).unwrap_or(1);
                    let filled = cell.attr("value-type").is_some() || !cell.children.is_empty();
                    if cell.name == "table-cell" && filled {
                        let style = cell.attr("style-name").map(String::from).or_else(|| col_defaults.get(c as usize).cloned().flatten());
                        let fmt = style.as_deref().and_then(|s| styles.cell_format(s));
                        for j in 0..crep.min(MAX_REPEAT) {
                            if let Some(f) = &fmt {
                                lay.fmts.insert((r + k, c + j), f.clone());
                            }
                        }
                        if k == 0 {
                            let cs: i64 = cell.attr("number-columns-spanned").and_then(|x| x.parse().ok()).unwrap_or(1);
                            let rs: i64 = cell.attr("number-rows-spanned").and_then(|x| x.parse().ok()).unwrap_or(1);
                            if cs > 1 || rs > 1 {
                                lay.merges.push(Range { r1: r, c1: c, r2: r + rs - 1, c2: c + cs - 1 });
                            }
                        }
                    } else if cell.name == "table-cell" && k == 0 {
                        let cs: i64 = cell.attr("number-columns-spanned").and_then(|x| x.parse().ok()).unwrap_or(1);
                        let rs: i64 = cell.attr("number-rows-spanned").and_then(|x| x.parse().ok()).unwrap_or(1);
                        if cs > 1 || rs > 1 {
                            lay.merges.push(Range { r1: r, c1: c, r2: r + rs - 1, c2: c + cs - 1 });
                        }
                    }
                    c += crep;
                }
            }
            r += rep;
        }
        out.push((table.attr("name").unwrap_or("").to_string(), lay));
    }
    out
}

/// ISO-Datum/Zeit aus .ods ("2024-03-31", "2024-03-31T14:30:00") → Excel-Seriennummer.
pub(crate) fn iso_date_serial(s: &str) -> Option<f64> {
    let re = regex::Regex::new(r"^(-?\d{4,})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2})(?::(\d{2})(?:\.(\d+))?)?)?").unwrap();
    let c = re.captures(s)?;
    let p = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0);
    let days = crate::formula::formulajs::date::days_from_civil(p(1), p(2), p(3)) as f64;
    let frac_s = c.get(7).map(|m| format!("0.{}", m.as_str()).parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0);
    let secs = (p(4) * 3600 + p(5) * 60 + p(6)) as f64 + frac_s;
    Some(days + 25569.0 + secs / 86400.0)
}

/// ISO-Dauer aus .ods ("PT12H30M00S", "P1DT2H") → Bruchteil von Tagen.
pub(crate) fn iso_duration_days(s: &str) -> Option<f64> {
    let re = regex::Regex::new(r"^(-)?P(?:(\d+(?:\.\d+)?)D)?(?:T(?:(\d+(?:\.\d+)?)H)?(?:(\d+(?:\.\d+)?)M)?(?:(\d+(?:\.\d+)?)S)?)?$").unwrap();
    let c = re.captures(s)?;
    let p = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
    let d = p(2) + (p(3) * 3600.0 + p(4) * 60.0 + p(5)) / 86400.0;
    Some(if c.get(1).is_some() { -d } else { d })
}
