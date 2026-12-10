//! Vorbild: test/notebook-model.test.js (Abschnitt CSV) und eigene Rundlauf-Tests
//! (Datei schreiben → lesen → vergleichen), da es im Original keine sheet-io-Tests gibt.

use super::*;
use crate::sheet_model::{BorderSide, BorderSpec, Border, Filter, Frozen, Sheet};

// ---------- test/notebook-model.test.js: CSV ----------

#[test]
fn erkennt_trennzeichen() {
    assert_eq!(detect_delimiter("a;b;c\n1;2;3"), ";");
    assert_eq!(detect_delimiter("a,b\n1,2"), ",");
    assert_eq!(detect_delimiter("a\tb"), "\t");
}

#[test]
fn liest_anfuehrungszeichen_und_zeilenumbrueche_in_feldern() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(parse_csv("a;\"b;c\";\"d \"\"e\"\"\"\r\n1;\"x\ny\";3", ";"), vec![s(&["a", "b;c", "d \"e\""]), s(&["1", "x\ny", "3"])]);
}

// ---------- Hilfen ----------

fn num(n: f64) -> Cell {
    Cell::value(CellValue::Num(n))
}
fn text(t: &str) -> Cell {
    Cell::value(CellValue::Str(t.into()))
}

fn save(wb: &Workbook) -> Vec<u8> {
    let calc = WorkbookCalc::new(wb);
    save_workbook(wb, &|s, r, c| calc.value(s, r, c)).unwrap()
}

fn sample(kind: &str) -> Workbook {
    let mut s1 = create_sheet("Daten");
    s1.cells.insert(key(0, 0), num(2.0));
    s1.cells.insert(key(0, 1), text("Hallo"));
    s1.cells.insert(key(0, 2), Cell::value(CellValue::Bool(true)));
    s1.cells.insert(key(1, 0), Cell::formula("A1*3"));
    s1.cells.insert(key(1, 1), num(-1.5));
    s1.cells.insert(key(2, 0), Cell::formula("SUM(A1:A2)"));
    s1.merges.push(Range { r1: 3, c1: 0, r2: 3, c2: 1 });
    s1.cells.insert(key(3, 0), text("verbunden"));
    let mut s2 = create_sheet("Zwei");
    s2.cells.insert(key(0, 0), Cell::formula("Daten!A2+1"));
    Workbook { sheets: vec![s1, s2], source: Some(Source { kind: kind.into(), delim: None, ..Default::default() }), default_font: None }
}

fn v(wb: &Workbook, sheet: usize, r: i64, c: i64) -> Option<CellValue> {
    wb.sheets[sheet].cells.get(&key(r, c)).and_then(|c| c.v.clone())
}
fn f(wb: &Workbook, sheet: usize, r: i64, c: i64) -> Option<String> {
    wb.sheets[sheet].cells.get(&key(r, c)).and_then(|c| c.f.clone())
}

// ---------- Hilfsfunktionen ----------

#[test]
fn bereichsangaben() {
    assert_eq!(parse_range_ref("A1"), Some(Range { r1: 0, c1: 0, r2: 0, c2: 0 }));
    assert_eq!(parse_range_ref("b2:$C$10"), Some(Range { r1: 1, c1: 1, r2: 9, c2: 2 }));
    assert_eq!(parse_range_ref("'Blatt 1'!$A$1:$B$2"), Some(Range { r1: 0, c1: 0, r2: 1, c2: 1 }));
    assert_eq!(parse_range_ref("A"), None);
}

#[test]
fn text_dekodierung() {
    assert_eq!(decode_text("\u{FEFF}äb".as_bytes()), "äb");
    assert_eq!(decode_text(&[0x80, b'a', 0xE4]), "€aä");
}

#[test]
fn ods_formeln() {
    assert_eq!(sheetjs::ods_to_csf_formula("of:=SUM([.A1:.B2];[.C3])"), "SUM(A1:B2,C3)");
    assert_eq!(sheetjs::csf_to_ods_formula("SUM(A1:B2,C3)"), "of:=SUM([.A1:.B2];[.C3])");
}

