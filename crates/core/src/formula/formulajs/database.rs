//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "database" (DAVERAGE, DCOUNT, DCOUNTA, DGET,
//! DMAX, DMIN, DPRODUCT, DSTDEV, DSTDEVP, DSUM, DVAR, DVARP) mit `findResultIndex`,
//! `findField`, `rest`, `compact`. Zusatz ab 1.0.5 (vorher `#NAME?`).
//!
//! Wie im Original: Die Datenbank wird spaltenweise gelesen (`database[i]` ist eine Spalte mit
//! Ueberschrift an Stelle 0). Bereiche aus der Tabelle kommen zeilenweise an; das Ergebnis
//! entspricht deshalb (wie in 1.0.4) nicht immer Excel. Fehlende Eintraege (`undefined`) sind `None`.

use super::*;

type Js = Option<Value>;

fn rows(v: Option<&Value>) -> Result<&Vec<Value>, Value> {
    match v {
        Some(Value::Arr(a)) => Ok(a),
        // database[0].length auf Nicht-Array: TypeError in der Engine
        _ => Err(e(VALUE)),
    }
}

fn get(v: &Value, i: usize) -> Js {
    match v {
        Value::Arr(a) => a.get(i).cloned(),
        _ => None,
    }
}

fn len(v: Option<&Value>) -> Result<usize, Value> {
    match v {
        Some(Value::Arr(a)) => Ok(a.len()),
        Some(Value::Str(s)) => Ok(s.encode_utf16().count()),
        _ => Err(e(VALUE)),
    }
}

/// `findResultIndex(database, criterias)`
fn find_result_index(database: &[Value], criterias: Option<&Value>) -> Result<Vec<usize>, Value> {
    let crit = rows(criterias)?;
    let first_len = len(database.first())?;
    let mut matches: Vec<bool> = vec![false; first_len.max(1)];
    for m in matches.iter_mut().skip(1) {
        *m = true;
    }
    let mut max_len = len(crit.first())?;
    for c in crit.iter().skip(1) {
        max_len = max_len.max(len(Some(c))?);
    }
    for k in 1..database.len() {
        let row = &database[k];
        let row_len = len(Some(row))?;
        for l in 1..row_len {
            let mut current = false;
            let mut has_matching = false;
            for criteria in crit {
                let clen = len(Some(criteria))?;
                if clen < max_len {
                    continue;
                }
                let field = get(criteria, 0);
                if !strict_eq(get(row, 0).as_ref(), field.as_ref()) {
                    continue;
                }
                has_matching = true;
                for p in 1..clen {
                    if !current {
                        let c = get(criteria, p);
                        current = if is_wildcard(c.as_ref()) { true } else { criteria_match(get(row, l).as_ref(), &parse_criteria(c.as_ref())) };
                    }
                }
            }
            if has_matching && l < matches.len() {
                matches[l] = matches[l] && current;
            }
        }
    }
    Ok((0..first_len).filter(|i| *i > 0 && matches[*i]).map(|i| i - 1).collect())
}

/// Zielspalte: `rest(database[findField(database, field)])` bzw. `rest(database[field])`.
/// `None` = `undefined` (Spalte nicht gefunden).
fn target_fields(database: &[Value], field: Option<&Value>) -> Option<Vec<Js>> {
    let col = match field {
        Some(Value::Str(title)) => database.iter().find(|c| strict_eq(get(c, 0).as_ref(), Some(&Value::Str(title.clone())))),
        // database[field]: Index ueber String(field)
        other => {
            let key = jstr(other);
            key.parse::<usize>().ok().filter(|i| key == i.to_string()).and_then(|i| database.get(i))
        }
    }?;
    match col {
        Value::Arr(a) => Some(a.iter().skip(1).cloned().map(Some).collect()),
        // rest(x) auf Nicht-Array liefert x selbst; Zugriffe darauf ergeben undefined
        _ => Some(vec![]),
    }
}

/// Gemeinsamer Anfang aller D-Funktionen: Pruefung, Treffer, Zielspalte.
fn prepare(a: &[Value]) -> Result<(Vec<usize>, Option<Vec<Js>>), Value> {
    let field = arg(a, 1);
    if is_nan(field) && !matches!(field, Some(Value::Str(_))) {
        return Err(e(VALUE));
    }
    let database = rows(arg(a, 0))?;
    let idx = find_result_index(database, arg(a, 2))?;
    Ok((idx, target_fields(database, field)))
}

