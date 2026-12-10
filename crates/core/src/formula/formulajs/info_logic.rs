//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitte "information" und "logical".
//! Fehler aus Zellen sind neue Fehlerobjekte; die Identitaetsvergleiche des Originals
//! (`value === na`, `indexOf(value)`) treffen deshalb nie zu.

use super::*;

pub fn isblank(a: &[Value]) -> Value {
    Value::Bool(matches!(arg(a, 0), Some(Value::Null)))
}

fn iserr_v(v: Option<&Value>) -> bool {
    // [value, ref, div0, num, name, nil].indexOf(v) >= 0: nie fuer fremde Fehler
    matches!(v, Some(Value::Num(x)) if x.is_nan() || !x.is_finite())
}

pub fn iserr(a: &[Value]) -> Value {
    Value::Bool(iserr_v(arg(a, 0)))
}

pub fn iserror(a: &[Value]) -> Value {
    Value::Bool(iserr_v(arg(a, 0)))
}

pub fn iseven(a: &[Value]) -> Value {
    let x = to_number(arg(a, 0)).abs().floor();
    Value::Bool(js_int32(x) & 1 == 0)
}

pub(crate) fn js_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    (if m >= 2147483648.0 { m - 4294967296.0 } else { m }) as i32
}

pub fn islogical(a: &[Value]) -> Value {
    Value::Bool(matches!(arg(a, 0), Some(Value::Bool(_))))
}

pub fn isna(_a: &[Value]) -> Value {
    Value::Bool(false)
}

pub fn isnontext(a: &[Value]) -> Value {
    Value::Bool(!matches!(arg(a, 0), Some(Value::Str(_))))
}

pub(crate) fn isnumber_v(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Num(x)) if x.is_finite())
}

pub fn isnumber(a: &[Value]) -> Value {
    Value::Bool(isnumber_v(arg(a, 0)))
}

pub fn isodd(a: &[Value]) -> Value {
    let x = to_number(arg(a, 0)).abs().floor();
    Value::Bool(js_int32(x) & 1 == 1)
}

pub fn istext(a: &[Value]) -> Value {
    Value::Bool(matches!(arg(a, 0), Some(Value::Str(_))))
}

pub fn n_fn(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if isnumber_v(v) {
        return v.unwrap().clone();
    }
    match v {
        Some(Value::Bool(b)) => n(*b as i32 as f64),
        Some(Value::Num(x)) if x.is_nan() || x.is_infinite() => v.unwrap().clone(), // ISERROR
        _ => n(0.0),
    }
}

pub fn na(_a: &[Value]) -> Value {
    e(NA)
}

pub fn type_fn(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if isnumber_v(v) {
        return n(1.0);
    }
    match v {
        Some(Value::Str(_)) => n(2.0),
        Some(Value::Bool(_)) => n(4.0),
        Some(Value::Num(_)) => n(16.0),
        Some(Value::Arr(_)) => n(64.0),
        _ => Value::Null,
    }
}

pub fn error_type(_a: &[Value]) -> Value {
    e(NA)
}

fn logic_fold(a: &[Value], mut step: impl FnMut(&mut f64, bool)) -> Result<Option<f64>, Value> {
    let mut result: Option<f64> = None;
    for v in flatten(a) {
        match v {
            Value::Err(_) => return Err(v),
            Value::Null | Value::Str(_) => continue,
            other => {
                let r = result.get_or_insert(f64::NAN);
                step(r, truthy(Some(&other)));
            }
        }
    }
    Ok(result)
}

pub fn and(a: &[Value]) -> Value {
    match logic_fold(a, |r, t| {
        if r.is_nan() {
            *r = 1.0;
        }
        if !t {
            *r = 0.0;
        }
    }) {
        Err(v) => v,
        Ok(None) => e(VALUE),
        Ok(Some(r)) => Value::Bool(r == 1.0),
    }
}

pub fn or(a: &[Value]) -> Value {
    match logic_fold(a, |r, t| {
        if r.is_nan() {
            *r = 0.0;
        }
        if t {
            *r = 1.0;
        }
    }) {
        Err(v) => v,
        Ok(None) => e(VALUE),
        Ok(Some(r)) => Value::Bool(r == 1.0),
    }
}

pub fn xor(a: &[Value]) -> Value {
    match logic_fold(a, |r, t| {
        if r.is_nan() {
            *r = 0.0;
        }
        if t {
            *r += 1.0;
        }
    }) {
        Err(v) => v,
        Ok(None) => e(VALUE),
        Ok(Some(r)) => Value::Bool(js_int32(r.abs().floor()) & 1 == 1),
    }
}

pub fn not(a: &[Value]) -> Value {
    match arg(a, 0) {
        Some(Value::Str(_)) => e(VALUE),
        Some(Value::Err(_)) => a[0].clone(),
        v => Value::Bool(!truthy(v)),
    }
}

/// Wird von der Engine selbst behandelt; hier fuer Vollstaendigkeit.
pub fn if_fn(a: &[Value]) -> Value {
    let t = arg(a, 0);
    if is_err(t) {
        return t.unwrap().clone();
    }
    let mut yes = if a.len() >= 2 { a[1].clone() } else { Value::Bool(true) };
    if yes.is_null() {
        yes = n(0.0);
    }
    let mut no = if a.len() == 3 { a[2].clone() } else { Value::Bool(false) };
    if no.is_null() {
        no = n(0.0);
    }
    if truthy(t) { yes } else { no }
}

pub fn ifs(a: &[Value]) -> Value {
    let mut i = 0;
    while (i as f64) < a.len() as f64 / 2.0 {
        if truthy(arg(a, i * 2)) {
            return arg(a, i * 2 + 1).cloned().unwrap_or(Value::Null);
        }
        i += 1;
    }
    e(NA)
}

/// Wird von der Engine selbst behandelt.
pub fn iferror(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if iserr_v(v) {
        return arg(a, 1).cloned().unwrap_or(Value::Null);
    }
    v.cloned().unwrap_or(Value::Null)
}

/// Wird von der Engine selbst behandelt.
pub fn ifna(a: &[Value]) -> Value {
    arg(a, 0).cloned().unwrap_or(Value::Null)
}

pub fn switch(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(VALUE);
    }
    let target = arg(a, 0);
    let argc = a.len() - 1;
    let count = argc / 2;
    let has_default = argc % 2 != 0;
    for i in 0..count {
        if strict_eq(target, arg(a, i * 2 + 1)) {
            return arg(a, i * 2 + 2).cloned().unwrap_or(Value::Null);
        }
    }
    if has_default { a[a.len() - 1].clone() } else { e(NA) }
}

pub fn true_fn(_a: &[Value]) -> Value {
    Value::Bool(true)
}

pub fn false_fn(_a: &[Value]) -> Value {
    Value::Bool(false)
}