#[test]
fn verlusthinweise() {
    assert!(save_loss_hint("csv").starts_with("CSV speichert nur Werte"));
    assert!(save_loss_hint("xlsx").starts_with("Diagramme"));
    assert!(save_loss_hint("ods").starts_with("Formatierung"));
}

// ---------- Berechnung ----------

#[test]
fn berechnung_mit_zirkelerkennung() {
    let mut wb = sample("xlsx");
    let calc = WorkbookCalc::new(&wb);
    assert_eq!(calc.value("Daten", 1, 0), Value::Num(6.0));
    assert_eq!(calc.value("daten", 2, 0), Value::Num(8.0));
    assert_eq!(calc.value("Zwei", 0, 0), Value::Num(7.0));
    assert_eq!(calc.value("Fehlt", 0, 0), Value::Err(FormulaError::new(ERR::REF)));
    assert_eq!(calc.value("Daten", 9, 9), Value::Null);
    wb.sheets[0].cells.insert(key(5, 0), Cell::formula("A6+1"));
    let calc = WorkbookCalc::new(&wb);
    assert_eq!(calc.value("Daten", 5, 0), Value::Err(FormulaError::new(ERR::CIRC)));
}

// ---------- CSV ----------

#[test]
fn csv_laden() {
    let wb = load_workbook("x.csv", "Name;Wert;Formel\r\nA;1,5;=1+2\nB;12%;wahr\n".as_bytes()).unwrap();
    assert_eq!(wb.source, Some(Source { kind: "csv".into(), delim: Some(";".into()), ..Default::default() }));
    assert_eq!(v(&wb, 0, 0, 0), Some(CellValue::Str("Name".into())));
    assert_eq!(v(&wb, 0, 1, 1), Some(CellValue::Num(1.5)));
    // Formeln aus CSV bleiben Text
    assert_eq!(v(&wb, 0, 1, 2), Some(CellValue::Str("=1+2".into())));
    assert_eq!(f(&wb, 0, 1, 2), None);
    assert_eq!(v(&wb, 0, 2, 1), Some(CellValue::Num(0.12)));
    assert_eq!(wb.sheets[0].cells[&key(2, 1)].s.as_ref().unwrap().num_fmt.as_deref(), Some(NUM_FORMATS_PERCENT));
    assert_eq!(v(&wb, 0, 2, 2), Some(CellValue::Bool(true)));
}

const NUM_FORMATS_PERCENT: &str = "0.00%";

#[test]
fn csv_speichern() {
    let mut wb = sample("csv");
    wb.source = Some(Source { kind: "csv".into(), delim: Some(";".into()), ..Default::default() });
    wb.sheets[0].cells.insert(key(0, 3), text("a;b \"c\""));
    let out = String::from_utf8(save(&wb)).unwrap();
    assert_eq!(out, "2;Hallo;TRUE;\"a;b \"\"c\"\"\"\n6;-1,5;;\n8;;;\nverbunden;;;\n");
    // Komma als Trenner: Dezimalpunkt bleibt
    wb.source = Some(Source { kind: "csv".into(), delim: None, ..Default::default() });
    let out = String::from_utf8(save(&wb)).unwrap();
    assert!(out.starts_with("2,Hallo,TRUE,\"a;b \"\"c\"\"\"\n6,-1.5,,\n"), "{out}");
    let back = load_workbook("y.csv", out.as_bytes()).unwrap();
    assert_eq!(v(&back, 0, 1, 1), Some(CellValue::Num(-1.5)));
}

// ---------- xlsx ----------

