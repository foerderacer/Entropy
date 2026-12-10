//! Vorbild: @formulajs/formulajs 4.6.1 (npm-Paket, lib/esm/index.mjs) und die von dort
//! benutzten Teile von jStat 1.9 (jstat/dist/jstat.js).
//!
//! Funktionsbibliothek der Formel-Engine. Jede Funktion bekommt die Argumente wie in
//! JavaScript (`fn(...args)`): Bereiche als Arrays aus Zeilen, Fehler als Fehlerwerte,
//! leere Argumente als `Null`. Fehlende Argumente (JS: `undefined`) fehlen in der Liste.
//! Die Funktionen sind moeglichst woertlich uebertragen, einschliesslich der
//! JavaScript-Umwandlungen (`parseNumber`, `flatten`, Vergleiche mit `==`, ...).
//!
//! Fehlerwerte aus Zellen kommen (wie im Original ueber `toLibArg`) als neue
//! Fehlerobjekte an; Vergleiche auf Identitaet mit den Fehlern der Bibliothek
//! (`ISERR`, `ISNA`, `ERROR.TYPE`, ...) treffen deshalb wie im Original nie zu.

mod database;
pub mod date;
mod datetime;
mod engineering;
mod financial;
mod info_logic;
pub mod jstat;
mod lookup;
mod math;
mod securities;
mod stats;
mod text;
mod units;

use super::jsnum;
use super::{LibFn, Value};

/// Funktionstabelle fuer `set_functions` (JS: das Modul selbst).
pub fn table() -> super::FnTable {
    lookup_name
}

/// Alle aufrufbaren Namen dieser Bibliothek (fuer docs/formula-functions.md und Tests).
pub fn names() -> Vec<&'static str> {
    FUNCTIONS.iter().map(|(n, _)| *n).collect()
}

fn lookup_name(name: &str) -> Option<LibFn> {
    FUNCTIONS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

// ---------- Hilfen (JS-Semantik) ----------

pub(crate) const DIV0: &str = "#DIV/0!";
pub(crate) const VALUE: &str = "#VALUE!";
pub(crate) const REF: &str = "#REF!";
pub(crate) const NAME: &str = "#NAME?";
pub(crate) const NUM: &str = "#NUM!";
pub(crate) const NA: &str = "#N/A";
pub(crate) const ERROR: &str = "#ERROR!";
pub(crate) const CALC: &str = "#CALC!";

pub(crate) fn e(code: &str) -> Value {
    Value::err(code)
}

pub(crate) fn n(x: f64) -> Value {
    Value::Num(x)
}

/// Argument i (None = undefined).
pub(crate) fn arg(a: &[Value], i: usize) -> Option<&Value> {
    a.get(i)
}

pub(crate) fn is_err(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Err(_)))
}

/// Primitive Werte nach `ToPrimitive` (fuer Vergleiche).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Prim {
    Undef,
    Null,
    Num(f64),
    Str(String),
    Bool(bool),
}

/// `String(x)` fuer beliebige Werte (Fehlerobjekte: "Error: #CODE").
pub(crate) fn jstr(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Err(e)) => format!("Error: {}", e.code),
        Some(Value::Arr(a)) => a
            .iter()
            .map(|x| if x.is_null() { String::new() } else { jstr(Some(x)) })
            .collect::<Vec<_>>()
            .join(","),
        Some(other) => other.to_js_string(),
    }
}

pub(crate) fn prim(v: Option<&Value>) -> Prim {
    match v {
        None => Prim::Undef,
        Some(Value::Null) => Prim::Null,
        Some(Value::Num(x)) => Prim::Num(*x),
        Some(Value::Str(s)) => Prim::Str(s.clone()),
        Some(Value::Bool(b)) => Prim::Bool(*b),
        Some(other) => Prim::Str(jstr(Some(other))),
    }
}

fn prim_num(p: &Prim) -> f64 {
    match p {
        Prim::Undef => f64::NAN,
        Prim::Null => 0.0,
        Prim::Num(x) => *x,
        Prim::Str(s) => jsnum::str_to_number(s),
        Prim::Bool(b) => *b as i32 as f64,
    }
}

/// `Number(x)` / unaeres `+`.
pub(crate) fn to_number(v: Option<&Value>) -> f64 {
    prim_num(&prim(v))
}

/// `isNaN(x)`
pub(crate) fn is_nan(v: Option<&Value>) -> bool {
    to_number(v).is_nan()
}

/// Truthiness `!!x`.
pub(crate) fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Num(x)) => *x != 0.0 && !x.is_nan(),
        Some(Value::Str(s)) => !s.is_empty(),
        Some(Value::Bool(b)) => *b,
        Some(_) => true,
    }
}

