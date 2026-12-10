//! Vorbild: src/modules/viewers/sheet-io.js, Abschnitt "XLSX (ExcelJS)": `loadXlsx`,
//! `styleFromExcel`, `autoFilterRange`, `styleToExcel`, `excelValue`, `saveXlsx`.
//!
//! Im Original liest ExcelJS die Datei; die Zellstile kommen als ExcelJS-Stilobjekt
//! (`cell.style`) und werden unveraendert in `cell.x` abgelegt. Hier wird die Datei
//! direkt gelesen (zip + XML) und `cell.x` in derselben JSON-Form erzeugt
//! (`{ numFmt, font, border, fill, alignment }`).
// ABWEICHUNG: Beim Speichern schreibt das Original in das geladene ExcelJS-Buch zurueck.
// Hier wird mit rust_xlsxwriter eine neue Datei aus dem Modell und `cell.x` geschrieben;
// danach uebernimmt `xlsx_merge` aus der Originaldatei, was das Modell nicht kennt
// (Diagramme, Bilder, Kommentare, bedingte Formatierung, Gueltigkeitsregeln, Links,
// Farbschema). Farbschema-Farben bleiben als Verweis auf das Farbschema erhalten.

use super::xml::{self, El};
use super::{parse_range_ref, ComputeValue};
use crate::formula::{translate_formula, Value};
use crate::sheet_model::{create_sheet, fmt_kind, key, CellValue, Cell, Filter, Frozen, Style, Workbook, NUM_FORMATS};
use crate::sheet_style::{border_from_excel, border_to_excel, normalize_border, parse_theme_colors, resolve_color, ExcelBorder, ExcelColor};
use serde_json::{json, Map, Value as J};
use std::collections::HashMap;
use std::io::{Cursor, Read};

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn read_entry(z: &mut Zip, name: &str) -> Option<String> {
    let name = name.trim_start_matches('/');
    let mut f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Eingebaute Zahlenformate (wie ExcelJS `defaultnumformats`).
fn builtin_num_fmt(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy \"h\":mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00 ;(#,##0.00)",
        40 => "#,##0.00 ;[Red](#,##0.00)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

/// ExcelJS `isDateFmt`.
fn is_date_fmt(fmt: Option<&str>) -> bool {
    let Some(f) = fmt else { return false };
    if f.is_empty() {
        return false;
    }
    let f = regex::Regex::new(r"\[[^\]]*]").unwrap().replace_all(f, "");
    let f = regex::Regex::new(r#""[^"]*""#).unwrap().replace_all(&f, "");
    regex::Regex::new(r"[ymdhMsb]+").unwrap().is_match(&f)
}

fn num(s: &str) -> J {
    let x: f64 = s.trim().parse().unwrap_or(0.0);
    json!(x)
}

fn color_json(e: &El) -> Option<J> {
    let mut m = Map::new();
    if let Some(rgb) = e.attr("rgb") {
        m.insert("argb".into(), json!(rgb));
    } else if let Some(t) = e.attr("theme") {
        m.insert("theme".into(), num(t));
        if let Some(tint) = e.attr("tint") {
            m.insert("tint".into(), num(tint));
        }
    } else if let Some(i) = e.attr("indexed") {
        m.insert("indexed".into(), num(i));
    } else {
        return None;
    }
    Some(J::Object(m))
}

fn bool_val(e: &El) -> bool {
    !matches!(e.attr("val"), Some("0") | Some("false"))
}

fn font_json(f: &El) -> J {
    let mut m = Map::new();
    for c in f.els() {
        match c.name.as_str() {
            "b" => {
                m.insert("bold".into(), json!(bool_val(c)));
            }
            "i" => {
                m.insert("italic".into(), json!(bool_val(c)));
            }
            "u" => {
                let v = match c.attr("val") {
                    None | Some("single") => json!(true),
                    Some(x) => json!(x),
                };
                m.insert("underline".into(), v);
            }
            "strike" => {
                m.insert("strike".into(), json!(bool_val(c)));
            }
            "outline" => {
                m.insert("outline".into(), json!(bool_val(c)));
            }
            "sz" => {
                m.insert("size".into(), num(c.attr("val").unwrap_or("0")));
            }
            "color" => {
                if let Some(cj) = color_json(c) {
                    m.insert("color".into(), cj);
                }
            }
            "name" | "rFont" => {
                m.insert("name".into(), json!(c.attr("val").unwrap_or("")));
            }
            "family" => {
                m.insert("family".into(), num(c.attr("val").unwrap_or("0")));
            }
            "scheme" => {
                m.insert("scheme".into(), json!(c.attr("val").unwrap_or("")));
            }
            "charset" => {
                m.insert("charset".into(), num(c.attr("val").unwrap_or("0")));
            }
            "vertAlign" => {
                m.insert("vertAlign".into(), json!(c.attr("val").unwrap_or("")));
            }
            _ => {}
        }
    }
    J::Object(m)
}

fn fill_json(f: &El) -> J {
    if let Some(p) = f.child("patternFill") {
        let mut m = Map::new();
        m.insert("type".into(), json!("pattern"));
        m.insert("pattern".into(), json!(p.attr("patternType").unwrap_or("none")));
        if let Some(c) = p.child("fgColor").and_then(color_json) {
            m.insert("fgColor".into(), c);
        }
        if let Some(c) = p.child("bgColor").and_then(color_json) {
            m.insert("bgColor".into(), c);
        }
        J::Object(m)
    } else if f.child("gradientFill").is_some() {
        json!({ "type": "gradient" })
    } else {
        json!({})
    }
}

fn border_json(b: &El) -> J {
    let mut m = Map::new();
    for side in ["left", "right", "top", "bottom"] {
        if let Some(s) = b.child(side) {
            if let Some(st) = s.attr("style") {
                let mut sm = Map::new();
                sm.insert("style".into(), json!(st));
                if let Some(c) = s.child("color").and_then(color_json) {
                    sm.insert("color".into(), c);
                }
                m.insert(side.into(), J::Object(sm));
            }
        }
    }
    J::Object(m)
}

fn alignment_json(a: &El) -> J {
    let mut m = Map::new();
    if let Some(h) = a.attr("horizontal") {
        m.insert("horizontal".into(), json!(h));
    }
    if let Some(v) = a.attr("vertical") {
        m.insert("vertical".into(), json!(if v == "center" { "middle" } else { v }));
    }
    if matches!(a.attr("wrapText"), Some("1") | Some("true")) {
        m.insert("wrapText".into(), json!(true));
    }
    if matches!(a.attr("shrinkToFit"), Some("1") | Some("true")) {
        m.insert("shrinkToFit".into(), json!(true));
    }
    if let Some(i) = a.attr("indent") {
        m.insert("indent".into(), num(i));
    }
    if let Some(r) = a.attr("textRotation") {
        m.insert("textRotation".into(), if r == "255" { json!("vertical") } else { num(r) });
    }
    if let Some(r) = a.attr("readingOrder") {
        m.insert("readingOrder".into(), json!(if r == "1" { "ltr" } else if r == "2" { "rtl" } else { r }));
    }
    J::Object(m)
}

/// Stilobjekte je xf-Index (wie ExcelJS `getStyleModel`).
fn read_styles(xml_text: Option<String>) -> Vec<J> {
    let Some(t) = xml_text else { return vec![] };
    let Ok(root) = xml::parse(&t) else { return vec![] };
    let mut fmts: HashMap<u32, String> = HashMap::new();
    if let Some(nf) = root.child("numFmts") {
        for f in nf.children_named("numFmt") {
            if let (Some(id), Some(code)) = (f.attr("numFmtId").and_then(|x| x.parse().ok()), f.attr("formatCode")) {
                fmts.insert(id, code.to_string());
            }
        }
    }
    let fonts: Vec<J> = root.child("fonts").map(|f| f.children_named("font").map(font_json).collect()).unwrap_or_default();
    let fills: Vec<J> = root.child("fills").map(|f| f.children_named("fill").map(fill_json).collect()).unwrap_or_default();
    let borders: Vec<J> = root.child("borders").map(|f| f.children_named("border").map(border_json).collect()).unwrap_or_default();
    let mut out = Vec::new();
    if let Some(xfs) = root.child("cellXfs") {
        for xf in xfs.children_named("xf") {
            let mut m = Map::new();
            let id = |a: &str| xf.attr(a).and_then(|x| x.parse::<usize>().ok());
            if let Some(nid) = id("numFmtId") {
                let code = fmts.get(&(nid as u32)).cloned().or_else(|| builtin_num_fmt(nid as u32).map(String::from));
                if let Some(c) = code {
                    m.insert("numFmt".into(), json!(c));
                }
            }
            if let Some(f) = id("fontId").and_then(|i| fonts.get(i)) {
                m.insert("font".into(), f.clone());
            }
            if let Some(b) = id("borderId").and_then(|i| borders.get(i)) {
                m.insert("border".into(), b.clone());
            }
            if let Some(f) = id("fillId").and_then(|i| fills.get(i)) {
                m.insert("fill".into(), f.clone());
            }
            if let Some(a) = xf.child("alignment") {
                m.insert("alignment".into(), alignment_json(a));
            }
            out.push(J::Object(m));
        }
    }
    out
}

/// `styleFromExcel(cell, theme)` (Stil aus dem ExcelJS-Stilobjekt `x`).
pub(crate) fn style_from_excel(st: &J, theme: &[String]) -> Style {
    let mut s = Style::default();
    let font = st.get("font");
    let truthy = |v: Option<&J>| match v {
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().map(|x| x != 0.0).unwrap_or(false),
        Some(J::String(x)) => !x.is_empty(),
        Some(J::Null) | None => false,
        Some(_) => true,
    };
    if truthy(font.and_then(|f| f.get("bold"))) {
        s.bold = Some(true);
    }
    if truthy(font.and_then(|f| f.get("italic"))) {
        s.italic = Some(true);
    }
    if let Some(name) = font.and_then(|f| f.get("name")).filter(|v| truthy(Some(v))) {
        let n = match name {
            J::String(x) => x.clone(),
            other => other.to_string(),
        };
        s.font = Some(n.replace('"', ""));
    }
    if let Some(sz) = font.and_then(|f| f.get("size")).and_then(|v| v.as_f64()).filter(|x| *x != 0.0) {
        s.size = Some(sz);
    }
    let color = |v: Option<&J>| -> Option<String> {
        let c: ExcelColor = serde_json::from_value(v?.clone()).ok()?;
        resolve_color(Some(&c), theme)
    };
    if let Some(c) = color(font.and_then(|f| f.get("color"))) {
        if c != "#000000" {
            s.color = Some(c);
        }
    }
    if let Some(fill) = st.get("fill") {
        if fill.get("type").and_then(|v| v.as_str()) == Some("pattern") && fill.get("pattern").and_then(|v| v.as_str()) == Some("solid") {
            if let Some(c) = color(fill.get("fgColor")) {
                s.fill = Some(c);
            }
        }
    }
    let al = st.get("alignment");
    if let Some(h) = al.and_then(|a| a.get("horizontal")).and_then(|v| v.as_str()) {
        if ["left", "center", "right"].contains(&h) {
            s.align = Some(h.into());
        }
    }
    if let Some(v) = al.and_then(|a| a.get("vertical")).and_then(|v| v.as_str()) {
        if ["top", "middle"].contains(&v) {
            s.valign = Some(v.into());
        }
    }
    if truthy(al.and_then(|a| a.get("wrapText"))) {
        s.wrap = Some(true);
    }
    if let Some(nf) = st.get("numFmt").and_then(|v| v.as_str()) {
        if !nf.is_empty() && nf != "General" {
            s.num_fmt = Some(nf.into());
        }
    }
    let border: Option<ExcelBorder> = st.get("border").and_then(|b| serde_json::from_value(b.clone()).ok());
    if let Some(b) = border_from_excel(border.as_ref(), theme) {
        s.border = Some(crate::sheet_model::BorderSpec::Sides(b));
    }
    s
}

/// Excel-Seriennummer → wie im Original ueber `Date` (ms gerundet, Sekunden abgeschnitten).
fn date_serial(v: f64, date1904: bool) -> f64 {
    let base = if date1904 { 24107.0 } else { 25569.0 };
    let ms = ((v - base) * 24.0 * 3600.0 * 1000.0).round();
    let secs = (ms / 1000.0).floor() * 1000.0;
    secs / 86400000.0 + 25569.0
}

struct SheetRef {
    name: String,
    id: u32,
    path: String,
}

fn resolve_target(target: &str) -> String {
    if let Some(t) = target.strip_prefix('/') {
        t.to_string()
    } else {
        let mut parts: Vec<&str> = vec!["xl"];
        for p in target.split('/') {
            match p {
                ".." => {
                    parts.pop();
                }
                "." | "" => {}
                x => parts.push(x),
            }
        }
        parts.join("/")
    }
}

/// `loadXlsx(bytes)`
pub(crate) fn load_xlsx(bytes: &[u8]) -> Result<Workbook, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("xlsx: {e}"))?;
    let wbx = read_entry(&mut z, "xl/workbook.xml").ok_or("xlsx: xl/workbook.xml fehlt")?;
    let wbx = xml::parse(&wbx)?;
    let rels = read_entry(&mut z, "xl/_rels/workbook.xml.rels").and_then(|t| xml::parse(&t).ok());
    let rel_target = |id: &str| -> Option<String> { rels.as_ref()?.children_named("Relationship").find(|r| r.attr("Id") == Some(id)).and_then(|r| r.attr("Target")).map(resolve_target) };
    let date1904 = wbx.child("workbookPr").and_then(|p| p.attr("date1904")).map(|v| v == "1" || v == "true").unwrap_or(false);
    let mut sheets = Vec::new();
    if let Some(ss) = wbx.child("sheets") {
        for (i, s) in ss.children_named("sheet").enumerate() {
            let rid = s.attr("id").unwrap_or("");
            let path = rel_target(rid).unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", i + 1));
            sheets.push(SheetRef { name: s.attr("name").unwrap_or("").to_string(), id: s.attr("sheetId").and_then(|x| x.parse().ok()).unwrap_or(i as u32 + 1), path });
        }
    }
    // gemeinsame Texte
    let mut shared: Vec<String> = Vec::new();
    if let Some(t) = read_entry(&mut z, "xl/sharedStrings.xml") {
        let root = xml::parse(&t)?;
        for si in root.children_named("si") {
            let text = match si.child("t") {
                Some(t) => t.text(),
                None => si.children_named("r").map(|r| r.child("t").map(|t| t.text()).unwrap_or_default()).collect(),
            };
            shared.push(text);
        }
    }
    let styles = read_styles(read_entry(&mut z, "xl/styles.xml"));
    let theme = parse_theme_colors(read_entry(&mut z, "xl/theme/theme1.xml").as_deref());

    let mut wb = Workbook { sheets: vec![], source: Some(crate::sheet_model::Source { kind: "xlsx".into(), ..Default::default() }), default_font: None };
    for sr in &sheets {
        let Some(text) = read_entry(&mut z, &sr.path) else { continue };
        let root = xml::parse(&text)?;
        let mut sheet = create_sheet(&sr.name);
        sheet.ws_id = Some(sr.id);
        // Spalten
        let mut cols: Vec<(i64, i64, Option<f64>, Option<usize>)> = Vec::new();
        if let Some(cs) = root.child("cols") {
            for c in cs.children_named("col") {
                let p = |a: &str| c.attr(a).and_then(|x| x.parse::<i64>().ok());
                cols.push((p("min").unwrap_or(0), p("max").unwrap_or(0), c.attr("width").and_then(|x| x.parse().ok()), c.attr("style").and_then(|x| x.parse().ok())));
            }
        }
        let col_style = |c: i64| -> Option<&J> { cols.iter().find(|(a, b, _, _)| *a <= c && c <= *b).and_then(|x| x.3).and_then(|i| styles.get(i)) };
        // Verbundene Zellen
        let mut merges = Vec::new();
        if let Some(mc) = root.child("mergeCells") {
            for m in mc.children_named("mergeCell") {
                if let Some(r) = m.attr("ref").and_then(parse_range_ref) {
                    merges.push(r);
                }
            }
        }
        let is_slave = |r: i64, c: i64| merges.iter().any(|m| r >= m.r1 && r <= m.r2 && c >= m.c1 && c <= m.c2 && !(r == m.r1 && c == m.c1));
        // Zellen
        let mut column_count = 0i64;
        let mut shared_f: HashMap<String, (String, i64, i64)> = HashMap::new();
        if let Some(data) = root.child("sheetData") {
            let mut next_row = 1i64;
            for row in data.children_named("row") {
                let rn: i64 = row.attr("r").and_then(|x| x.parse().ok()).unwrap_or(next_row);
                next_row = rn + 1;
                if let Some(h) = row.attr("ht").and_then(|x| x.parse::<f64>().ok()) {
                    if h != 0.0 {
                        sheet.row_heights.insert(rn - 1, (h * 4.0 / 3.0).round());
                    }
                }
                let row_style = if matches!(row.attr("customFormat"), Some("1") | Some("true")) { row.attr("s").and_then(|x| x.parse::<usize>().ok()).and_then(|i| styles.get(i)) } else { None };
                // Zellen der Zeile nach Spalte
                let mut cells: Vec<(i64, &El)> = Vec::new();
                let mut next_col = 1i64;
                for c in row.children_named("c") {
                    let cn = c.attr("r").and_then(parse_range_ref).map(|r| r.c1 + 1).unwrap_or(next_col);
                    next_col = cn + 1;
                    cells.push((cn, c));
                }
                let count = cells.iter().map(|x| x.0).max().unwrap_or(0);
                column_count = column_count.max(count);
                for cn in 1..=count {
                    let (r0, c0) = (rn - 1, cn - 1);
                    if is_slave(r0, c0) {
                        continue;
                    }
                    let xc = cells.iter().find(|x| x.0 == cn).map(|x| x.1);
                    // Stil: Zellstil (s > 0), bei neu angelegten Zellen Zeilen-/Spaltenstil
                    let x: J = match xc {
                        Some(c) => c.attr("s").and_then(|x| x.parse::<usize>().ok()).filter(|i| *i > 0).and_then(|i| styles.get(i)).cloned().unwrap_or_else(|| json!({})),
                        None => {
                            let mut m = Map::new();
                            for k in ["numFmt", "font", "alignment", "border", "fill"] {
                                if let Some(v) = row_style.and_then(|s| s.get(k)).or_else(|| col_style(cn).and_then(|s| s.get(k))) {
                                    m.insert(k.into(), v.clone());
                                }
                            }
                            J::Object(m)
                        }
                    };
                    let s = style_from_excel(&x, &theme);
                    let mut out = Cell { v: None, f: None, s: None, x: Some(x.clone()) };
                    if !s.is_empty() {
                        out.s = Some(s.clone());
                    }
                    if let Some(c) = xc {
                        let t = c.attr("t").unwrap_or("n");
                        let vtext = c.child("v").map(|v| v.text());
                        let fel = c.child("f");
                        let mut formula: Option<String> = None;
                        let mut shared_master: Option<(String, i64, i64)> = None;
                        if let Some(f) = fel {
                            let ftext = f.text();
                            if f.attr("t") == Some("shared") {
                                let si = f.attr("si").unwrap_or("").to_string();
                                if !ftext.is_empty() {
                                    shared_f.insert(si, (ftext.clone(), r0, c0));
                                    formula = Some(ftext);
                                } else {
                                    shared_master = Some(shared_f.get(&si).cloned().unwrap_or_default());
                                }
                            } else if !ftext.is_empty() {
                                formula = Some(ftext);
                            }
                        }
                        let num_fmt = x.get("numFmt").and_then(|v| v.as_str());
                        // Wert der Zelle (bei Formeln das Ergebnis)
                        let value: Option<CellValue> = match t {
                            "s" => vtext.as_ref().and_then(|v| v.trim().parse::<usize>().ok()).and_then(|i| shared.get(i)).map(|s| CellValue::Str(s.clone())),
                            "str" => vtext.clone().map(CellValue::Str),
                            "inlineStr" => c.child("is").map(|is| {
                                CellValue::Str(match is.child("t") {
                                    Some(t) => t.text(),
                                    None => is.children_named("r").map(|r| r.child("t").map(|t| t.text()).unwrap_or_default()).collect(),
                                })
                            }),
                            "b" => vtext.as_ref().map(|v| CellValue::Bool(v.trim() == "1" || v.trim() == "true")),
                            "e" => vtext.clone().map(CellValue::Str),
                            "d" => vtext.as_ref().map(|v| CellValue::Str(v.clone())),
                            _ => vtext.as_ref().and_then(|v| v.trim().parse::<f64>().ok()).map(CellValue::Num),
                        };
                        let is_date = matches!(value, Some(CellValue::Num(_))) && is_date_fmt(num_fmt) && t == "n";
                        if let Some(f) = formula {
                            out.f = Some(f);
                        } else if let Some((mf, mr, mc)) = shared_master {
                            if !mf.is_empty() {
                                out.f = Some(translate_formula(&mf, r0 - mr, c0 - mc));
                            } else {
                                out.v = value;
                            }
                        } else if is_date {
                            if let Some(CellValue::Num(n)) = value {
                                out.v = Some(CellValue::Num(date_serial(n, date1904)));
                                if fmt_kind(out.s.as_ref().and_then(|s| s.num_fmt.as_deref())) != "date" {
                                    let mut st = out.s.clone().unwrap_or_default();
                                    st.num_fmt = Some(NUM_FORMATS.date.into());
                                    out.s = Some(st);
                                }
                            }
                        } else {
                            out.v = value;
                        }
                    }
                    sheet.cells.insert(key(r0, c0), out);
                }
            }
        }
        for c in 1..=column_count {
            if let Some(w) = cols.iter().find(|(a, b, _, _)| *a <= c && c <= *b).and_then(|x| x.2) {
                if w != 0.0 {
                    sheet.col_widths.insert(c - 1, (w * 7.0 + 5.0).round());
                }
            }
        }
        sheet.merges = merges.clone();
        if let Some(pane) = root.child("sheetViews").and_then(|v| v.child("sheetView")).and_then(|v| v.child("pane")) {
            if pane.attr("state") == Some("frozen") {
                let n = |a: &str| pane.attr(a).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as i64;
                sheet.frozen = Frozen { rows: n("ySplit"), cols: n("xSplit") };
            }
        }
        let fmt = root.child("sheetFormatPr");
        let drh = fmt.and_then(|f| f.attr("defaultRowHeight")).and_then(|x| x.parse::<f64>().ok()).unwrap_or(15.0);
        if drh != 0.0 {
            sheet.def_row_h = Some((drh * 4.0 / 3.0).round());
        }
        if let Some(dcw) = fmt.and_then(|f| f.attr("defaultColWidth")).and_then(|x| x.parse::<f64>().ok()).filter(|x| *x != 0.0) {
            sheet.def_col_w = Some((dcw * 7.0 + 5.0).round());
        }
        if let Some(afr) = root.child("autoFilter").and_then(|a| a.attr("ref")).and_then(parse_range_ref) {
            sheet.filter = Some(Filter { row: afr.r1, c1: afr.c1, c2: afr.c2, hidden: Default::default() });
        }
        wb.sheets.push(sheet);
    }
    if wb.sheets.is_empty() {
        wb.sheets.push(create_sheet("Tabelle1"));
    }
    Ok(wb)
}

// ---------- Speichern ----------

fn hex_to_argb(hex: &str) -> String {
    format!("FF{}", hex.replace('#', "").to_uppercase())
}

/// `styleToExcel(cell)` (mit dem Standard-Farbschema).
#[allow(dead_code)]
pub(crate) fn style_to_excel(cell: &Cell) -> J {
    style_to_excel_t(cell, &crate::sheet_style::default_theme())
}

/// Aufgeloeste Farbe (`#rrggbb`) eines ExcelJS-Farbobjekts.
fn resolved(c: Option<&J>, theme: &[String]) -> Option<String> {
    let ec: ExcelColor = serde_json::from_value(c?.clone()).ok()?;
    resolve_color(Some(&ec), theme).map(|h| h.to_lowercase())
}

/// `styleToExcel(cell)`. Zusatz (kein Vorbild): Farben und Rahmen, die seit dem Laden
/// unveraendert sind, bleiben in ihrer Originalform (z. B. Farbschema-Verweis mit Aufhellung).
pub(crate) fn style_to_excel_t(cell: &Cell, theme: &[String]) -> J {
    let mut base = match &cell.x {
        Some(J::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let s = cell.s.clone().unwrap_or_default();
    let mut font = match base.get("font") {
        Some(J::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    font.insert("bold".into(), json!(s.bold.unwrap_or(false)));
    font.insert("italic".into(), json!(s.italic.unwrap_or(false)));
    if let Some(f) = s.font.as_ref().filter(|f| !f.is_empty()) {
        font.insert("name".into(), json!(f));
    }
    if let Some(sz) = s.size.filter(|x| *x != 0.0) {
        font.insert("size".into(), json!(sz));
    }
    let orig_font_color = font.get("color").cloned();
    let orig_font_hex = resolved(orig_font_color.as_ref(), theme);
    let same_font_color = match (s.color.as_ref().filter(|c| !c.is_empty()), &orig_font_hex) {
        (Some(c), Some(o)) => c.to_lowercase() == *o,
        (None, Some(o)) => o == "#000000",
        _ => false,
    };
    if same_font_color {
        // unveraendert: Originalfarbe behalten
    } else if let Some(c) = s.color.as_ref().filter(|c| !c.is_empty()) {
        font.insert("color".into(), json!({ "argb": hex_to_argb(c) }));
    } else if let Some(c) = font.get("color") {
        let theme1 = c.get("theme").and_then(|t| t.as_f64()) == Some(1.0);
        let tint = c.get("tint").and_then(|t| t.as_f64()).map(|t| t != 0.0).unwrap_or(false);
        if !(theme1 && !tint) {
            font.remove("color");
        }
    }
    base.insert("font".into(), J::Object(font));
    let orig_fill_solid = base.get("fill").filter(|f| f.get("pattern").and_then(|p| p.as_str()) == Some("solid")).cloned();
    let orig_fill_hex = orig_fill_solid.as_ref().and_then(|f| resolved(f.get("fgColor"), theme));
    let same_fill = match (s.fill.as_ref().filter(|f| !f.is_empty()), &orig_fill_hex) {
        (Some(f), Some(o)) => f.to_lowercase() == *o,
        _ => false,
    };
    if same_fill {
        // unveraendert: Originalfuellung behalten
    } else if let Some(f) = s.fill.as_ref().filter(|f| !f.is_empty()) {
        base.insert("fill".into(), json!({ "type": "pattern", "pattern": "solid", "fgColor": { "argb": hex_to_argb(f) } }));
    } else if base.get("fill").and_then(|f| f.get("pattern")).and_then(|p| p.as_str()) == Some("solid") {
        base.remove("fill");
    }
    let mut al = match base.get("alignment") {
        Some(J::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    match s.align.as_ref().filter(|a| !a.is_empty()) {
        Some(a) => {
            al.insert("horizontal".into(), json!(a));
        }
        None => {
            al.remove("horizontal");
        }
    }
    al.insert("vertical".into(), json!(s.valign.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| "bottom".into())));
    al.insert("wrapText".into(), json!(s.wrap.unwrap_or(false)));
    base.insert("alignment".into(), J::Object(al));
    base.insert("numFmt".into(), json!(s.num_fmt.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "General".into())));
    let now = normalize_border(s.border.as_ref());
    let orig_border: Option<ExcelBorder> = base.get("border").and_then(|b| serde_json::from_value(b.clone()).ok());
    let before = border_from_excel(orig_border.as_ref(), theme);
    let lower = |b: Option<crate::sheet_model::Border>| {
        b.map(|mut b| {
            for side in [&mut b.t, &mut b.b, &mut b.l, &mut b.r] {
                if let Some(x) = side {
                    x.color = x.color.as_ref().map(|c| c.to_lowercase());
                }
            }
            b
        })
    };
    if !(base.contains_key("border") && lower(now.clone()) == lower(before)) {
        let border = border_to_excel(now.as_ref());
        base.insert("border".into(), serde_json::to_value(border).unwrap_or(json!({})));
    }
    J::Object(base)
}

/// Farbschema-Verweise beim Schreiben: rust_xlsxwriter kennt nur feste Farben und wenige
/// Aufhellungen. Jeder Verweis (Farbe + Aufhellung) bekommt deshalb eine eindeutige
/// Platzhalter-Farbe, die `xlsx_merge` in `styles.xml` wieder durch den Verweis ersetzt.
pub(crate) struct ColorCtx {
    theme: Vec<String>,
    /// Schluessel "theme|tint" → Platzhalter
    placeholders: HashMap<String, u32>,
}

fn theme_key(c: &J) -> Option<(i64, f64, String)> {
    let t = c.get("theme").and_then(|v| v.as_f64())? as i64;
    let tint = c.get("tint").and_then(|v| v.as_f64()).unwrap_or(0.0);
    Some((t, tint, format!("{t}|{tint}")))
}

impl ColorCtx {
    /// Sammelt alle Farbschema-Verweise und vergibt Platzhalter, die keine echte Farbe der Mappe sind.
    pub(crate) fn new(theme: Vec<String>, styles: &[J]) -> ColorCtx {
        let mut used: std::collections::HashSet<u32> = std::collections::HashSet::new();
        let mut keys: Vec<String> = Vec::new();
        fn walk(v: &J, used: &mut std::collections::HashSet<u32>, keys: &mut Vec<String>) {
            match v {
                J::Object(m) => {
                    if let Some(a) = m.get("argb").and_then(|a| a.as_str()) {
                        let hex = if a.len() >= 6 { &a[a.len() - 6..] } else { a };
                        if let Ok(x) = u32::from_str_radix(hex, 16) {
                            used.insert(x);
                        }
                    }
                    if let Some((_, _, k)) = theme_key(v) {
                        if !keys.contains(&k) {
                            keys.push(k);
                        }
                    }
                    for x in m.values() {
                        walk(x, used, keys);
                    }
                }
                J::Array(a) => a.iter().for_each(|x| walk(x, used, keys)),
                _ => {}
            }
        }
        for st in styles {
            walk(st, &mut used, &mut keys);
        }
        let mut placeholders = HashMap::new();
        let mut next: u32 = 0x0A0B0C;
        for k in keys {
            while used.contains(&next) {
                next += 1;
            }
            placeholders.insert(k, next);
            used.insert(next);
            next += 1;
        }
        ColorCtx { theme, placeholders }
    }

    /// Ersetzungen fuer `styles.xml`: (`rgb="FF…"`, `theme="…" tint="…"`).
    pub(crate) fn swaps(&self) -> Vec<(String, String)> {
        self.placeholders
            .iter()
            .map(|(k, ph)| {
                let (t, tint) = k.split_once('|').unwrap_or((k, "0"));
                let tint: f64 = tint.parse().unwrap_or(0.0);
                let repl = if tint == 0.0 { format!("theme=\"{t}\"") } else { format!("theme=\"{t}\" tint=\"{tint}\"") };
                (format!("rgb=\"FF{ph:06X}\""), repl)
            })
            .collect()
    }
}

fn color_of(c: &J, ctx: &ColorCtx) -> Option<rust_xlsxwriter::Color> {
    if let Some(a) = c.get("argb").and_then(|v| v.as_str()) {
        let hex = if a.len() >= 6 { &a[a.len() - 6..] } else { a };
        return u32::from_str_radix(hex, 16).ok().map(rust_xlsxwriter::Color::RGB);
    }
    if let Some((_, _, k)) = theme_key(c) {
        if let Some(ph) = ctx.placeholders.get(&k) {
            return Some(rust_xlsxwriter::Color::RGB(*ph));
        }
        let ec: ExcelColor = serde_json::from_value(c.clone()).ok()?;
        let hex = resolve_color(Some(&ec), &ctx.theme)?;
        return u32::from_str_radix(&hex[1..], 16).ok().map(rust_xlsxwriter::Color::RGB);
    }
    if c.get("indexed").is_some() {
        let ec: ExcelColor = serde_json::from_value(c.clone()).ok()?;
        let hex = resolve_color(Some(&ec), &ctx.theme)?;
        return u32::from_str_radix(&hex[1..], 16).ok().map(rust_xlsxwriter::Color::RGB);
    }
    None
}

fn border_of(style: &str) -> rust_xlsxwriter::FormatBorder {
    use rust_xlsxwriter::FormatBorder as B;
    match style {
        "thin" => B::Thin,
        "medium" => B::Medium,
        "dashed" => B::Dashed,
        "dotted" => B::Dotted,
        "thick" => B::Thick,
        "double" => B::Double,
        "hair" => B::Hair,
        "mediumDashed" => B::MediumDashed,
        "dashDot" => B::DashDot,
        "mediumDashDot" => B::MediumDashDot,
        "dashDotDot" => B::DashDotDot,
        "mediumDashDotDot" => B::MediumDashDotDot,
        "slantDashDot" => B::SlantDashDot,
        _ => B::Thin,
    }
}

/// ExcelJS-Stilobjekt → rust_xlsxwriter-Format.
fn format_of(st: &J, ctx: &ColorCtx) -> rust_xlsxwriter::Format {
    use rust_xlsxwriter::{Format, FormatAlign, FormatPattern, FormatUnderline};
    let mut f = Format::new();
    if let Some(font) = st.get("font") {
        if font.get("bold").and_then(|v| v.as_bool()) == Some(true) {
            f = f.set_bold();
        }
        if font.get("italic").and_then(|v| v.as_bool()) == Some(true) {
            f = f.set_italic();
        }
        if font.get("strike").and_then(|v| v.as_bool()) == Some(true) {
            f = f.set_font_strikethrough();
        }
        match font.get("underline") {
            Some(J::Bool(true)) => f = f.set_underline(FormatUnderline::Single),
            Some(J::String(u)) => {
                f = f.set_underline(match u.as_str() {
                    "double" => FormatUnderline::Double,
                    "singleAccounting" => FormatUnderline::SingleAccounting,
                    "doubleAccounting" => FormatUnderline::DoubleAccounting,
                    "none" => FormatUnderline::None,
                    _ => FormatUnderline::Single,
                })
            }
            _ => {}
        }
        if let Some(n) = font.get("name").and_then(|v| v.as_str()) {
            f = f.set_font_name(n);
        }
        if let Some(sz) = font.get("size").and_then(|v| v.as_f64()) {
            f = f.set_font_size(sz);
        }
        if let Some(c) = font.get("color").and_then(|c| color_of(c, ctx)) {
            f = f.set_font_color(c);
        }
        if let Some(fam) = font.get("family").and_then(|v| v.as_f64()) {
            f = f.set_font_family(fam as u8);
        }
    }
    if let Some(fill) = st.get("fill") {
        if fill.get("type").and_then(|v| v.as_str()) == Some("pattern") && fill.get("pattern").and_then(|v| v.as_str()) == Some("solid") {
            f = f.set_pattern(FormatPattern::Solid);
            if let Some(c) = fill.get("fgColor").and_then(|c| color_of(c, ctx)) {
                f = f.set_background_color(c);
            }
        }
    }
    if let Some(al) = st.get("alignment") {
        if let Some(h) = al.get("horizontal").and_then(|v| v.as_str()) {
            let a = match h {
                "left" => Some(FormatAlign::Left),
                "center" => Some(FormatAlign::Center),
                "right" => Some(FormatAlign::Right),
                "fill" => Some(FormatAlign::Fill),
                "justify" => Some(FormatAlign::Justify),
                "centerContinuous" => Some(FormatAlign::CenterAcross),
                "distributed" => Some(FormatAlign::Distributed),
                _ => None,
            };
            if let Some(a) = a {
                f = f.set_align(a);
            }
        }
        if let Some(v) = al.get("vertical").and_then(|v| v.as_str()) {
            let a = match v {
                "top" => Some(FormatAlign::Top),
                "middle" => Some(FormatAlign::VerticalCenter),
                "justify" => Some(FormatAlign::VerticalJustify),
                "distributed" => Some(FormatAlign::VerticalDistributed),
                // "bottom" ist Standard
                _ => None,
            };
            if let Some(a) = a {
                f = f.set_align(a);
            }
        }
        if al.get("wrapText").and_then(|v| v.as_bool()) == Some(true) {
            f = f.set_text_wrap();
        }
        if al.get("shrinkToFit").and_then(|v| v.as_bool()) == Some(true) {
            f = f.set_shrink();
        }
        if let Some(i) = al.get("indent").and_then(|v| v.as_f64()) {
            f = f.set_indent(i as u8);
        }
        match al.get("textRotation") {
            Some(J::Number(r)) => {
                if let Some(r) = r.as_f64() {
                    f = f.set_rotation(r as i16);
                }
            }
            Some(J::String(v)) if v == "vertical" => f = f.set_rotation(270),
            _ => {}
        }
    }
    if let Some(nf) = st.get("numFmt").and_then(|v| v.as_str()) {
        if nf != "General" {
            f = f.set_num_format(nf);
        }
    }
    if let Some(b) = st.get("border") {
        for side in ["top", "bottom", "left", "right"] {
            if let Some(sd) = b.get(side) {
                let Some(style) = sd.get("style").and_then(|v| v.as_str()) else { continue };
                let bs = border_of(style);
                let col = sd.get("color").and_then(|c| color_of(c, ctx));
                f = match side {
                    "top" => {
                        let f = f.set_border_top(bs);
                        if let Some(c) = col { f.set_border_top_color(c) } else { f }
                    }
                    "bottom" => {
                        let f = f.set_border_bottom(bs);
                        if let Some(c) = col { f.set_border_bottom_color(c) } else { f }
                    }
                    "left" => {
                        let f = f.set_border_left(bs);
                        if let Some(c) = col { f.set_border_left_color(c) } else { f }
                    }
                    _ => {
                        let f = f.set_border_right(bs);
                        if let Some(c) = col { f.set_border_right_color(c) } else { f }
                    }
                };
            }
        }
    }
    f
}

fn xe(e: rust_xlsxwriter::XlsxError) -> String {
    format!("xlsx: {e}")
}

/// `saveXlsx(wb, computeValue)`. `original`: Inhalt der geladenen Datei (Zusatz, siehe Kopf).
pub(crate) fn save_xlsx(wb: &Workbook, compute_value: ComputeValue, original: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let original = original.filter(|o| zip::ZipArchive::new(Cursor::new(*o)).is_ok());
    let theme = match original {
        Some(o) => {
            let mut z = zip::ZipArchive::new(Cursor::new(o)).map_err(|e| format!("xlsx: {e}"))?;
            parse_theme_colors(read_entry(&mut z, "xl/theme/theme1.xml").as_deref())
        }
        None => crate::sheet_style::default_theme(),
    };
    // Stile vorab, damit die Platzhalter fuer Farbschema-Farben eindeutig vergeben werden
    let styles: Vec<Vec<J>> = wb.sheets.iter().map(|sh| sh.cells.values().map(|c| style_to_excel_t(c, &theme)).collect()).collect();
    let all: Vec<J> = styles.iter().flatten().cloned().collect();
    let ctx = ColorCtx::new(theme, &all);
    let mut book = rust_xlsxwriter::Workbook::new();
    for (si, sheet) in wb.sheets.iter().enumerate() {
        let ws = book.add_worksheet();
        ws.set_name(&sheet.name).map_err(xe)?;
        // Verbundene Zellen zuerst (rust_xlsxwriter schreibt dabei leere Zellen), dann die Werte
        for m in &sheet.merges {
            if m.r1 == m.r2 && m.c1 == m.c2 {
                continue;
            }
            let _ = ws.merge_range(m.r1 as u32, m.c1 as u16, m.r2 as u32, m.c2 as u16, "", &rust_xlsxwriter::Format::new());
        }
        for ((k, cell), st) in sheet.cells.iter().zip(&styles[si]) {
            let (r, c) = crate::sheet_model::split_key(k);
            let (row, col) = (r as u32, c as u16);
            let fmt = format_of(st, &ctx);
            if let Some(f) = &cell.f {
                // excelValue: Formel mit Ergebnis
                let computed = compute_value(&sheet.name, r, c);
                let mut formula = rust_xlsxwriter::Formula::new(f);
                let res = match &computed {
                    Value::Err(e) => Some(e.code.clone()),
                    Value::Null => None,
                    Value::Bool(b) => Some(if *b { "TRUE".into() } else { "FALSE".into() }),
                    other => Some(other.to_js_string()),
                };
                if let Some(r) = res {
                    formula = formula.set_result(r);
                }
                ws.write_formula_with_format(row, col, formula, &fmt).map_err(xe)?;
            } else {
                match &cell.v {
                    Some(CellValue::Num(n)) => {
                        ws.write_number_with_format(row, col, *n, &fmt).map_err(xe)?;
                    }
                    Some(CellValue::Str(s)) => {
                        ws.write_string_with_format(row, col, s, &fmt).map_err(xe)?;
                    }
                    Some(CellValue::Bool(b)) => {
                        ws.write_boolean_with_format(row, col, *b, &fmt).map_err(xe)?;
                    }
                    None => {
                        ws.write_blank(row, col, &fmt).map_err(xe)?;
                    }
                }
            }
        }
        for (c, w) in &sheet.col_widths {
            // width = max(1, (w - 5) / 7) Zeichen; rust_xlsxwriter schreibt Pixel / 7 als Breite,
            // daher in Pixeln uebergeben, damit dieselbe Zeichenbreite wie bei ExcelJS entsteht.
            let chars = ((w - 5.0) / 7.0).max(1.0);
            ws.set_column_width_pixels(*c as u16, (chars * 7.0).round() as u32).map_err(xe)?;
        }
        for (r, h) in &sheet.row_heights {
            ws.set_row_height(*r as u32, h * 3.0 / 4.0).map_err(xe)?;
        }
        for r in &sheet.hidden_rows {
            ws.set_row_hidden(*r as u32).map_err(xe)?;
        }
        let Frozen { rows: fr, cols: fc } = sheet.frozen;
        if fr != 0 || fc != 0 {
            ws.set_freeze_panes(fr as u32, fc as u16).map_err(xe)?;
        }
        if let Some(f) = &sheet.filter {
            ws.autofilter(f.row as u32, f.c1 as u16, f.row as u32, f.c2 as u16).map_err(xe)?;
        }
    }
    if wb.sheets.is_empty() {
        book.add_worksheet();
    }
    // fullCalcOnLoad setzt rust_xlsxwriter selbst
    let bytes = book.save_to_buffer().map_err(xe)?;
    super::xlsx_merge::finish(&bytes, original, wb, &ctx.swaps())
}
