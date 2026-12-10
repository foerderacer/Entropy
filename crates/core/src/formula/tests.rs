//! Vorbild: test/sheet-formula.test.js (Formel-Teil) sowie Vergleichswerte aus
//! @formulajs/formulajs 4.6.1 (testdata/formulajs-fixture.json, mit Node aus der
//! Original-Engine `src/logic/formula.js` erzeugt, TZ=UTC).

use super::*;
use crate::sheet_model::{col_to_index, index_to_col, key};
use std::collections::HashMap;

fn setup() {
    set_functions(Some(formulajs::table()));
}

type Vals = HashMap<String, HashMap<String, Value>>;

fn calc_with(f: &str, vals: &Vals, get: Option<&dyn Fn(&str, i64, i64) -> Value>) -> Value {
    setup();
    let default_get = |s: &str, r: i64, c: i64| vals.get(s).and_then(|m| m.get(&key(r, c))).cloned().unwrap_or(Value::Null);
    let rows = |_: &str| 10;
    let ctx = Ctx { sheet: "S1".into(), get_value: get.unwrap_or(&default_get), used_rows: Some(&rows) };
    match parse(f) {
        Ok(ast) => evaluate(&ast, &ctx),
        Err(e) => Value::Err(e),
    }
}

fn calc(f: &str, vals: &Vals) -> Value {
    calc_with(f, vals, None)
}

fn none() -> Vals {
    HashMap::new()
}

fn s(x: &str) -> Value {
    Value::Str(x.into())
}

fn code(v: &Value) -> Option<&str> {
    match v {
        Value::Err(e) => Some(e.code.as_str()),
        _ => None,
    }
}

fn sheet(cells: &[((i64, i64), Value)]) -> HashMap<String, Value> {
    cells.iter().map(|((r, c), v)| (key(*r, *c), v.clone())).collect()
}

#[test]
fn adressen() {
    assert_eq!(col_to_index("A"), 0);
    assert_eq!(col_to_index("Z"), 25);
    assert_eq!(col_to_index("AA"), 26);
    assert_eq!(index_to_col(27), "AB");
    assert_eq!(index_to_col(col_to_index("XFD")), "XFD");
}

fn vals() -> Vals {
    let mut v = Vals::new();
    v.insert("S1".into(), sheet(&[((0, 0), Value::Num(2.0)), ((1, 0), Value::Num(3.0)), ((2, 0), s("x"))]));
    v.insert("Mein Blatt".into(), sheet(&[((0, 1), Value::Num(10.0))]));
    v
}

#[test]
fn rechnet_operatoren_mit_vorrang() {
    assert_eq!(calc("1+2*3^2", &none()), Value::Num(19.0));
    assert_eq!(calc("-(1+2)*2", &none()), Value::Num(-6.0));
    assert_eq!(calc("50%*4", &none()), Value::Num(2.0));
    assert_eq!(calc("\"a\"&\"b\"&1", &none()), s("ab1"));
    assert_eq!(calc("2>1", &none()), Value::Bool(true));
}

#[test]
fn liest_bezuege_und_bereiche() {
    let v = vals();
    assert_eq!(calc("A1*A2", &v), Value::Num(6.0));
    assert_eq!(calc("SUM(A1:A3)", &v), Value::Num(5.0));
    assert_eq!(calc("'Mein Blatt'!B1+1", &v), Value::Num(11.0));
    assert_eq!(calc("SUM(A:A)", &v), Value::Num(5.0));
}

#[test]
fn semikolon_und_if_iferror() {
    let v = vals();
    assert_eq!(calc("IF(A1>1;\"gross\";\"klein\")", &v), s("gross"));
    assert_eq!(calc("IFERROR(1/0,\"fehler\")", &none()), s("fehler"));
    assert_eq!(calc("ROUND(2.345,2)", &none()), Value::Num(2.35));
}

#[test]
fn true_und_false_als_funktion() {
    assert_eq!(calc("IF(FALSE(),1,2)", &none()), Value::Num(2.0));
    assert_eq!(calc("TRUE()", &none()), Value::Bool(true));
}

#[test]
fn na_fuer_leeren_suchwert_und_value_fuer_leertext_plus_zahl() {
    let mut v = Vals::new();
    v.insert("S1".into(), sheet(&[((0, 1), s("x"))]));
    assert_eq!(code(&calc("VLOOKUP(A1,B1:C2,2,FALSE())", &v)), Some("#N/A"));
    assert_eq!(code(&calc("\"\"+1", &none())), Some("#VALUE!"));
}