/// `targetFields[i]` (TypeError, wenn targetFields undefined ist).
fn pick(targets: &Option<Vec<Js>>, i: usize) -> Result<Js, Value> {
    match targets {
        Some(t) => Ok(t.get(i).cloned().flatten()),
        None => Err(e(VALUE)),
    }
}

fn values(a: &[Value]) -> Result<Vec<Js>, Value> {
    let (idx, targets) = prepare(a)?;
    idx.iter().map(|i| pick(&targets, *i)).collect()
}

fn as_arr(list: Vec<Js>) -> Value {
    Value::Arr(list.into_iter().map(|v| v.unwrap_or(Value::Null)).collect())
}

/// `compact`: falsy Werte weg.
fn compact(list: Vec<Js>) -> Vec<Js> {
    list.into_iter().filter(|v| truthy(v.as_ref())).collect()
}

/// JavaScript `a + b` (Text verkettet).
fn js_add(a: &Value, b: Option<&Value>) -> Value {
    let is_str = |v: Option<&Value>| matches!(v, Some(Value::Str(_)) | Some(Value::Arr(_)) | Some(Value::Err(_)));
    if is_str(Some(a)) || is_str(b) {
        let s = |v: Option<&Value>| match v {
            None => "undefined".to_string(),
            Some(x) => jstr(Some(x)),
        };
        Value::Str(s(Some(a)) + &s(b))
    } else {
        n(to_number(Some(a)) + to_number(b))
    }
}

macro_rules! try_v {
    ($e:expr) => {
        match $e {
            Ok(x) => x,
            Err(err) => return err,
        }
    };
}

pub fn daverage(a: &[Value]) -> Value {
    let (idx, targets) = try_v!(prepare(a));
    let mut sum = n(0.0);
    for i in &idx {
        let v = try_v!(pick(&targets, *i));
        sum = js_add(&sum, v.as_ref());
    }
    if idx.is_empty() { e(DIV0) } else { n(to_number(Some(&sum)) / idx.len() as f64) }
}

pub fn dcount(a: &[Value]) -> Value {
    super::stats::count(&[as_arr(try_v!(values(a)))])
}

pub fn dcounta(a: &[Value]) -> Value {
    super::stats::counta(&[as_arr(try_v!(values(a)))])
}

pub fn dget(a: &[Value]) -> Value {
    let (idx, targets) = try_v!(prepare(a));
    if idx.is_empty() {
        return e(VALUE);
    }
    if idx.len() > 1 {
        return e(NUM);
    }
    try_v!(pick(&targets, idx[0])).unwrap_or(Value::Null)
}

fn extreme(a: &[Value], max: bool) -> Value {
    let (idx, targets) = try_v!(prepare(a));
    let first = match idx.first() {
        Some(i) => try_v!(pick(&targets, *i)),
        // targetFields[undefined]
        None => {
            if targets.is_none() {
                return e(VALUE);
            }
            None
        }
    };
    let mut best = first;
    for i in &idx {
        let v = try_v!(pick(&targets, *i));
        let better = if max { js_lt(best.as_ref(), v.as_ref()) } else { js_gt(best.as_ref(), v.as_ref()) };
        if better {
            best = v;
        }
    }
    best.unwrap_or(Value::Null)
}

pub fn dmax(a: &[Value]) -> Value {
    extreme(a, true)
}

pub fn dmin(a: &[Value]) -> Value {
    extreme(a, false)
}

pub fn dproduct(a: &[Value]) -> Value {
    let list = compact(try_v!(values(a)));
    let mut result = 1.0;
    for v in &list {
        result *= to_number(v.as_ref());
    }
    n(result)
}

pub fn dstdev(a: &[Value]) -> Value {
    super::stats::stdev_s(&[as_arr(compact(try_v!(values(a))))])
}

pub fn dstdevp(a: &[Value]) -> Value {
    super::stats::stdev_p(&[as_arr(compact(try_v!(values(a))))])
}

pub fn dsum(a: &[Value]) -> Value {
    super::math::sum(&[as_arr(try_v!(values(a)))])
}

pub fn dvar(a: &[Value]) -> Value {
    super::stats::var_s(&[as_arr(try_v!(values(a)))])
}

pub fn dvarp(a: &[Value]) -> Value {
    super::stats::var_p(&[as_arr(try_v!(values(a)))])
}
