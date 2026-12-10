//! Vorbild: src/modules/viewers/sheet-io.js, Abschnitt "XLS / ODS (SheetJS)":
//! `loadSheetJSBook`, `saveSheetJSBook`; dazu aus SheetJS (xlsx) `ods_to_csf_formula`,
//! `csf_to_ods_formula` und der ODS-Schreiber `write_content_ods`.
//!
//! Lesen mit calamine statt SheetJS.
//! Spaltenbreiten, Zeilenhoehen, Zahlenformate und verbundene Zellen (.ods) liest `layout`
//! (ab 1.0.5; calamine liefert sie nicht).

use super::{biff8, ComputeValue, ExcelSheet, ExcelWorkbook};
use crate::formula::Value;
use crate::sheet_model::{create_sheet, split_key, Cell, CellValue, DefaultFont, Range, Source, Style, Workbook, NUM_FORMATS};
use calamine::{open_workbook_auto_from_rs, Data, Reader, Sheets};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

/// `ods_to_csf_formula` (SheetJS)
pub(crate) fn ods_to_csf_formula(f: &str) -> String {
    let mut f = f.strip_prefix("of:").unwrap_or(f).to_string();
    if f.starts_with('=') {
        f = f[1..].to_string();
        if f.starts_with('=') {
            f = f[1..].to_string();
        }
    }
    f = f.replace("COM.MICROSOFT.", "");
    let re = regex::Regex::new(r"\[((?:\.[A-Z]+[0-9]+)(?::\.[A-Z]+[0-9]+)?)\]").unwrap();
    f = re.replace_all(&f, |c: &regex::Captures| c[1].replace('.', "")).to_string();
    let re2 = regex::Regex::new(r"\[.(#[A-Z]*[?!])\]").unwrap();
    f = re2.replace_all(&f, "$1").to_string();
    f.replace([';', '~'], ",").replace('|', ";")
}

/// `csf_to_ods_formula` (SheetJS)
pub(crate) fn csf_to_ods_formula(f: &str) -> String {
    let cref = fancy_regex::Regex::new(r"(^|[^._A-Z0-9])([$]?)([A-Z]{1,2}|[A-W][A-Z]{2}|X[A-E][A-Z]|XF[A-D])([$]?)(10[0-3]\d{4}|104[0-7]\d{3}|1048[0-4]\d{2}|10485[0-6]\d|104857[0-6]|[1-9]\d{0,5})(?![_.\(A-Za-z0-9])").unwrap();
    let o = cref.replace_all(f, "$1[.$2$3$4$5]").to_string().replace("]:[", ":");
    format!("of:={}", o).replace(';', "|").replace(',', ";")
}

fn open(bytes: &[u8]) -> Result<Sheets<Cursor<&[u8]>>, String> {
    open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|e| format!("Tabelle: {e}"))
}