#[test]
fn ersetzt_fehler_in_bereichen_pro_zelle() {
    let mut v = Vals::new();
    v.insert("S1".into(), sheet(&[((0, 0), Value::Num(5.0)), ((1, 0), s("x")), ((2, 0), Value::Num(3.0))]));
    let get = |sh: &str, r: i64, c: i64| {
        if r == 1 {
            Value::err("#VALUE!")
        } else {
            v.get(sh).and_then(|m| m.get(&key(r, c))).cloned().unwrap_or(Value::Null)
        }
    };
    assert_eq!(calc_with("LARGE(IFERROR(A1:A3,0),2)", &v, Some(&get)), Value::Num(3.0));
}

#[test]
fn liefert_fehlerwerte() {
    assert_eq!(code(&calc("1/0", &none())), Some("#DIV/0!"));
    assert_eq!(code(&calc("FOO(1)", &none())), Some("#NAME?"));
    assert!(calc("A3+1", &vals()).is_err());
}

#[test]
fn verschiebt_relative_nicht_absolute_bezuege() {
    assert_eq!(translate_formula("A1+$B$1+B$2+$C3", 2, 1), "B3+$B$1+C$2+$C5");
    assert_eq!(translate_formula("A1", -1, 0), "#REF!");
}

#[test]
fn passt_bezuege_beim_einfuegen_und_loeschen_an() {
    assert_eq!(shift_formula("SUM(A1:A5)", "S1", "S1", "row", 2, 1), "SUM(A1:A6)");
    assert_eq!(shift_formula("A3", "S1", "S1", "row", 2, -1), "#REF!");
    assert_eq!(shift_formula("C1", "S1", "S1", "col", 0, 1), "D1");
    assert_eq!(shift_formula("S2!A3", "S1", "S1", "row", 0, 1), "S2!A3");
    assert_eq!(shift_formula("S2!A3", "S1", "S2", "row", 0, 1), "S2!A4");
}

#[test]
fn benennt_blaetter_in_formeln_um() {
    assert_eq!(rename_sheet_in_formula("Alt!A1+1", "Alt", "Neu Blatt"), "'Neu Blatt'!A1+1");
}

#[test]
fn ohne_funktionsbibliothek_name_fehler() {
    // Unbekannte Funktion → #NAME?
    assert_eq!(code(&calc("GIBTESNICHT(1)", &none())), Some("#NAME?"));
    // Objekte von formulajs sind nicht aufrufbar
    assert_eq!(code(&calc("STDEV(1,2)", &none())), Some("#NAME?"));
}

// ---------- Vergleich mit formulajs ----------

fn fixture_vals() -> Vals {
    let mut m = HashMap::new();
    let mut put = |r: i64, c: i64, v: Value| {
        m.insert(key(r, c), v);
    };
    put(0, 0, Value::Num(2.0));
    put(1, 0, Value::Num(3.0));
    put(2, 0, s("x"));
    put(0, 1, s("abc"));
    put(1, 1, Value::Bool(true));
    let cols: [(i64, &[f64]); 8] = [
        (2, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        (3, &[2.5, -1.0, 7.0, 0.0, 3.3, 10.0]),
        (4, &[44000.0, 44927.0, 45200.0]),
        (5, &[-100.0, 30.0, 40.0, 50.0]),
        (6, &[0.1, 0.2, 0.3, 0.4]),
        (7, &[39448.0, 39508.0, 39859.0, 39887.0]),
        (8, &[-10000.0, 2750.0, 4250.0, 3250.0]),
        (9, &[1.0, 2.0, 2.0, 3.0]),
    ];
    for (c, list) in cols {
        for (r, x) in list.iter().enumerate() {
            put(r as i64, c, Value::Num(*x));
        }
    }
    let mut v = Vals::new();
    v.insert("S1".into(), m);
    v
}

fn same(got: &Value, want: &serde_json::Value) -> bool {
    use serde_json::Value as J;
    match (got, want) {
        (Value::Null, J::Null) => true,
        (Value::Bool(a), J::Bool(b)) => a == b,
        (Value::Str(a), J::String(b)) => a == b,
        (Value::Num(a), J::Number(b)) => {
            let b = b.as_f64().unwrap();
            a == &b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-3)
        }
        (Value::Err(e), J::Object(o)) => o.get("err").and_then(|x| x.as_str()) == Some(e.code.as_str()),
        (Value::Arr(a), J::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y)),
        _ => false,
    }
}

#[test]
fn formulajs_vergleichswerte() {
    let data: Vec<(String, serde_json::Value)> = serde_json::from_str(include_str!("testdata/formulajs-fixture.json")).unwrap();
    let v = fixture_vals();
    let mut fails = Vec::new();
    for (f, want) in &data {
        let got = calc(f, &v);
        if !same(&got, want) && !same_complex(&got, want) {
            fails.push(format!("{f}: erwartet {want}, erhalten {got:?}"));
        }
    }
    assert!(fails.is_empty(), "{} von {} Abweichungen:\n{}", fails.len(), data.len(), fails.join("\n"));
}