fn utf16_lt(a: &str, b: &str) -> bool {
    a.encode_utf16().lt(b.encode_utf16())
}

/// Abstrakter Vergleich `a < b`.
pub(crate) fn js_lt(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (pa, pb) = (prim(a), prim(b));
    if let (Prim::Str(x), Prim::Str(y)) = (&pa, &pb) {
        return utf16_lt(x, y);
    }
    prim_num(&pa) < prim_num(&pb)
}
pub(crate) fn js_gt(a: Option<&Value>, b: Option<&Value>) -> bool {
    js_lt(b, a)
}
/// `a <= b` (= !(b < a), aber falsch bei NaN)
pub(crate) fn js_le(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (pa, pb) = (prim(a), prim(b));
    if let (Prim::Str(x), Prim::Str(y)) = (&pa, &pb) {
        return !utf16_lt(y, x);
    }
    prim_num(&pa) <= prim_num(&pb)
}
pub(crate) fn js_ge(a: Option<&Value>, b: Option<&Value>) -> bool {
    js_le(b, a)
}

fn is_object(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Arr(_)) | Some(Value::Err(_)))
}

/// Lose Gleichheit `a == b`.
pub(crate) fn js_loose_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    if is_object(a) && is_object(b) {
        return false; // verschiedene Objekte
    }
    let (pa, pb) = (prim(a), prim(b));
    loose_prim(&pa, &pb)
}

fn loose_prim(a: &Prim, b: &Prim) -> bool {
    use Prim::*;
    match (a, b) {
        (Undef | Null, Undef | Null) => true,
        (Undef | Null, _) | (_, Undef | Null) => false,
        (Num(x), Num(y)) => x == y,
        (Str(x), Str(y)) => x == y,
        (Bool(x), Bool(y)) => x == y,
        (Num(x), Str(s)) | (Str(s), Num(x)) => *x == jsnum::str_to_number(s),
        (Bool(x), other) => loose_prim(&Num(*x as i32 as f64), other),
        (other, Bool(y)) => loose_prim(other, &Num(*y as i32 as f64)),
    }
}

/// Strikte Gleichheit `a === b` (Objekte sind nie gleich).
pub(crate) fn strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Num(x)), Some(Value::Num(y))) => x == y,
        (Some(Value::Str(x)), Some(Value::Str(y))) => x == y,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        _ => false,
    }
}

/// `parseNumber`
pub(crate) fn parse_number(v: Option<&Value>) -> Result<f64, Value> {
    match v {
        Some(Value::Err(_)) => Err(v.unwrap().clone()),
        None | Some(Value::Null) => Ok(0.0),
        Some(Value::Bool(b)) => Ok(*b as i32 as f64),
        Some(x) => {
            if !is_nan(Some(x)) && !matches!(x, Value::Str(s) if s.is_empty()) {
                Ok(jsnum::parse_float(&jstr(Some(x))))
            } else {
                Err(e(VALUE))
            }
        }
    }
}

/// `parseNumberArray` (leere Liste → #VALUE!)
pub(crate) fn parse_number_array(arr: &[Value]) -> Result<Vec<f64>, Value> {
    if arr.is_empty() {
        return Err(e(VALUE));
    }
    let mut out = vec![0.0; arr.len()];
    for i in (0..arr.len()).rev() {
        if arr[i].is_err() {
            return Err(arr[i].clone());
        }
        out[i] = parse_number(Some(&arr[i]))?;
    }
    Ok(out)
}

/// `parseString`
pub(crate) fn parse_string(v: Option<&Value>) -> Result<String, Value> {
    match v {
        Some(Value::Err(_)) => Err(v.unwrap().clone()),
        None | Some(Value::Null) => Ok(String::new()),
        Some(x) => Ok(jstr(Some(x))),
    }
}

/// `parseBool`
pub(crate) fn parse_bool(v: Option<&Value>) -> Result<bool, Value> {
    match v {
        Some(Value::Bool(b)) => Ok(*b),
        Some(Value::Err(_)) => Err(v.unwrap().clone()),
        Some(Value::Num(x)) => Ok(*x != 0.0),
        Some(Value::Str(s)) => match s.to_uppercase().as_str() {
            "TRUE" => Ok(true),
            "FALSE" => Ok(false),
            _ => Err(e(VALUE)),
        },
        _ => Err(e(VALUE)),
    }
}

/// `flatten(...args)`: alle Arrays vollstaendig aufloesen.
pub(crate) fn flatten(args: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Arr(a) => a.iter().for_each(|x| walk(x, out)),
            other => out.push(other.clone()),
        }
    }
    args.iter().for_each(|v| walk(v, &mut out));
    out
}