#[test]
fn xlsx_rundlauf() {
    let mut wb = sample("xlsx");
    let st = Style {
        bold: Some(true),
        italic: Some(true),
        font: Some("Calibri".into()),
        size: Some(14.0),
        color: Some("#ff0000".into()),
        fill: Some("#00ff00".into()),
        align: Some("center".into()),
        valign: Some("middle".into()),
        wrap: Some(true),
        num_fmt: Some("#,##0.00".into()),
        border: Some(BorderSpec::Sides(Border {
            t: Some(BorderSide { style: "thin".into(), color: Some("#000000".into()) }),
            b: Some(BorderSide { style: "medium".into(), color: Some("#0000ff".into()) }),
            l: None,
            r: None,
        })),
    };
    wb.sheets[0].cells.get_mut(&key(1, 1)).unwrap().s = Some(st.clone());
    wb.sheets[0].col_widths.insert(1, 145.0);
    wb.sheets[0].row_heights.insert(0, 40.0);
    wb.sheets[0].frozen = Frozen { rows: 1, cols: 1 };
    wb.sheets[0].hidden_rows.insert(4);
    wb.sheets[0].cells.insert(key(4, 0), text("versteckt"));
    wb.sheets[0].filter = Some(Filter { row: 0, c1: 0, c2: 2, hidden: Default::default() });
    let bytes = save(&wb);
    let back = load_workbook("t.xlsx", &bytes).unwrap();
    assert_eq!(back.source.as_ref().unwrap().kind, "xlsx");
    assert_eq!(back.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["Daten", "Zwei"]);
    // Werte
    assert_eq!(v(&back, 0, 0, 0), Some(CellValue::Num(2.0)));
    assert_eq!(v(&back, 0, 0, 1), Some(CellValue::Str("Hallo".into())));
    assert_eq!(v(&back, 0, 0, 2), Some(CellValue::Bool(true)));
    // Formeln (wie ExcelJS-Pfad: nur f, Wert wird neu berechnet)
    assert_eq!(f(&back, 0, 1, 0).as_deref(), Some("A1*3"));
    assert_eq!(v(&back, 0, 1, 0), None);
    assert_eq!(f(&back, 0, 2, 0).as_deref(), Some("SUM(A1:A2)"));
    assert_eq!(f(&back, 1, 0, 0).as_deref(), Some("Daten!A2+1"));
    // Stil
    let s = back.sheets[0].cells[&key(1, 1)].s.clone().unwrap();
    assert_eq!(s.bold, Some(true));
    assert_eq!(s.italic, Some(true));
    assert_eq!(s.font.as_deref(), Some("Calibri"));
    assert_eq!(s.size, Some(14.0));
    assert_eq!(s.color.as_deref().map(|c| c.to_lowercase()), Some("#ff0000".into()));
    assert_eq!(s.fill.as_deref().map(|c| c.to_lowercase()), Some("#00ff00".into()));
    assert_eq!(s.align.as_deref(), Some("center"));
    assert_eq!(s.valign.as_deref(), Some("middle"));
    assert_eq!(s.wrap, Some(true));
    assert_eq!(s.num_fmt.as_deref(), Some("#,##0.00"));
    match s.border {
        Some(BorderSpec::Sides(b)) => {
            assert_eq!(b.t.as_ref().map(|x| x.style.as_str()), Some("thin"));
            assert_eq!(b.b.as_ref().map(|x| x.style.as_str()), Some("medium"));
            assert_eq!(b.b.as_ref().and_then(|x| x.color.clone()).map(|c| c.to_lowercase()), Some("#0000ff".into()));
            assert!(b.l.is_none() && b.r.is_none());
        }
        other => panic!("Rahmen fehlt: {other:?}"),
    }
    // Blatt-Eigenschaften
    let sh: &Sheet = &back.sheets[0];
    assert_eq!(sh.merges, vec![Range { r1: 3, c1: 0, r2: 3, c2: 1 }]);
    assert_eq!(sh.col_widths.get(&1), Some(&145.0));
    assert_eq!(sh.row_heights.get(&0), Some(&40.0));
    assert_eq!(sh.frozen, Frozen { rows: 1, cols: 1 });
    // wie im Original: versteckte Zeilen werden geschrieben, beim Laden aber nicht uebernommen
    assert!(sh.hidden_rows.is_empty());
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut xml).unwrap();
    assert!(xml.contains(r#"<row r="5""#) && xml.contains(r#"hidden="1""#), "{xml}");
    let fl = sh.filter.clone().unwrap();
    assert_eq!((fl.row, fl.c1, fl.c2), (0, 0, 2));
    // Excel-Assistent liest dieselbe Datei
    let book = read_excel("t.xlsx", &bytes).unwrap();
    assert_eq!(book.sheets[0].name, "Daten");
    assert_eq!(book.sheets[0].cells[0][0], serde_json::json!(2.0));
    assert_eq!(book.sheets[0].cells[0][1], serde_json::json!("Hallo"));
    assert_eq!(book.sheets[0].cells[0][2], serde_json::json!(true));
    assert_eq!(book.sheets[0].cells[1][0], serde_json::json!(6.0));
    assert_eq!(book.sheets[0].cells[2][1], serde_json::Value::Null);
    assert_eq!(book.sheets[1].cells, vec![vec![serde_json::json!(7.0)]]);
}

#[test]
fn xlsx_datum_und_json_form() {
    let mut wb = sample("xlsx");
    wb.sheets[0].cells.insert(key(6, 0), Cell { v: Some(CellValue::Num(45000.0)), s: Some(Style { num_fmt: Some("dd.mm.yyyy".into()), ..Default::default() }), ..Default::default() });
    let back = load_workbook("t.xlsm", &save(&wb)).unwrap();
    assert_eq!(v(&back, 0, 6, 0), Some(CellValue::Num(45000.0)));
    assert_eq!(back.sheets[0].cells[&key(6, 0)].s.as_ref().unwrap().num_fmt.as_deref(), Some("dd.mm.yyyy"));
    // JSON-Form der Arbeitsmappe
    let j = serde_json::to_value(&back).unwrap();
    assert_eq!(j["source"]["type"], "xlsx");
    assert_eq!(j["sheets"][0]["name"], "Daten");
    assert_eq!(j["sheets"][0]["cells"]["0,0"]["v"], 2.0);
    assert_eq!(j["sheets"][0]["cells"]["1,0"]["f"], "A1*3");
    assert!(j["sheets"][0]["colWidths"].is_object());
    assert!(j["sheets"][0]["frozen"].is_object());
    let again: Workbook = serde_json::from_value(j).unwrap();
    assert_eq!(again, back);
}

// ---------- ods / xls ----------

fn sheetjs_rundlauf(kind: &str) {
    let wb = sample(kind);
    let bytes = save(&wb);
    let back = load_workbook(&format!("t.{kind}"), &bytes).unwrap();
    assert_eq!(back.source.as_ref().unwrap().kind, kind);
    assert_eq!(back.default_font, Some(crate::sheet_model::DefaultFont { name: "Arial".into(), size: 10.0 }));
    assert_eq!(back.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["Daten", "Zwei"]);
    assert_eq!(v(&back, 0, 0, 0), Some(CellValue::Num(2.0)));
    assert_eq!(v(&back, 0, 0, 1), Some(CellValue::Str("Hallo".into())));
    assert_eq!(v(&back, 0, 0, 2), Some(CellValue::Bool(true)));
    assert_eq!(v(&back, 0, 1, 1), Some(CellValue::Num(-1.5)));
    assert_eq!(v(&back, 0, 1, 0), Some(CellValue::Num(6.0)));
    assert_eq!(v(&back, 0, 2, 0), Some(CellValue::Num(8.0)));
    assert_eq!(v(&back, 1, 0, 0), Some(CellValue::Num(7.0)));
    assert_eq!(v(&back, 0, 3, 0), Some(CellValue::Str("verbunden".into())));
    let book = read_excel(&format!("t.{kind}"), &bytes).unwrap();
    assert_eq!(book.sheets[0].cells[0][1], serde_json::json!("Hallo"));
    assert_eq!(book.sheets[0].cells[2][0], serde_json::json!(8.0));
}

#[test]
fn ods_rundlauf() {
    sheetjs_rundlauf("ods");
    let back = load_workbook("t.ods", &save(&sample("ods"))).unwrap();
    assert_eq!(f(&back, 0, 1, 0).as_deref(), Some("A1*3"));
    assert_eq!(f(&back, 0, 2, 0).as_deref(), Some("SUM(A1:A2)"));
}

#[test]
fn xls_rundlauf() {
    sheetjs_rundlauf("xls");
    let back = load_workbook("t.xls", &save(&sample("xls"))).unwrap();
    assert_eq!(back.sheets[0].merges, vec![Range { r1: 3, c1: 0, r2: 3, c2: 1 }]);
}

#[test]
fn excel_assistent_csv() {
    let book = read_excel("a.csv", b"x,1\n,true\n").unwrap();
    assert_eq!(book.sheets.len(), 1);
    assert_eq!(book.sheets[0].cells, vec![vec![serde_json::json!("x"), serde_json::json!(1.0)], vec![serde_json::Value::Null, serde_json::json!(true)]]);
    let j = serde_json::to_value(&book).unwrap();
    assert_eq!(j["sheets"][0]["name"], "Sheet1");
}

#[test]
fn unbekannte_datei_gibt_fehler() {
    assert!(load_workbook("x.xlsx", b"kein zip").is_err());
    assert!(load_workbook("x.ods", b"kein zip").is_err());
    assert!(read_excel("x.xls", b"nichts").is_err());
}

// ---------- xlsx: Uebernahme aus der Originaldatei (Zusatz ab 1.0.5) ----------

/// 1x1-PNG
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
    0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Originaldatei mit Diagramm, Bild, Kommentar, bedingter Formatierung, Gueltigkeitsregel,
/// Link und Farbschema-Farbe (Aufhellung) auf dem zweiten Blatt.
fn rich_original() -> Vec<u8> {
    use rust_xlsxwriter::*;
    let mut book = Workbook::new();
    let first = book.add_worksheet();
    first.set_name("Erstes").unwrap();
    first.write_string(0, 0, "nur Text").unwrap();
    let ws = book.add_worksheet();
    ws.set_name("Daten").unwrap();
    let themed = Format::new().set_background_color(Color::Theme(4, 2)).set_pattern(FormatPattern::Solid);
    for r in 0..5u32 {
        ws.write_number(r, 0, (r + 1) as f64).unwrap();
        ws.write_number_with_format(r, 1, (r * 2) as f64, &themed).unwrap();
    }
    let mut chart = Chart::new(ChartType::Column);
    chart.add_series().set_values("Daten!$A$1:$A$5");
    ws.insert_chart(1, 4, &chart).unwrap();
    let image = Image::new_from_buffer(PNG).unwrap();
    ws.insert_image(10, 4, &image).unwrap();
    ws.insert_note(0, 0, &Note::new("Wichtiger Hinweis")).unwrap();
    let cf = ConditionalFormatCell::new().set_rule(ConditionalFormatCellRule::GreaterThan(3)).set_format(Format::new().set_font_color(Color::Red));
    ws.add_conditional_format(0, 0, 4, 0, &cf).unwrap();
    let dv = DataValidation::new().allow_whole_number(DataValidationRule::Between(1, 10));
    ws.add_data_validation(0, 2, 4, 2, &dv).unwrap();
    ws.write_url(6, 0, "https://example.com").unwrap();
    book.save_to_buffer().unwrap()
}

fn zip_names(bytes: &[u8]) -> Vec<String> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    z.file_names().map(|s| s.unwrap().to_string()).collect()
}