/// `loadSheetJSBook(bytes, ext)`
pub(crate) fn load_book(bytes: &[u8], ext: &str) -> Result<Workbook, String> {
    let mut book = open(bytes)?;
    let is_ods = matches!(book, Sheets::Ods(_));
    let layouts = if is_ods { super::layout::ods_layout(bytes) } else if matches!(book, Sheets::Xls(_)) { super::layout::xls_layout(bytes) } else { vec![] };
    let mut wb = Workbook { sheets: vec![], source: Some(Source { kind: ext.to_string(), ..Default::default() }), default_font: Some(DefaultFont { name: "Arial".into(), size: 10.0 }) };
    for name in book.sheet_names() {
        let mut sheet = create_sheet(&name);
        let range = book.worksheet_range(&name).map_err(|e| format!("Tabelle: {e}"))?;
        let (r0, c0) = range.start().unwrap_or((0, 0));
        for (r, c, d) in range.used_cells() {
            let (r, c) = ((r as u32 + r0) as i64, (c as u32 + c0) as i64);
            let mut out = Cell::default();
            match d {
                Data::Int(i) => out.v = Some(CellValue::Num(*i as f64)),
                Data::Float(x) => out.v = Some(CellValue::Num(*x)),
                Data::String(s) => out.v = Some(CellValue::Str(s.clone())),
                Data::Bool(b) => out.v = Some(CellValue::Bool(*b)),
                Data::DateTime(dt) => {
                    out.v = Some(CellValue::Num(dt.as_f64()));
                    out.s = Some(Style { num_fmt: Some(NUM_FORMATS.date.into()), ..Default::default() });
                }
                // .ods: Datum/Dauer als Zahl mit Datums-/Zeitformat (wie SheetJS)
                Data::DateTimeIso(s) => match super::layout::iso_date_serial(s) {
                    Some(n) => {
                        out.v = Some(CellValue::Num(n));
                        out.s = Some(Style { num_fmt: Some(NUM_FORMATS.date.into()), ..Default::default() });
                    }
                    None => out.v = Some(CellValue::Str(s.clone())),
                },
                Data::DurationIso(s) => match super::layout::iso_duration_days(s) {
                    Some(n) => {
                        out.v = Some(CellValue::Num(n));
                        out.s = Some(Style { num_fmt: Some("[h]:mm:ss".into()), ..Default::default() });
                    }
                    None => out.v = Some(CellValue::Str(s.clone())),
                },
                // c.t === 'e' → c.w ?? '#N/A'
                Data::Error(e) => out.v = Some(CellValue::Str(e.to_string())),
                Data::Empty => {}
            }
            sheet.cells.insert(crate::sheet_model::key(r, c), out);
        }
        if let Ok(fr) = book.worksheet_formula(&name) {
            let (fr0, fc0) = fr.start().unwrap_or((0, 0));
            for (r, c, f) in fr.used_cells() {
                if f.is_empty() {
                    continue;
                }
                let (r, c) = ((r as u32 + fr0) as i64, (c as u32 + fc0) as i64);
                let f = if is_ods { ods_to_csf_formula(f) } else { f.clone() };
                sheet.cells.entry(crate::sheet_model::key(r, c)).or_default().f = Some(f);
            }
        }
        if let Sheets::Xls(x) = &book {
            for m in x.merge_cells_by_sheet_name(&name).unwrap_or_default() {
                sheet.merges.push(Range { r1: m.start.0 as i64, c1: m.start.1 as i64, r2: m.end.0 as i64, c2: m.end.1 as i64 });
            }
        }
        if let Some((_, lay)) = layouts.iter().find(|(n, _)| *n == name) {
            apply_layout(&mut sheet, lay);
        }
        wb.sheets.push(sheet);
    }
    if wb.sheets.is_empty() {
        wb.sheets.push(create_sheet("Tabelle1"));
    }
    Ok(wb)
}

/// Breiten, Hoehen, Zahlenformate und Verbuende aus `layout` uebernehmen (nur im belegten Bereich).
fn apply_layout(sheet: &mut crate::sheet_model::Sheet, lay: &super::layout::Layout) {
    let (mut max_r, mut max_c) = (-1i64, -1i64);
    for k in sheet.cells.keys() {
        let (r, c) = split_key(k);
        max_r = max_r.max(r);
        max_c = max_c.max(c);
    }
    for m in &lay.merges {
        if !sheet.merges.contains(m) {
            sheet.merges.push(m.clone());
        }
        max_r = max_r.max(m.r2);
        max_c = max_c.max(m.c2);
    }
    for (c, w) in &lay.cols {
        if *c <= max_c {
            sheet.col_widths.insert(*c, *w);
        }
    }
    for (r, h) in &lay.rows {
        if *r <= max_r {
            sheet.row_heights.insert(*r, *h);
        }
    }
    for (k, cell) in sheet.cells.iter_mut() {
        let (r, c) = split_key(k);
        if let Some(f) = lay.fmts.get(&(r, c)) {
            let mut st = cell.s.clone().unwrap_or_default();
            st.num_fmt = Some(f.clone());
            cell.s = Some(st);
        }
    }
}

/// Zelle wie in `saveSheetJSBook` aufbereitet.
pub(crate) struct OutCell {
    /// 'n' | 'b' | 's' | 'e'
    pub t: char,
    pub n: f64,
    pub b: bool,
    pub s: String,
    pub f: Option<String>,
    pub z: Option<String>,
}

pub(crate) struct OutSheet {
    pub name: String,
    pub cells: BTreeMap<(i64, i64), OutCell>,
    pub max_r: i64,
    pub max_c: i64,
    pub merges: Vec<Range>,
    pub cols: BTreeMap<i64, f64>,
}