/// Komplexe Zahlen als Text ("a+bi"): Teile mit Toleranz 1e-9 vergleichen (Sinus/Exponent
/// rechnen in Rust und V8 in der letzten Stelle verschieden).
fn same_complex(got: &Value, want: &serde_json::Value) -> bool {
    let (Value::Str(a), serde_json::Value::String(b)) = (got, want) else { return false };
    let re = regex::Regex::new(r"^(-?[0-9.e+-]+?)([+-][0-9.e+-]*)?([ij])?$").unwrap();
    let parts = |t: &str| -> Option<(f64, f64, String)> {
        let c = re.captures(t)?;
        let x: f64 = c[1].parse().ok()?;
        let y: f64 = c.get(2).map(|m| m.as_str().parse().unwrap_or(f64::NAN)).unwrap_or(0.0);
        Some((x, y, c.get(3).map(|m| m.as_str().to_string()).unwrap_or_default()))
    };
    let close = |p: f64, q: f64| (p - q).abs() <= 1e-9 * p.abs().max(q.abs()).max(1e-3);
    match (parts(a), parts(b)) {
        (Some((x1, y1, u1)), Some((x2, y2, u2))) => u1 == u2 && close(x1, x2) && close(y1, y2),
        _ => false,
    }
}

// ---------- JETZT/HEUTE in Ortszeit (Zusatz ab 1.0.5) ----------

#[test]
fn jetzt_und_heute_in_ortszeit() {
    // Zeitzone dieses Threads: +2 h
    fn plus2(_: f64) -> f64 {
        7200000.0
    }
    crate::clock::set_thread_offset(Some(plus2));
    let utc_now = crate::clock::now_ms() / 86400000.0 + 25569.0;
    let Value::Num(now) = calc("NOW()", &none()) else { panic!("NOW ohne Zahl") };
    assert!((now - (utc_now + 2.0 / 24.0)).abs() < 1.0 / 1440.0, "NOW {now} / UTC {utc_now}");
    let Value::Num(today) = calc("TODAY()", &none()) else { panic!("TODAY ohne Zahl") };
    assert_eq!(today, (utc_now + 2.0 / 24.0).floor());
    crate::clock::set_thread_offset(None);
}

// ---------- Vergleich mit formulajs: 71 Funktionen ab 1.0.5 ----------

/// Wie `fixture_vals`, dazu eine Datenbank (K21:N26) mit Kriterien (P21:Q22, P24:P25).
fn fixture_vals_1_0_5() -> Vals {
    let mut v = fixture_vals();
    let m = v.get_mut("S1").unwrap();
    let db: [[Value; 4]; 6] = [
        [s("Baum"), s("Hoehe"), s("Alter"), s("Ertrag")],
        [s("Apfel"), Value::Num(18.0), Value::Num(20.0), Value::Num(14.0)],
        [s("Birne"), Value::Num(12.0), Value::Num(12.0), Value::Num(10.0)],
        [s("Kirsche"), Value::Num(13.0), Value::Num(14.0), Value::Num(9.0)],
        [s("Apfel"), Value::Num(14.0), Value::Num(15.0), Value::Num(10.0)],
        [s("Birne"), Value::Num(9.0), Value::Num(8.0), Value::Num(8.0)],
    ];
    for (r, row) in db.iter().enumerate() {
        for (c, x) in row.iter().enumerate() {
            m.insert(key(20 + r as i64, 10 + c as i64), x.clone());
        }
    }
    m.insert(key(20, 15), s("Baum"));
    m.insert(key(20, 16), s("Hoehe"));
    m.insert(key(21, 15), s("Apfel"));
    m.insert(key(21, 16), s(">10"));
    m.insert(key(23, 15), s("Baum"));
    m.insert(key(24, 15), s("Birne"));
    v
}

#[test]
fn formulajs_vergleichswerte_1_0_5() {
    setup();
    let data: Vec<(String, serde_json::Value)> = serde_json::from_str(include_str!("testdata/formulajs-fixture-1-0-5.json")).unwrap();
    let v = fixture_vals_1_0_5();
    let get = |sh: &str, r: i64, c: i64| v.get(sh).and_then(|m| m.get(&key(r, c))).cloned().unwrap_or(Value::Null);
    let rows = |_: &str| 30;
    let mut fails = Vec::new();
    for (f, want) in &data {
        let ctx = Ctx { sheet: "S1".into(), get_value: &get, used_rows: Some(&rows) };
        let got = match parse(f) {
            Ok(ast) => evaluate(&ast, &ctx),
            Err(e) => Value::Err(e),
        };
        if !same(&got, want) && !same_complex(&got, want) {
            fails.push(format!("{f}: erwartet {want}, erhalten {got:?}"));
        }
    }
    assert!(fails.is_empty(), "{} von {} Abweichungen:\n{}", fails.len(), data.len(), fails.join("\n"));
}