/// `flatten(x)` fuer ein einzelnes Argument (undefined → [undefined] → hier: [Null]).
pub(crate) fn flatten1(v: Option<&Value>) -> Vec<Value> {
    match v {
        None => vec![Value::Null],
        Some(x) => flatten(std::slice::from_ref(x)),
    }
}

/// `anyError(...)`: erster Fehler.
pub(crate) fn any_error(list: &[Value]) -> Option<Value> {
    list.iter().find(|v| v.is_err()).cloned()
}

/// `numbers(...)`: nur Zahlen.
pub(crate) fn numbers(list: &[Value]) -> Vec<f64> {
    list.iter().filter_map(|v| if let Value::Num(x) = v { Some(*x) } else { None }).collect()
}

/// `arrayValuesToNumbers`
pub(crate) fn array_values_to_numbers(list: &[Value]) -> Vec<Value> {
    list.iter()
        .map(|v| match v {
            Value::Bool(b) => n(*b as i32 as f64),
            Value::Str(_) => n(parse_number(Some(v)).unwrap_or(0.0)),
            other => other.clone(),
        })
        .collect()
}

/// Argumentliste von `f.apply(undefined, x)`: Array → Elemente, null/undefined → leer,
/// sonst TypeError (→ Err).
pub(crate) fn apply_list(v: Option<&Value>) -> Result<Vec<Value>, Value> {
    match v {
        Some(Value::Arr(a)) => Ok(a.clone()),
        None | Some(Value::Null) => Ok(vec![]),
        _ => Err(e(VALUE)),
    }
}

pub(crate) fn sort_asc(v: &mut [f64]) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
}
pub(crate) fn sort_desc(v: &mut [f64]) {
    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
}

/// `Math.max.apply(Math, list)`
pub(crate) fn math_max(v: &[f64]) -> f64 {
    let mut m = f64::NEG_INFINITY;
    for &x in v {
        if x.is_nan() {
            return f64::NAN;
        }
        if x > m {
            m = x;
        }
    }
    m
}
pub(crate) fn math_min(v: &[f64]) -> f64 {
    let mut m = f64::INFINITY;
    for &x in v {
        if x.is_nan() {
            return f64::NAN;
        }
        if x < m {
            m = x;
        }
    }
    m
}

/// `parseInt(x, 10)` fuer beliebige Werte.
pub(crate) fn parse_int_v(v: Option<&Value>) -> f64 {
    jsnum::parse_int(&jstr(v))
}

// ---------- Kriterien (SUMIF, COUNTIF, ...) ----------

/// Zerlegtes Kriterium: Operator und Literal (None = kein Literal).
pub(crate) struct Criteria {
    op: String,
    lit: Option<Value>,
}

/// `parse(criteria + '')`
pub(crate) fn parse_criteria(c: Option<&Value>) -> Criteria {
    let expr = jstr(c);
    // tokenizeExpression
    let mut tokens: Vec<String> = Vec::new();
    let (mut val, mut sym) = (String::new(), String::new());
    for ch in expr.chars() {
        match ch {
            '>' | '<' | '=' => {
                sym.push(ch);
                if !val.is_empty() {
                    tokens.push(std::mem::take(&mut val));
                }
            }
            _ => {
                if !sym.is_empty() {
                    tokens.push(std::mem::take(&mut sym));
                }
                val.push(ch);
            }
        }
    }
    if !val.is_empty() {
        tokens.push(val);
    }
    if !sym.is_empty() {
        tokens.push(sym);
    }
    // analyzeTokens
    let valid = [">", ">=", "<", "<=", "=", "<>"];
    let mut op = None;
    let mut literal = String::new();
    for (i, t) in tokens.iter().enumerate() {
        if i == 0 && valid.contains(&t.as_str()) {
            op = Some(t.clone());
        } else {
            literal.push_str(t);
        }
    }
    let lit = if literal.is_empty() {
        None
    } else {
        // castValueToCorrectType
        let b = literal.as_bytes();
        let is_num = {
            let mut i = 0;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i == 0 {
                false
            } else if i == b.len() {
                true
            } else if b[i] == b'.' {
                let j = i + 1;
                let mut k = j;
                while k < b.len() && b[k].is_ascii_digit() {
                    k += 1;
                }
                k > j && k == b.len()
            } else {
                false
            }
        };
        if is_num {
            Some(n(if literal.contains('.') { jsnum::parse_float(&literal) } else { jsnum::parse_int(&literal) }))
        } else {
            Some(Value::Str(literal))
        }
    };
    // ohne Operator und Literal bleibt die Token-Liste leer → Vergleich immer falsch
    let op = op.unwrap_or_else(|| if lit.is_some() { "=".into() } else { String::new() });
    Criteria { op, lit }
}