fn prepare(wb: &Workbook, compute_value: ComputeValue) -> Vec<OutSheet> {
    let mut out = Vec::new();
    for sheet in &wb.sheets {
        let mut ws = OutSheet { name: sheet.name.clone(), cells: BTreeMap::new(), max_r: 0, max_c: 0, merges: sheet.merges.clone(), cols: sheet.col_widths.clone() };
        for (k, cell) in &sheet.cells {
            let (r, c) = split_key(k);
            let v = if cell.f.is_some() { compute_value(&sheet.name, r, c) } else { cell.v_value() };
            if v.is_null() && cell.f.is_none() {
                continue;
            }
            let mut o = OutCell { t: 's', n: 0.0, b: false, s: String::new(), f: cell.f.clone(), z: cell.s.as_ref().and_then(|s| s.num_fmt.clone()).filter(|z| !z.is_empty()) };
            match &v {
                Value::Err(e) => {
                    o.t = 'e';
                    o.s = e.code.clone();
                }
                Value::Num(x) => {
                    o.t = 'n';
                    o.n = *x;
                }
                Value::Bool(b) => {
                    o.t = 'b';
                    o.b = *b;
                }
                Value::Null => o.s = String::new(),
                other => o.s = other.to_js_string(),
            }
            ws.cells.insert((r, c), o);
            ws.max_r = ws.max_r.max(r);
            ws.max_c = ws.max_c.max(c);
        }
        out.push(ws);
    }
    out
}

/// `saveSheetJSBook(wb, computeValue, ext)`: ods oder xls (BIFF8).
pub(crate) fn save_book(wb: &Workbook, compute_value: ComputeValue, ext: &str) -> Result<Vec<u8>, String> {
    let sheets = prepare(wb, compute_value);
    if ext == "ods" { write_ods(&sheets) } else { biff8::write_xls(&sheets) }
}

// ---------- ODS-Schreiber (SheetJS write_ods) ----------

fn esc(s: &str) -> String {
    super::xml::esc(s)
}

/// `write_text_p`
fn write_text_p(text: &str) -> String {
    let t = esc(text);
    let t = regex::Regex::new(r"  +").unwrap().replace_all(&t, |c: &regex::Captures| format!("<text:s text:c=\"{}\"/>", c[0].len())).to_string();
    let t = t.replace('\t', "<text:tab/>").replace('\n', "</text:p><text:p>");
    let t = if let Some(x) = t.strip_prefix(' ') { format!("<text:s/>{x}") } else { t };
    if let Some(x) = t.strip_suffix(' ') { format!("{x}<text:s/>") } else { t }
}