fn zip_text(bytes: &[u8], name: &str) -> String {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn save_with(wb: &Workbook, original: &[u8]) -> Vec<u8> {
    let calc = WorkbookCalc::new(wb);
    save_workbook_with_original(wb, &|s, r, c| calc.value(s, r, c), Some(original)).unwrap()
}

#[test]
fn xlsx_behaelt_diagramme_bilder_kommentare_und_regeln() {
    let orig = rich_original();
    let mut wb = load_workbook("a.xlsx", &orig).unwrap();
    // Wert aendern wie im Editor
    wb.sheets[1].cells.insert(key(0, 0), num(42.0));
    let out = save_with(&wb, &orig);
    let names = zip_names(&out);
    for part in ["xl/charts/chart1.xml", "xl/drawings/drawing1.xml", "xl/drawings/_rels/drawing1.xml.rels", "xl/comments1.xml", "xl/drawings/vmlDrawing1.vml"] {
        assert!(names.iter().any(|n| n == part), "{part} fehlt: {names:?}");
    }
    assert!(names.iter().any(|n| n.starts_with("xl/media/image")), "Bild fehlt: {names:?}");
    // Zuordnung ueber das zweite Blatt
    let sheet = zip_text(&out, "xl/worksheets/sheet2.xml");
    for tag in ["<drawing ", "<legacyDrawing ", "<conditionalFormatting", "<dataValidations", "<hyperlinks"] {
        assert!(sheet.contains(tag), "{tag} fehlt");
    }
    // Reihenfolge nach Schema: conditionalFormatting < dataValidations < hyperlinks < pageMargins < drawing < legacyDrawing
    let pos = |t: &str| sheet.find(t).unwrap_or_else(|| panic!("{t}"));
    assert!(pos("<conditionalFormatting") < pos("<dataValidations"));
    assert!(pos("<dataValidations") < pos("<hyperlinks"));
    assert!(pos("<hyperlinks") < pos("<pageMargins"));
    assert!(pos("<pageMargins") < pos("<drawing "));
    assert!(pos("<drawing ") < pos("<legacyDrawing "));
    // erstes Blatt bekommt nichts
    assert!(!zip_text(&out, "xl/worksheets/sheet1.xml").contains("<drawing"));
    // alle Beziehungen des Blatts zeigen auf vorhandene Teile, Kennungen passen zu den Elementen
    let rels = zip_text(&out, "xl/worksheets/_rels/sheet2.xml.rels");
    let root = xml::parse(&rels).unwrap();
    for r in root.children_named("Relationship") {
        let id = r.attr("Id").unwrap();
        if r.attr("TargetMode") != Some("External") {
            let target = r.attr("Target").unwrap().replace("../", "xl/");
            assert!(names.contains(&target), "{target} fehlt");
        }
        let is_comment = r.attr("Type").unwrap().ends_with("/comments");
        assert!(is_comment || sheet.contains(&format!("\"{id}\"")), "{id} nicht im Blatt");
    }
    // Inhaltstypen
    let ct = zip_text(&out, "[Content_Types].xml");
    assert!(ct.contains("/xl/charts/chart1.xml") && ct.contains("/xl/comments1.xml") && ct.contains("Extension=\"png\"") && ct.contains("Extension=\"vml\""));
    // bedingte Formatierung braucht die dxfs
    assert!(zip_text(&out, "xl/styles.xml").contains("<dxf>"));
    // alle XML-Teile sind gueltig
    for n in &names {
        if n.ends_with(".xml") || n.ends_with(".rels") || n.ends_with(".vml") {
            assert!(xml::parse(&zip_text(&out, n)).is_ok(), "{n} ist kein gueltiges XML");
        }
    }
    // erneut lesbar, Aenderung enthalten, calamine liest die Datei
    let back = load_workbook("a.xlsx", &out).unwrap();
    assert_eq!(v(&back, 1, 0, 0), Some(CellValue::Num(42.0)));
    assert!(read_excel("a.xlsx", &out).is_ok());
    // zweites Speichern auf Basis der gespeicherten Datei verliert nichts
    let out2 = save_with(&back, &out);
    assert!(zip_names(&out2).iter().any(|n| n == "xl/charts/chart1.xml"));
    assert_eq!(zip_text(&out2, "xl/worksheets/sheet2.xml").matches("<drawing ").count(), 1);
}

#[test]
fn xlsx_behaelt_farbschema_verweise() {
    let orig = rich_original();
    let wb = load_workbook("a.xlsx", &orig).unwrap();
    let out = save_with(&wb, &orig);
    let styles = zip_text(&out, "xl/styles.xml");
    assert!(styles.contains("theme=\"4\" tint="), "Farbschema-Verweis fehlt: {styles}");
    assert!(!styles.contains("rgb=\"FF0A0B0C\""), "Platzhalter uebrig");
    // nach dem Laden dieselbe Farbe wie vorher
    let back = load_workbook("a.xlsx", &out).unwrap();
    let fill = |w: &Workbook| w.sheets[1].cells.get(&key(0, 1)).and_then(|c| c.s.clone()).and_then(|s| s.fill);
    assert_eq!(fill(&back), fill(&wb));
    assert!(fill(&wb).is_some());
}

#[test]
fn xlsx_geaenderte_farbe_wird_fest() {
    let orig = rich_original();
    let mut wb = load_workbook("a.xlsx", &orig).unwrap();
    let cell = wb.sheets[1].cells.get_mut(&key(0, 1)).unwrap();
    let mut s = cell.s.clone().unwrap_or_default();
    s.fill = Some("#ff0000".into());
    cell.s = Some(s);
    let out = save_with(&wb, &orig);
    let back = load_workbook("a.xlsx", &out).unwrap();
    assert_eq!(back.sheets[1].cells.get(&key(0, 1)).and_then(|c| c.s.clone()).and_then(|s| s.fill).map(|f| f.to_lowercase()), Some("#ff0000".into()));
}

#[test]
fn xlsx_ohne_original_wie_bisher() {
    let wb = sample("xlsx");
    let out = save(&wb);
    let names = zip_names(&out);
    assert!(!names.iter().any(|n| n.contains("drawing")));
    assert!(load_workbook("a.xlsx", &out).is_ok());
}

/// Schreibt Original und gespeicherte Fassung nach `$ENTROPY_XLSX_OUT` (Sichtpruefung, z. B. mit LibreOffice).
#[test]
#[ignore]
fn xlsx_beispieldateien_schreiben() {
    let dir = std::env::var("ENTROPY_XLSX_OUT").unwrap();
    let orig = rich_original();
    let mut wb = load_workbook("a.xlsx", &orig).unwrap();
    wb.sheets[1].cells.insert(key(0, 0), num(42.0));
    std::fs::write(format!("{dir}/original.xlsx"), &orig).unwrap();
    std::fs::write(format!("{dir}/gespeichert.xlsx"), save_with(&wb, &orig)).unwrap();
}

/// Quelle fuer testdata/layout.{xls,ods} (mit LibreOffice umgewandelt, siehe Test unten).
#[test]
#[ignore]
fn layout_quelle_schreiben() {
    use rust_xlsxwriter::*;
    let dir = std::env::var("ENTROPY_XLSX_OUT").unwrap();
    let mut book = Workbook::new();
    let ws = book.add_worksheet();
    ws.set_name("Layout").unwrap();
    ws.set_column_width_pixels(1, 150).unwrap();
    ws.set_row_height(2, 30.0).unwrap();
    ws.write_number_with_format(0, 0, 1234.5, &Format::new().set_num_format("#,##0.00")).unwrap();
    ws.write_number_with_format(1, 0, 0.25, &Format::new().set_num_format("0%")).unwrap();
    ws.write_number_with_format(2, 0, 45382.0, &Format::new().set_num_format("dd.mm.yyyy")).unwrap();
    ws.write_number(3, 0, 7.0).unwrap();
    ws.merge_range(5, 0, 5, 1, "verbunden", &Format::new()).unwrap();
    ws.write_string(2, 1, "Text").unwrap();
    book.save(format!("{dir}/layout.xlsx")).unwrap();
}

fn fmt_at(wb: &Workbook, r: i64, c: i64) -> Option<String> {
    wb.sheets[0].cells.get(&key(r, c)).and_then(|c| c.s.clone()).and_then(|s| s.num_fmt)
}

#[test]
fn xls_liest_breiten_hoehen_formate() {
    let wb = load_workbook("layout.xls", include_bytes!("testdata/layout.xls")).unwrap();
    let s = &wb.sheets[0];
    let w = s.col_widths.get(&1).copied().unwrap_or(0.0);
    assert!((w - 150.0).abs() <= 8.0, "Breite B {w}: {:?}", s.col_widths);
    assert_eq!(s.row_heights.get(&2).copied(), Some(40.0), "{:?}", s.row_heights);
    assert_eq!(fmt_at(&wb, 0, 0).as_deref(), Some("#,##0.00"));
    assert_eq!(fmt_at(&wb, 1, 0).as_deref(), Some("0%"));
    assert_eq!(fmt_at(&wb, 2, 0).map(|f| f.to_lowercase().replace('\\', "")).as_deref(), Some("dd.mm.yyyy"));
    assert_eq!(fmt_at(&wb, 3, 0), None);
    assert_eq!(v(&wb, 0, 2, 0), Some(CellValue::Num(45382.0)));
    assert!(s.merges.contains(&Range { r1: 5, c1: 0, r2: 5, c2: 1 }));
}

#[test]
fn ods_liest_breiten_hoehen_formate_und_verbuende() {
    let wb = load_workbook("layout.ods", include_bytes!("testdata/layout.ods")).unwrap();
    let s = &wb.sheets[0];
    // LibreOffice rechnet die Breite beim Umwandeln in Zoll um (1,875 in = 180 px)
    let w = s.col_widths.get(&1).copied().unwrap_or(0.0);
    assert!((w - 180.0).abs() <= 2.0, "Breite B {w}: {:?}", s.col_widths);
    assert_eq!(s.row_heights.get(&2).copied(), Some(40.0), "{:?}", s.row_heights);
    assert_eq!(fmt_at(&wb, 0, 0).as_deref(), Some("#,##0.00"));
    assert_eq!(fmt_at(&wb, 1, 0).as_deref(), Some("0%"));
    assert_eq!(fmt_at(&wb, 2, 0).as_deref(), Some("dd.mm.yyyy"));
    assert_eq!(fmt_at(&wb, 3, 0), None);
    // Datum als Zahl (vorher Text "2024-03-31")
    assert_eq!(v(&wb, 0, 2, 0), Some(CellValue::Num(45382.0)));
    assert!(s.merges.contains(&Range { r1: 5, c1: 0, r2: 5, c2: 1 }), "{:?}", s.merges);
}

#[test]
fn iso_datum_und_dauer() {
    assert_eq!(layout::iso_date_serial("2024-03-31"), Some(45382.0));
    assert_eq!(layout::iso_date_serial("1899-12-30T12:00:00"), Some(0.5));
    assert_eq!(layout::iso_duration_days("PT12H00M00S"), Some(0.5));
    assert_eq!(layout::iso_duration_days("P1DT6H"), Some(1.25));
}

#[test]
fn xls_breite_bleibt_beim_speichern_gleich() {
    let wb = load_workbook("layout.xls", include_bytes!("testdata/layout.xls")).unwrap();
    let out = save(&wb);
    let back = load_workbook("a.xls", &out).unwrap();
    assert_eq!(back.sheets[0].col_widths.get(&1), wb.sheets[0].col_widths.get(&1));
}