/// `compute([literal(value)].concat(criteria))`
pub(crate) fn criteria_match(value: Option<&Value>, c: &Criteria) -> bool {
    let b = c.lit.as_ref();
    match c.op.as_str() {
        ">" => js_gt(value, b),
        ">=" => js_ge(value, b),
        "<" => js_lt(value, b),
        "<=" => js_le(value, b),
        "=" => js_loose_eq(value, b),
        "<>" => !js_loose_eq(value, b),
        _ => false,
    }
}

pub(crate) fn is_wildcard(c: Option<&Value>) -> bool {
    match c {
        None => true,
        Some(Value::Str(s)) => s == "*",
        _ => false,
    }
}

/// `applyCriteria(range, crit1, value1, ...)`
pub(crate) fn apply_criteria(args: &[Value]) -> Result<Vec<f64>, Value> {
    let range = parse_number_array(&flatten1(args.first()))?;
    let crit = &args[1.min(args.len())..];
    let clen = crit.len() / 2;
    let cranges: Vec<Vec<Value>> = (0..clen).map(|i| flatten1(crit.get(i * 2))).collect();
    let mut out = Vec::new();
    for i in 0..range.len() {
        let mut met = false;
        for j in 0..clen {
            let test = cranges[j].get(i);
            let c = crit.get(j * 2 + 1);
            let ok = if is_wildcard(c) { true } else { criteria_match(test, &parse_criteria(c)) };
            if !ok {
                met = false;
                break;
            }
            met = true;
        }
        if met {
            out.push(range[i]);
        }
    }
    Ok(out)
}

/// Fuehrt mehrere `parseNumber` aus; bei Fehler `anyIsError → value`.
pub(crate) fn nums_or_value(a: &[Value], idx: &[usize]) -> Result<Vec<f64>, Value> {
    let mut out = Vec::new();
    for &i in idx {
        match parse_number(arg(a, i)) {
            Ok(x) => out.push(x),
            Err(_) => return Err(e(VALUE)),
        }
    }
    Ok(out)
}

/// Fuehrt mehrere `parseNumber` aus; bei Fehler der erste Fehler (`anyError`).
pub(crate) fn nums_or_first(a: &[Value], idx: &[usize]) -> Result<Vec<f64>, Value> {
    let parsed: Vec<Result<f64, Value>> = idx.iter().map(|&i| parse_number(arg(a, i))).collect();
    if let Some(Err(err)) = parsed.iter().find(|r| r.is_err()) {
        return Err(err.clone());
    }
    Ok(parsed.into_iter().map(|r| r.unwrap()).collect())
}

/// Wert mit Standard bei undefined (`x === undefined ? d : x`).
pub(crate) fn or_undef(v: Option<&Value>, d: Value) -> Value {
    v.cloned().unwrap_or(d)
}

/// Wert mit Standard bei falsy (`x || d`).
pub(crate) fn or_falsy(v: Option<&Value>, d: Value) -> Value {
    if truthy(v) { v.unwrap().clone() } else { d }
}

macro_rules! table {
    ($($name:literal => $f:path),* $(,)?) => {
        static FUNCTIONS: &[(&str, LibFn)] = &[$(($name, $f)),*];
    };
}