fn write_ods(sheets: &[OutSheet]) -> Result<Vec<u8>, String> {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    o.push_str("<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:number=\"urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0\" xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\" office:version=\"1.2\">\n");
    // automatische Stile
    o.push_str(" <office:automatic-styles>\n");
    o.push_str("  <number:date-style style:name=\"N37\" number:automatic-order=\"true\">\n   <number:month number:style=\"long\"/>\n   <number:text>/</number:text>\n   <number:day number:style=\"long\"/>\n   <number:text>/</number:text>\n   <number:year/>\n  </number:date-style>\n");
    let mut col_style: Vec<BTreeMap<i64, usize>> = Vec::new();
    let mut cidx = 0;
    for ws in sheets {
        let mut m = BTreeMap::new();
        for (c, w) in &ws.cols {
            m.insert(*c, cidx);
            o.push_str(&format!("  <style:style style:name=\"co{cidx}\" style:family=\"table-column\">\n   <style:table-column-properties fo:break-before=\"auto\" style:column-width=\"{}px\"/>\n  </style:style>\n", Value::Num(*w).to_js_string()));
            cidx += 1;
        }
        col_style.push(m);
    }
    o.push_str("  <style:style style:name=\"ta1\" style:family=\"table\" style:master-page-name=\"mp1\">\n   <style:table-properties table:display=\"true\" style:writing-mode=\"lr-tb\"/>\n  </style:style>\n");
    o.push_str("  <style:style style:name=\"ce1\" style:family=\"table-cell\" style:parent-style-name=\"Default\" style:data-style-name=\"N37\"/>\n");
    o.push_str(" </office:automatic-styles>\n  <office:body>\n    <office:spreadsheet>\n");
    let null_cell = "          <table:table-cell />\n";
    for (i, ws) in sheets.iter().enumerate() {
        o.push_str(&format!("      <table:table table:name=\"{}\" table:style-name=\"ta1\">\n", esc(&ws.name)));
        if !ws.cols.is_empty() {
            for c in 0..=ws.max_c {
                match col_style[i].get(&c) {
                    Some(ci) => o.push_str(&format!("        <table:table-column table:style-name=\"co{ci}\"></table:table-column>\n")),
                    None => o.push_str("        <table:table-column></table:table-column>\n"),
                }
            }
        }
        for r in 0..=ws.max_r {
            o.push_str("        <table:table-row>\n");
            for c in 0..=ws.max_c {
                let mut ct: Vec<(String, String)> = Vec::new();
                let mut skip = false;
                for m in &ws.merges {
                    if m.c1 > c || m.r1 > r || m.c2 < c || m.r2 < r {
                        continue;
                    }
                    if m.c1 != c || m.r1 != r {
                        skip = true;
                    }
                    ct.push(("table:number-columns-spanned".into(), (m.c2 - m.c1 + 1).to_string()));
                    ct.push(("table:number-rows-spanned".into(), (m.r2 - m.r1 + 1).to_string()));
                    break;
                }
                if skip {
                    o.push_str("          <table:covered-table-cell/>\n");
                    continue;
                }
                let Some(cell) = ws.cells.get(&(r, c)) else {
                    o.push_str(null_cell);
                    continue;
                };
                if let Some(f) = &cell.f {
                    ct.push(("table:formula".into(), esc(&csf_to_ods_formula(f))));
                }
                let textp = match cell.t {
                    'b' => {
                        ct.push(("office:value-type".into(), "boolean".into()));
                        ct.push(("office:boolean-value".into(), if cell.b { "true" } else { "false" }.into()));
                        if cell.b { "TRUE".to_string() } else { "FALSE".to_string() }
                    }
                    'n' => {
                        let s = Value::Num(cell.n).to_js_string();
                        ct.push(("office:value-type".into(), "float".into()));
                        ct.push(("office:value".into(), s.clone()));
                        s
                    }
                    's' => {
                        ct.push(("office:value-type".into(), "string".into()));
                        cell.s.clone()
                    }
                    _ => {
                        o.push_str(null_cell);
                        continue;
                    }
                };
                let attrs: String = ct.iter().map(|(k, v)| format!(" {k}=\"{}\"", if k == "table:formula" { v.clone() } else { esc(v) })).collect();
                o.push_str(&format!("          <table:table-cell{attrs}><text:p>{}</text:p></table:table-cell>\n", write_text_p(&textp)));
            }
            o.push_str("        </table:table-row>\n");
        }
        o.push_str("      </table:table>\n");
    }
    o.push_str("    </office:spreadsheet>\n  </office:body>\n</office:document-content>");

    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<office:document-styles xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.2\"><office:master-styles><style:master-page style:name=\"mp1\" style:page-layout-name=\"mp1\"><style:header/><style:header-left style:display=\"false\"/><style:footer/><style:footer-left style:display=\"false\"/></style:master-page></office:master-styles></office:document-styles>";
    let meta = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<office:document-meta xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" office:version=\"1.2\"><office:meta><meta:generator>Entropy</meta:generator></office:meta></office:document-meta>";
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\n <manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.2\" manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/>\n <manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\n <manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\n <manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>\n</manifest:manifest>";

    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let ze = |e: zip::result::ZipError| format!("ods: {e}");
        z.start_file("mimetype", stored).map_err(ze)?;
        z.write_all(b"application/vnd.oasis.opendocument.spreadsheet").map_err(|e| e.to_string())?;
        for (name, text) in [("content.xml", o.as_str()), ("styles.xml", styles), ("meta.xml", meta), ("META-INF/manifest.xml", manifest)] {
            z.start_file(name, deflated).map_err(ze)?;
            z.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        }
        z.finish().map_err(ze)?;
    }
    Ok(buf.into_inner())
}

// ---------- Excel-Import-Assistent ----------

/// Werte aller Blaetter wie `XLSX.read(...)` (nur `v`; Fehler als SheetJS-Fehlercode).
pub(crate) fn read_values(bytes: &[u8]) -> Result<ExcelWorkbook, String> {
    let mut book = open(bytes)?;
    let mut out = ExcelWorkbook::default();
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(|e| format!("Tabelle: {e}"))?;
        let (r0, c0) = range.start().unwrap_or((0, 0));
        let mut cells = Vec::new();
        for (r, c, d) in range.used_cells() {
            let v = match d {
                Data::Int(i) => serde_json::json!(*i as f64),
                Data::Float(x) => serde_json::json!(x),
                Data::String(s) => serde_json::json!(s),
                Data::Bool(b) => serde_json::json!(b),
                Data::DateTime(dt) => serde_json::json!(dt.as_f64()),
                Data::DateTimeIso(s) | Data::DurationIso(s) => serde_json::json!(s),
                // ABWEICHUNG: SheetJS liefert den numerischen Fehlercode; Vertrag von excel_read: Fehler als Text
                Data::Error(e) => serde_json::json!(e.to_string()),
                Data::Empty => continue,
            };
            cells.push(((r as u32 + r0) as i64, (c as u32 + c0) as i64, v));
        }
        out.sheets.push(ExcelSheet { name: name.clone(), cells: super::grid(cells) });
    }
    Ok(out)
}