table! {
    // Information
    "ISBLANK" => info_logic::isblank, "ISERR" => info_logic::iserr, "ISERROR" => info_logic::iserror,
    "ISEVEN" => info_logic::iseven, "ISLOGICAL" => info_logic::islogical, "ISNA" => info_logic::isna,
    "ISNONTEXT" => info_logic::isnontext, "ISNUMBER" => info_logic::isnumber, "ISODD" => info_logic::isodd,
    "ISTEXT" => info_logic::istext, "N" => info_logic::n_fn, "NA" => info_logic::na, "TYPE" => info_logic::type_fn,
    "ERROR.TYPE" => info_logic::error_type,
    // Logik
    "AND" => info_logic::and, "OR" => info_logic::or, "XOR" => info_logic::xor, "NOT" => info_logic::not,
    "IF" => info_logic::if_fn, "IFS" => info_logic::ifs, "IFERROR" => info_logic::iferror, "IFNA" => info_logic::ifna,
    "SWITCH" => info_logic::switch, "TRUE" => info_logic::true_fn, "FALSE" => info_logic::false_fn,
    // Nachschlagen
    "CHOOSE" => lookup::choose, "CHOOSECOLS" => lookup::choosecols, "CHOOSEROWS" => lookup::chooserows,
    "COLUMN" => lookup::column, "COLUMNS" => lookup::columns, "ROW" => lookup::row, "ROWS" => lookup::rows,
    "DROP" => lookup::drop, "TAKE" => lookup::take, "EXPAND" => lookup::expand,
    "HLOOKUP" => lookup::hlookup, "VLOOKUP" => lookup::vlookup, "INDEX" => lookup::index, "LOOKUP" => lookup::lookup,
    "MATCH" => lookup::match_fn, "SORT" => lookup::sort, "TRANSPOSE" => lookup::transpose_fn, "UNIQUE" => lookup::unique,
    "HSTACK" => lookup::hstack, "VSTACK" => lookup::vstack,
    // Text
    "CHAR" => text::char, "UNICHAR" => text::char, "CLEAN" => text::clean, "CODE" => text::code, "UNICODE" => text::code,
    "CONCATENATE" => text::concatenate, "CONCAT" => text::concatenate, "DOLLAR" => text::dollar, "EXACT" => text::exact,
    "FIND" => text::find, "FIXED" => text::fixed, "LEFT" => text::left, "LEN" => text::len, "LOWER" => text::lower,
    "MID" => text::mid, "NUMBERVALUE" => text::numbervalue, "PROPER" => text::proper, "REPLACE" => text::replace,
    "REPT" => text::rept, "RIGHT" => text::right, "SEARCH" => text::search, "SUBSTITUTE" => text::substitute,
    "T" => text::t, "TEXT" => text::text, "TEXTJOIN" => text::textjoin, "TRIM" => text::trim, "UPPER" => text::upper,
    "VALUE" => text::value,
    // Mathematik
    "ABS" => math::abs, "ACOS" => math::acos, "ACOSH" => math::acosh, "ACOT" => math::acot, "ACOTH" => math::acoth,
    "AGGREGATE" => math::aggregate, "ARABIC" => math::arabic, "ASIN" => math::asin, "ASINH" => math::asinh,
    "ATAN" => math::atan, "ATAN2" => math::atan2, "ATANH" => math::atanh, "BASE" => math::base,
    "CEILING" => math::ceiling, "ISO.CEILING" => math::ceiling, "CEILING.MATH" => math::ceiling_math,
    "CEILINGMATH" => math::ceiling_math, "CEILING.PRECISE" => math::ceiling_precise, "CEILINGPRECISE" => math::ceiling_precise,
    "ISO.CEILING.MATH" => math::ceiling_math, "ISO.CEILING.PRECISE" => math::ceiling_precise,
    "COMBIN" => math::combin, "COMBINA" => math::combina, "COS" => math::cos, "COSH" => math::cosh, "COT" => math::cot,
    "COTH" => math::coth, "CSC" => math::csc, "CSCH" => math::csch, "DECIMAL" => math::decimal, "DEGREES" => math::degrees,
    "EVEN" => math::even, "EXP" => math::exp, "FACT" => math::fact, "FACTDOUBLE" => math::factdouble,
    "FLOOR" => math::floor, "FLOOR.MATH" => math::floor_math, "FLOORMATH" => math::floor_math,
    "FLOOR.PRECISE" => math::floor_precise, "FLOORPRECISE" => math::floor_precise, "GCD" => math::gcd, "INT" => math::int,
    "LCM" => math::lcm, "LN" => math::ln, "LOG" => math::log, "LOG10" => math::log10, "MMULT" => math::mmult,
    "MOD" => math::mod_fn, "MROUND" => math::mround, "MULTINOMIAL" => math::multinomial, "MUNIT" => math::munit,
    "ODD" => math::odd, "PI" => math::pi, "POWER" => math::power, "PRODUCT" => math::product, "QUOTIENT" => math::quotient,
    "RADIANS" => math::radians, "RAND" => math::rand, "RANDBETWEEN" => math::randbetween, "ROMAN" => math::roman,
    "ROUND" => math::round, "ROUNDDOWN" => math::rounddown, "ROUNDUP" => math::roundup, "SEC" => math::sec,
    "SECH" => math::sech, "SERIESSUM" => math::seriessum, "SIGN" => math::sign, "SIN" => math::sin, "SINH" => math::sinh,
    "SQRT" => math::sqrt, "SQRTPI" => math::sqrtpi, "SUBTOTAL" => math::subtotal, "SUM" => math::sum,
    "SUMIF" => math::sumif, "SUMIFS" => math::sumifs, "SUMPRODUCT" => math::sumproduct, "SUMSQ" => math::sumsq,
    "SUMX2MY2" => math::sumx2my2, "SUMX2PY2" => math::sumx2py2, "SUMXMY2" => math::sumxmy2, "TAN" => math::tan,
    "TANH" => math::tanh, "TRUNC" => math::trunc,
    // Statistik
    "AVEDEV" => stats::avedev, "AVERAGE" => stats::average, "AVERAGEA" => stats::averagea, "AVERAGEIF" => stats::averageif,
    "AVERAGEIFS" => stats::averageifs, "BETA.DIST" => stats::beta_dist, "BETADIST" => stats::beta_dist,
    "BETA.INV" => stats::beta_inv, "BETAINV" => stats::beta_inv, "BINOM.DIST" => stats::binom_dist,
    "BINOMDIST" => stats::binom_dist, "BINOM.DIST.RANGE" => stats::binom_dist_range, "BINOMDIST.RANGE" => stats::binom_dist_range,
    "BINOM.INV" => stats::binom_inv, "CRITBINOM" => stats::binom_inv,
    "CHISQ.DIST" => stats::chisq_dist, "CHIDIST" => stats::chisq_dist, "CHISQ.DIST.RT" => stats::chisq_dist_rt,
    "CHIDISTRT" => stats::chisq_dist_rt, "CHIDIST.RT" => stats::chisq_dist_rt, "CHISQ.INV" => stats::chisq_inv, "CHIINV" => stats::chisq_inv,
    "CHISQ.INV.RT" => stats::chisq_inv_rt, "CHIINVRT" => stats::chisq_inv_rt, "CHIINV.RT" => stats::chisq_inv_rt,
    "CHISQ.TEST" => stats::chisq_test, "CHITEST" => stats::chisq_test,
    "CONFIDENCE.NORM" => stats::confidence_norm, "CONFIDENCE.T" => stats::confidence_t, "CORREL" => stats::correl,
    "COUNT" => stats::count, "COUNTA" => stats::counta, "COUNTBLANK" => stats::countblank, "COUNTIF" => stats::countif,
    "COUNTIFS" => stats::countifs, "COVARIANCE.P" => stats::covariance_p, "COVARIANCEP" => stats::covariance_p,
    "COVAR" => stats::covariance_p, "COVARIANCE.S" => stats::covariance_s, "COVARIANCES" => stats::covariance_s,
    "DEVSQ" => stats::devsq, "EXPON.DIST" => stats::expon_dist, "EXPONDIST" => stats::expon_dist,
    "F.DIST" => stats::f_dist, "FDIST" => stats::f_dist, "F.DIST.RT" => stats::f_dist_rt, "FDISTRT" => stats::f_dist_rt,
    "FDIST.RT" => stats::f_dist_rt, "F.INV" => stats::f_inv, "FINV" => stats::f_inv, "F.INV.RT" => stats::f_inv_rt,
    "FINVRT" => stats::f_inv_rt, "FINV.RT" => stats::f_inv_rt, "F.TEST" => stats::f_test, "FTEST" => stats::f_test,
    "FISHER" => stats::fisher, "FISHERINV" => stats::fisherinv, "FORECAST" => stats::forecast, "FREQUENCY" => stats::frequency,
    "GAMMA" => stats::gamma, "GAMMA.DIST" => stats::gamma_dist, "GAMMADIST" => stats::gamma_dist,
    "GAMMA.INV" => stats::gamma_inv, "GAMMAINV" => stats::gamma_inv, "GAMMALN" => stats::gammaln,
    "GAMMALN.PRECISE" => stats::gammaln_precise, "GAMMALNPRECISE" => stats::gammaln_precise, "GAUSS" => stats::gauss,
    "GEOMEAN" => stats::geomean, "GROWTH" => stats::growth, "HARMEAN" => stats::harmean,
    "HYPGEOM.DIST" => stats::hypgeom_dist, "HYPGEOMDIST" => stats::hypgeom_dist, "INTERCEPT" => stats::intercept,
    "KURT" => stats::kurt, "LARGE" => stats::large, "LINEST" => stats::linest, "LOGEST" => stats::logest,
    "LOGNORM.DIST" => stats::lognorm_dist, "LOGNORMDIST" => stats::lognorm_dist, "LOGNORM.INV" => stats::lognorm_inv,
    "LOGNORMINV" => stats::lognorm_inv, "LOGINV" => stats::lognorm_inv, "MAX" => stats::max, "MAXA" => stats::maxa,
    "MAXIFS" => stats::maxifs, "MEDIAN" => stats::median, "MIN" => stats::min, "MINA" => stats::mina,
    "MINIFS" => stats::minifs, "MODE.MULT" => stats::mode_mult, "MODEMULT" => stats::mode_mult,
    "MODE.SNGL" => stats::mode_sngl, "MODESNGL" => stats::mode_sngl, "NEGBINOM.DIST" => stats::negbinom_dist,
    "NEGBINOMDIST" => stats::negbinom_dist, "NORM.DIST" => stats::norm_dist, "NORMDIST" => stats::norm_dist,
    "NORM.INV" => stats::norm_inv, "NORMINV" => stats::norm_inv, "NORM.S.DIST" => stats::norm_s_dist,
    "NORMSDIST" => stats::norm_s_dist, "NORM.S.INV" => stats::norm_s_inv, "NORMSINV" => stats::norm_s_inv,
    "PEARSON" => stats::pearson, "PERCENTILE.EXC" => stats::percentile_exc, "PERCENTILEEXC" => stats::percentile_exc,
    "PERCENTILE.INC" => stats::percentile_inc, "PERCENTILEINC" => stats::percentile_inc,
    "PERCENTRANK.EXC" => stats::percentrank_exc, "PERCENTRANKEXC" => stats::percentrank_exc,
    "PERCENTRANK.INC" => stats::percentrank_inc, "PERCENTRANKINC" => stats::percentrank_inc,
    "PERMUT" => stats::permut, "PERMUTATIONA" => stats::permutationa, "PHI" => stats::phi,
    "POISSON.DIST" => stats::poisson_dist, "POISSONDIST" => stats::poisson_dist, "PROB" => stats::prob,
    "QUARTILE.EXC" => stats::quartile_exc, "QUARTILEEXC" => stats::quartile_exc, "QUARTILE.INC" => stats::quartile_inc,
    "QUARTILEINC" => stats::quartile_inc, "RANK.AVG" => stats::rank_avg, "RANKAVG" => stats::rank_avg,
    "RANK.EQ" => stats::rank_eq, "RANKEQ" => stats::rank_eq, "RSQ" => stats::rsq, "SKEW" => stats::skew,
    "SKEW.P" => stats::skew_p, "SKEWP" => stats::skew_p, "SLOPE" => stats::slope, "SMALL" => stats::small,
    "STANDARDIZE" => stats::standardize, "STDEV.P" => stats::stdev_p, "STDEVP" => stats::stdev_p,
    "STDEV.S" => stats::stdev_s, "STDEVS" => stats::stdev_s, "STDEVA" => stats::stdeva, "STDEVPA" => stats::stdevpa,
    "STEYX" => stats::steyx, "T.DIST" => stats::t_dist, "TDIST" => stats::t_dist, "T.DIST.2T" => stats::t_dist_2t,
    "TDIST.2T" => stats::t_dist_2t, "T.DIST.RT" => stats::t_dist_rt, "TDISTRT" => stats::t_dist_rt, "TDIST.RT" => stats::t_dist_rt,
    "T.INV" => stats::t_inv, "TINV" => stats::t_inv, "T.INV.2T" => stats::t_inv_2t, "TINV.2T" => stats::t_inv_2t,
    "T.TEST" => stats::t_test, "TTEST" => stats::t_test, "TREND" => stats::trend, "TRIMMEAN" => stats::trimmean,
    "VAR.P" => stats::var_p, "VARP" => stats::var_p, "VAR.S" => stats::var_s, "VARS" => stats::var_s,
    "VARA" => stats::vara, "VARPA" => stats::varpa, "WEIBULL.DIST" => stats::weibull_dist, "WEIBULLDIST" => stats::weibull_dist,
    "Z.TEST" => stats::z_test, "ZTEST" => stats::z_test,
    // Datum und Uhrzeit
    "DATE" => datetime::date, "DATEDIF" => datetime::datedif, "DATEVALUE" => datetime::datevalue, "DAY" => datetime::day,
    "DAYS" => datetime::days, "DAYS360" => datetime::days360, "EDATE" => datetime::edate, "EOMONTH" => datetime::eomonth,
    "HOUR" => datetime::hour, "ISOWEEKNUM" => datetime::isoweeknum, "MINUTE" => datetime::minute, "MONTH" => datetime::month,
    "NETWORKDAYS" => datetime::networkdays, "NETWORKDAYS.INTL" => datetime::networkdays_intl,
    "NETWORKDAYSINTL" => datetime::networkdays_intl, "NOW" => datetime::now, "SECOND" => datetime::second,
    "TIME" => datetime::time, "TIMEVALUE" => datetime::timevalue, "TODAY" => datetime::today, "WEEKDAY" => datetime::weekday,
    "WEEKNUM" => datetime::weeknum, "WORKDAY" => datetime::workday, "WORKDAY.INTL" => datetime::workday_intl,
    "WORKDAYINTL" => datetime::workday_intl, "YEAR" => datetime::year, "YEARFRAC" => datetime::yearfrac,
    // Finanzen
    "CUMIPMT" => financial::cumipmt, "CUMPRINC" => financial::cumprinc, "DB" => financial::db, "DDB" => financial::ddb,
    "DOLLARDE" => financial::dollarde, "DOLLARFR" => financial::dollarfr, "EFFECT" => financial::effect,
    "FV" => financial::fv, "FVSCHEDULE" => financial::fvschedule, "IPMT" => financial::ipmt, "IRR" => financial::irr,
    "ISPMT" => financial::ispmt, "MIRR" => financial::mirr, "NOMINAL" => financial::nominal, "NPER" => financial::nper,
    "NPV" => financial::npv, "PDURATION" => financial::pduration, "PMT" => financial::pmt, "PPMT" => financial::ppmt,
    "PV" => financial::pv, "RATE" => financial::rate, "RRI" => financial::rri, "SLN" => financial::sln,
    "SYD" => financial::syd, "XIRR" => financial::xirr, "XNPV" => financial::xnpv,
    // Technik (ab 1.0.5)
    "BESSELI" => engineering::besseli_fn, "BESSELJ" => engineering::besselj_fn, "BESSELK" => engineering::besselk_fn,
    "BESSELY" => engineering::bessely_fn, "BIN2DEC" => engineering::bin2dec, "BIN2HEX" => engineering::bin2hex,
    "BIN2OCT" => engineering::bin2oct, "BITAND" => engineering::bitand, "BITLSHIFT" => engineering::bitlshift,
    "BITOR" => engineering::bitor, "BITRSHIFT" => engineering::bitrshift, "BITXOR" => engineering::bitxor,
    "COMPLEX" => engineering::complex, "CONVERT" => engineering::convert, "DEC2BIN" => engineering::dec2bin,
    "DEC2HEX" => engineering::dec2hex, "DEC2OCT" => engineering::dec2oct, "DELTA" => engineering::delta,
    "ERF" => engineering::erf, "ERFC" => engineering::erfc, "GESTEP" => engineering::gestep,
    "HEX2BIN" => engineering::hex2bin, "HEX2DEC" => engineering::hex2dec, "HEX2OCT" => engineering::hex2oct,
    "IMABS" => engineering::imabs, "IMAGINARY" => engineering::imaginary, "IMARGUMENT" => engineering::imargument,
    "IMCONJUGATE" => engineering::imconjugate, "IMCOS" => engineering::imcos, "IMCOSH" => engineering::imcosh,
    "IMCOT" => engineering::imcot, "IMCSC" => engineering::imcsc, "IMCSCH" => engineering::imcsch,
    "IMDIV" => engineering::imdiv, "IMEXP" => engineering::imexp, "IMLN" => engineering::imln,
    "IMLOG10" => engineering::imlog10, "IMLOG2" => engineering::imlog2, "IMPOWER" => engineering::impower,
    "IMPRODUCT" => engineering::improduct, "IMREAL" => engineering::imreal, "IMSEC" => engineering::imsec,
    "IMSECH" => engineering::imsech, "IMSIN" => engineering::imsin, "IMSINH" => engineering::imsinh,
    "IMSQRT" => engineering::imsqrt, "IMSUB" => engineering::imsub, "IMSUM" => engineering::imsum,
    "IMTAN" => engineering::imtan, "OCT2BIN" => engineering::oct2bin, "OCT2DEC" => engineering::oct2dec,
    "OCT2HEX" => engineering::oct2hex,
    // Datenbank (ab 1.0.5)
    "DAVERAGE" => database::daverage, "DCOUNT" => database::dcount, "DCOUNTA" => database::dcounta,
    "DGET" => database::dget, "DMAX" => database::dmax, "DMIN" => database::dmin, "DPRODUCT" => database::dproduct,
    "DSTDEV" => database::dstdev, "DSTDEVP" => database::dstdevp, "DSUM" => database::dsum,
    "DVAR" => database::dvar, "DVARP" => database::dvarp,
    // Wertpapiere (ab 1.0.5)
    "ACCRINT" => securities::accrint, "COUPDAYS" => securities::coupdays, "DISC" => securities::disc,
    "PRICEDISC" => securities::pricedisc, "TBILLEQ" => securities::tbilleq, "TBILLPRICE" => securities::tbillprice,
    "TBILLYIELD" => securities::tbillyield,
}
