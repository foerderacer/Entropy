//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "lookup-reference".

use super::*;

fn rows_of(v: &Value) -> Option<&Vec<Value>> {
    if let Value::Arr(a) = v { Some(a) } else { None }
}

/// Eigenschaftszugriff `arr[k]` mit Zahl k (nur ganzzahlige Indizes treffen).
fn idx<'a>(arr: &'a [Value], k: f64) -> Option<&'a Value> {
    if k >= 0.0 && k.fract() == 0.0 && (k as usize) < arr.len() { arr.get(k as usize) } else { None }
}

fn len_of(v: &Value) -> f64 {
    match v {
        Value::Arr(a) => a.len() as f64,
        Value::Str(s) => s.encode_utf16().count() as f64,
        _ => f64::NAN,
    }
}

/// `getMatrixSize`
fn matrix_size(a: &[Value]) -> (usize, f64) {
    let cols = a.iter().fold(0f64, |m, r| {
        let l = len_of(r);
        if l.is_nan() || m.is_nan() { f64::NAN } else { m.max(l) }
    });
    (a.len(), cols)
}

fn cell(a: &[Value], r: usize, c: usize) -> Option<&Value> {
    a.get(r).and_then(|row| if let Value::Arr(x) = row { x.get(c) } else { None })
}

/// `x ?? d`
fn nn(v: Option<&Value>, d: Value) -> Value {
    match v {
        None | Some(Value::Null) => d,
        Some(x) => x.clone(),
    }
}

pub fn choose(a: &[Value]) -> Value {
    if a.len() < 2 {
        return na_v();
    }
    let index = &a[0];
    if js_lt(Some(index), Some(&n(1.0))) || js_gt(Some(index), Some(&n(254.0))) {
        return e(VALUE);
    }
    // index + 1 (Text wird verkettet)
    let plus = match index {
        Value::Str(s) => jsnum::str_to_number(&format!("{}1", s)),
        Value::Arr(_) | Value::Err(_) => jsnum::str_to_number(&format!("{}1", jstr(Some(index)))),
        other => to_number(Some(other)) + 1.0,
    };
    if (a.len() as f64) < plus {
        return e(VALUE);
    }
    // arguments[index]: Schluessel ist String(index)
    let k = jstr(Some(index));
    match k.parse::<usize>() {
        Ok(i) if i.to_string() == k => a.get(i).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn na_v() -> Value {
    e(NA)
}

fn col_nums(args: &[Value]) -> Vec<Value> {
    if args.is_empty() { vec![Value::Null] } else { flatten(args) }
}

pub fn choosecols(a: &[Value]) -> Value {
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let cols = col_nums(&a[1..]);
    let (rows, csize) = matrix_size(array);
    let bad = cols.iter().any(|c| {
        if c.is_null() {
            return true;
        }
        let x = to_number(Some(c)).abs();
        !(0.0 < x && x <= csize)
    });
    if bad {
        return e(VALUE);
    }
    let target: Vec<f64> = cols
        .iter()
        .map(|c| {
            let x = to_number(Some(c));
            if x < 0.0 { x + csize + 1.0 } else { x }
        })
        .collect();
    let mut out = Vec::new();
    for r in 0..rows {
        let row = rows_of(&array[r]).map(|v| v.as_slice()).unwrap_or(&[]);
        out.push(Value::Arr(target.iter().map(|t| nn(idx(row, t - 1.0), n(0.0))).collect()));
    }
    Value::Arr(out)
}

pub fn chooserows(a: &[Value]) -> Value {
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let rows = col_nums(&a[1..]);
    let len = array.len() as f64;
    let bad = rows.iter().any(|r| {
        if r.is_null() {
            return true;
        }
        let x = to_number(Some(r)).abs();
        !(0.0 < x && x <= len)
    });
    if bad {
        return e(VALUE);
    }
    let mut out = Vec::new();
    for r in rows {
        let x = to_number(Some(&r));
        let t = if x < 0.0 { x + len + 1.0 } else { x } - 1.0;
        let Some(Value::Arr(row)) = idx(array, t) else { return e(VALUE) };
        out.push(Value::Arr(row.iter().map(|v| if v.is_null() { n(0.0) } else { v.clone() }).collect()));
    }
    Value::Arr(out)
}

pub fn column(a: &[Value]) -> Value {
    if a.len() != 2 {
        return na_v();
    }
    if js_lt(Some(&a[1]), Some(&n(0.0))) {
        return e(NUM);
    }
    let (Value::Arr(r), Value::Num(i)) = (&a[0], &a[1]) else { return e(VALUE) };
    if r.is_empty() {
        return Value::Null;
    }
    // jStat.col: [[arr[i][index]] ...]
    Value::Arr(
        r.iter()
            .map(|row| {
                let v = match row {
                    Value::Arr(x) => idx(x, *i).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                Value::Arr(vec![v])
            })
            .collect(),
    )
}

pub fn columns(a: &[Value]) -> Value {
    if a.len() != 1 {
        return na_v();
    }
    let Value::Arr(r) = &a[0] else { return e(VALUE) };
    if r.is_empty() {
        return n(0.0);
    }
    match &r[0] {
        Value::Arr(x) => n(x.len() as f64),
        Value::Str(s) => n(s.encode_utf16().count() as f64),
        _ => Value::Null,
    }
}

pub fn row(a: &[Value]) -> Value {
    if a.len() != 2 {
        return na_v();
    }
    if js_lt(Some(&a[1]), Some(&n(0.0))) {
        return e(NUM);
    }
    let (Value::Arr(r), Value::Num(i)) = (&a[0], &a[1]) else { return e(VALUE) };
    if r.is_empty() {
        return Value::Null;
    }
    idx(r, *i).cloned().unwrap_or(Value::Null)
}

pub fn rows(a: &[Value]) -> Value {
    if a.len() != 1 {
        return na_v();
    }
    let Value::Arr(r) = &a[0] else { return e(VALUE) };
    n(r.len() as f64)
}

pub fn drop(a: &[Value]) -> Value {
    if let Some(err) = any_error(a) {
        return err;
    }
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let (rsize, csize) = matrix_size(array);
    let (mut r0, mut r1) = (0f64, rsize as f64);
    if let Some(Value::Num(rows)) = arg(a, 1) {
        if rows.abs() > rsize as f64 {
            return e(CALC);
        }
        if *rows > 0.0 {
            r0 = *rows;
        } else if *rows < 0.0 {
            r1 += rows;
        }
    }
    let (mut c0, mut c1) = (0f64, csize);
    if let Some(Value::Num(cols)) = arg(a, 2) {
        if cols.abs() > csize {
            return e(CALC);
        }
        if *cols > 0.0 {
            c0 = *cols;
        } else if *cols < 0.0 {
            c1 += cols;
        }
    }
    let mut out = Vec::new();
    let mut r = r0;
    while r < r1 {
        let Some(Value::Arr(row)) = idx(array, r) else { return e(VALUE) };
        let len = row.len() as f64;
        let s = c0.trunc().clamp(0.0, len) as usize;
        let t = (if c1 < 0.0 { (len + c1.trunc()).max(0.0) } else { c1.trunc().min(len) }) as usize;
        let slice: Vec<Value> = if s < t { row[s..t].iter().map(|v| nn(Some(v), n(0.0))).collect() } else { vec![] };
        out.push(Value::Arr(slice));
        r += 1.0;
    }
    Value::Arr(out)
}

pub fn take(a: &[Value]) -> Value {
    if let Some(err) = any_error(a) {
        return err;
    }
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let (rsize, csize) = matrix_size(array);
    let rsize = rsize as f64;
    let (mut r0, mut r1) = (0f64, rsize - 1.0);
    if let Some(Value::Num(rows)) = arg(a, 1) {
        if *rows == 0.0 {
            return e(CALC);
        }
        if rows.abs() <= rsize {
            if *rows < 0.0 {
                r0 = rsize + rows;
            } else {
                r1 = rows - 1.0;
            }
        }
    }
    let (mut c0, mut c1) = (0f64, csize - 1.0);
    if let Some(Value::Num(cols)) = arg(a, 2) {
        if *cols == 0.0 {
            return e(CALC);
        }
        if cols.abs() <= csize {
            if *cols < 0.0 {
                c0 = csize + cols;
            } else {
                c1 = cols - 1.0;
            }
        }
    }
    let nr = r1 - r0 + 1.0;
    let nc = c1 - c0 + 1.0;
    if nr <= 0.0 || nc <= 0.0 {
        return e(VALUE);
    }
    let mut out = Vec::new();
    let mut r = r0;
    while r <= r1 {
        let mut row = Vec::new();
        let mut c = c0;
        while c <= c1 {
            let v = idx(array, r).and_then(|x| if let Value::Arr(x) = x { idx(x, c) } else { None });
            row.push(nn(v, n(0.0)));
            c += 1.0;
        }
        out.push(Value::Arr(row));
        r += 1.0;
    }
    Value::Arr(out)
}

pub fn expand(a: &[Value]) -> Value {
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let (rs, cs) = matrix_size(array);
    let rows = match arg(a, 1) {
        None | Some(Value::Null) => n(rs as f64),
        Some(v) => v.clone(),
    };
    let cols = match arg(a, 2) {
        None | Some(Value::Null) => n(cs),
        Some(v) => v.clone(),
    };
    if js_lt(Some(&rows), Some(&n(rs as f64))) || js_lt(Some(&cols), Some(&n(cs))) {
        return e(VALUE);
    }
    let (r, c) = (to_number(Some(&rows)), to_number(Some(&cols)));
    if !(r > 0.0 && c > 0.0) {
        return e(VALUE);
    }
    let pad = match arg(a, 3) {
        None | Some(Value::Null) => e(NA),
        Some(v) => v.clone(),
    };
    let mut out = Vec::new();
    for i in 0..r as usize {
        let mut row = Vec::new();
        for j in 0..c as usize {
            let v = cell(array, i, j);
            row.push(match v {
                Some(x) if !x.is_null() => x.clone(),
                _ => {
                    if i < rs && (j as f64) < cs {
                        n(0.0)
                    } else {
                        pad.clone()
                    }
                }
            });
        }
        out.push(Value::Arr(row));
    }
    Value::Arr(out)
}

/// `transpose(matrix)` (Hilfsfunktion): `matrix[0].map((col, i) => matrix.map(row => row[i]))`
fn transpose_m(m: &[Value]) -> Result<Vec<Value>, Value> {
    let Some(Value::Arr(first)) = m.first() else { return Err(e(VALUE)) };
    Ok((0..first.len())
        .map(|i| Value::Arr(m.iter().map(|row| if let Value::Arr(r) = row { r.get(i).cloned().unwrap_or(Value::Null) } else { Value::Null }).collect()))
        .collect())
}

pub fn hlookup(a: &[Value]) -> Value {
    let t = match arg(a, 1) {
        Some(Value::Arr(m)) => match transpose_m(m) {
            Ok(x) => Value::Arr(x),
            Err(v) => return v,
        },
        v if !truthy(v) => e(VALUE),
        _ => return e(VALUE),
    };
    let mut args = a.to_vec();
    if args.len() > 1 {
        args[1] = t;
    }
    vlookup(&args)
}

pub fn vlookup(a: &[Value]) -> Value {
    let table = arg(a, 1);
    let col = arg(a, 2);
    if !truthy(table) || !truthy(col) {
        return na_v();
    }
    let range_lookup = !matches!(arg(a, 3), Some(Value::Num(x)) if *x == 0.0) && !matches!(arg(a, 3), Some(Value::Bool(false)));
    let lv = arg(a, 0);
    let is_num = matches!(lv, Some(Value::Num(_)));
    let lower_lv = match lv {
        Some(Value::Str(s)) => Some(Value::Str(s.to_lowercase())),
        other => other.cloned(),
    };
    let Some(Value::Arr(rows)) = table else { return na_v() };
    let mut result = na_v();
    let mut exact_only = false;
    let pick = |row: &Value| -> Value {
        let len = len_of(row);
        if js_lt(col, Some(&n(len + 1.0))) {
            match row {
                Value::Arr(r) => idx(r, to_number(col) - 1.0).cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            }
        } else {
            e(REF)
        }
    };
    for row in rows {
        let first = match row {
            Value::Arr(r) => r.first().cloned(),
            _ => None,
        };
        let rv = match &first {
            Some(Value::Str(s)) => Some(Value::Str(s.to_lowercase())),
            other => other.clone(),
        };
        if strict_eq(rv.as_ref(), lower_lv.as_ref()) {
            result = pick(row);
            break;
        } else if !exact_only
            && ((is_num && range_lookup && js_le(rv.as_ref(), lv))
                || (range_lookup && matches!(&rv, Some(Value::Str(s)) if jsnum::locale_compare(s, &jstr(lv)) == std::cmp::Ordering::Less)))
        {
            result = pick(row);
        }
        if is_num && js_gt(rv.as_ref(), lv) {
            exact_only = true;
        }
    }
    result
}

pub fn index(a: &[Value]) -> Value {
    if let Some(err) = any_error(&a[..a.len().min(3)]) {
        return err;
    }
    let Some(Value::Arr(array)) = arg(a, 0) else { return e(VALUE) };
    let one_dim = !array.is_empty() && !matches!(array[0], Value::Arr(_));
    let (row, col);
    if one_dim && !truthy(arg(a, 2)) {
        col = arg(a, 1).cloned().unwrap_or(Value::Null);
        row = n(1.0);
    } else {
        col = or_falsy(arg(a, 2), n(1.0));
        row = or_falsy(arg(a, 1), n(1.0));
    }
    if js_lt(Some(&col), Some(&n(0.0))) || js_lt(Some(&row), Some(&n(0.0))) {
        return e(VALUE);
    }
    let len = n(array.len() as f64);
    if one_dim && strict_eq(Some(&row), Some(&n(1.0))) && js_le(Some(&col), Some(&len)) {
        return idx(array, to_number(Some(&col)) - 1.0).cloned().unwrap_or(Value::Null);
    }
    if js_le(Some(&row), Some(&len)) {
        let Some(r) = idx(array, to_number(Some(&row)) - 1.0) else { return e(VALUE) };
        if js_le(Some(&col), Some(&n(len_of(r)))) {
            return match r {
                Value::Arr(x) => idx(x, to_number(Some(&col)) - 1.0).cloned().unwrap_or(Value::Null),
                _ => Value::Null,
            };
        }
    }
    e(REF)
}

pub fn lookup(a: &[Value]) -> Value {
    let lv = arg(a, 0);
    let array = flatten1(arg(a, 1));
    let result = if truthy(arg(a, 2)) { flatten1(arg(a, 2)) } else { array.clone() };
    let is_num = matches!(lv, Some(Value::Num(_)));
    let mut out = na_v();
    for i in 0..array.len() {
        let ai = Some(&array[i]);
        if strict_eq(ai, lv) {
            return result.get(i).cloned().unwrap_or(Value::Null);
        } else if (is_num && js_le(ai, lv)) || matches!(ai, Some(Value::Str(s)) if jsnum::locale_compare(s, &jstr(lv)) == std::cmp::Ordering::Less) {
            out = result.get(i).cloned().unwrap_or(Value::Null);
        } else if is_num && js_gt(ai, lv) {
            return out;
        }
    }
    out
}

fn wildcard_regex(lv: &str) -> Option<regex::Regex> {
    let s = lv
        .to_lowercase()
        .replace('?', ".")
        .replace('*', ".*")
        .replace('~', "\\")
        .replace('+', "\\+")
        .replace('(', "\\(")
        .replace(')', "\\)")
        .replace('[', "\\[")
        .replace(']', "\\]");
    regex::Regex::new(&format!("^{}$", s)).ok()
}

pub fn match_fn(a: &[Value]) -> Value {
    let lv = arg(a, 0);
    let is_zero = matches!(lv, Some(Value::Num(x)) if *x == 0.0);
    if (!truthy(lv) && !is_zero) || !truthy(arg(a, 1)) {
        return na_v();
    }
    let mt = if a.len() == 2 { n(1.0) } else { arg(a, 2).cloned().unwrap_or(Value::Null) };
    let arr = flatten1(arg(a, 1));
    let t = match mt {
        Value::Num(x) if x == -1.0 || x == 0.0 || x == 1.0 => x as i32,
        _ => return na_v(),
    };
    let mut index: Option<usize> = None;
    let mut index_value: Option<Value> = None;
    for (i, item) in arr.iter().enumerate() {
        let it = Some(item);
        match t {
            1 => {
                if strict_eq(it, lv) {
                    return n((i + 1) as f64);
                } else if js_lt(it, lv) {
                    if !truthy(index_value.as_ref()) || js_gt(it, index_value.as_ref()) {
                        index = Some(i + 1);
                        index_value = Some(item.clone());
                    }
                }
            }
            0 => {
                if let (Some(Value::Str(l)), Value::Str(s)) = (lv, item) {
                    match wildcard_regex(l) {
                        Some(re) => {
                            if re.is_match(&s.to_lowercase()) {
                                return n((i + 1) as f64);
                            }
                        }
                        None => return e(VALUE),
                    }
                } else if strict_eq(it, lv) {
                    return n((i + 1) as f64);
                }
            }
            _ => {
                if strict_eq(it, lv) {
                    return n((i + 1) as f64);
                } else if js_gt(it, lv) {
                    if !truthy(index_value.as_ref()) || js_lt(it, index_value.as_ref()) {
                        index = Some(i + 1);
                        index_value = Some(item.clone());
                    }
                }
            }
        }
    }
    match index {
        Some(i) => n(i as f64),
        None => na_v(),
    }
}

/// `fillMatrix`: falsy Werte → 0, Zeilen auffuellen.
fn fill_matrix(m: &[Value]) -> Vec<Vec<Value>> {
    let rows: Vec<Vec<Value>> = if m.is_empty() || !m.iter().all(|r| matches!(r, Value::Arr(_))) {
        vec![m.to_vec()]
    } else {
        m.iter().map(|r| if let Value::Arr(x) = r { x.clone() } else { vec![] }).collect()
    };
    let rows: Vec<Vec<Value>> = rows.into_iter().map(|r| r.into_iter().map(|v| if truthy(Some(&v)) { v } else { n(0.0) }).collect()).collect();
    let mut longest = 0;
    for (i, r) in rows.iter().enumerate() {
        if r.len() > rows[longest].len() {
            longest = i;
        }
    }
    let l = rows[longest].len();
    rows.into_iter()
        .map(|mut r| {
            r.resize(l.max(r.len()), n(0.0));
            r
        })
        .collect()
}

fn to_arr2(m: Vec<Vec<Value>>) -> Value {
    Value::Arr(m.into_iter().map(Value::Arr).collect())
}

fn transpose2(m: &[Vec<Value>]) -> Vec<Vec<Value>> {
    if m.is_empty() {
        return vec![];
    }
    (0..m[0].len()).map(|i| m.iter().map(|r| r.get(i).cloned().unwrap_or(Value::Null)).collect()).collect()
}

pub fn sort(a: &[Value]) -> Value {
    let Some(Value::Arr(array)) = arg(a, 0) else { return na_v() };
    if array.is_empty() {
        return n(0.0);
    }
    let si = match parse_number(Some(&or_undef(arg(a, 1), n(1.0)))) {
        Ok(x) => x,
        Err(_) => return e(VALUE),
    };
    if si == 0.0 || si.is_nan() || si < 1.0 {
        return e(VALUE);
    }
    let so = match parse_number(Some(&or_undef(arg(a, 2), n(1.0)))) {
        Ok(x) => x,
        Err(_) => return e(VALUE),
    };
    if so != 1.0 && so != -1.0 {
        return e(VALUE);
    }
    let by_col = match parse_bool(Some(&or_undef(arg(a, 3), Value::Bool(false)))) {
        Ok(b) => b,
        Err(_) => return e(NAME),
    };
    let matrix = fill_matrix(array);
    let mut result = if by_col { transpose2(&matrix) } else { matrix };
    if !(si >= 1.0 && si <= result[0].len() as f64) {
        return e(VALUE);
    }
    let k = si as usize - 1;
    let key = |r: &Vec<Value>| -> String { parse_string(r.get(k)).unwrap_or_default() };
    result.sort_by(|x, y| {
        let (a, b) = (key(x), key(y));
        // (a < b ? -1 : 1) bzw. (a > b ? -1 : 1); gleiche Schluessel behalten ihre Reihenfolge
        let o = a.encode_utf16().cmp(b.encode_utf16());
        if so == 1.0 { o } else { o.reverse() }
    });
    if by_col {
        to_arr2(transpose2(&result))
    } else {
        to_arr2(result)
    }
}

pub fn transpose_fn(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !truthy(v) {
        return na_v();
    }
    let Some(Value::Arr(m)) = v else { return e(VALUE) };
    to_arr2(transpose2(&fill_matrix(m)))
}

pub fn unique(a: &[Value]) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for v in a {
        if !out.iter().any(|x| strict_eq(Some(x), Some(v))) {
            out.push(v.clone());
        }
    }
    Value::Arr(out)
}

pub fn hstack(a: &[Value]) -> Value {
    let arrays: Vec<&[Value]> = match a.iter().map(|v| if let Value::Arr(x) = v { Some(x.as_slice()) } else { None }).collect::<Option<Vec<_>>>() {
        Some(x) if !x.is_empty() => x,
        _ => return e(VALUE),
    };
    let mut max_rows = 0;
    let mut cols_per = Vec::new();
    for arr in &arrays {
        let (r, c) = matrix_size(arr);
        max_rows = max_rows.max(r);
        cols_per.push(if c.is_nan() { 0 } else { c as usize });
    }
    let mut out: Vec<Vec<Value>> = vec![Vec::new(); max_rows];
    for (k, arr) in arrays.iter().enumerate() {
        for c in 0..cols_per[k] {
            for (r, row) in out.iter_mut().enumerate() {
                let v = cell(arr, r, c);
                row.push(match v {
                    Some(x) if !x.is_null() => x.clone(),
                    _ => {
                        if r < arr.len() {
                            n(0.0)
                        } else {
                            na_v()
                        }
                    }
                });
            }
        }
    }
    to_arr2(out)
}

pub fn vstack(a: &[Value]) -> Value {
    let arrays: Vec<&[Value]> = match a.iter().map(|v| if let Value::Arr(x) = v { Some(x.as_slice()) } else { None }).collect::<Option<Vec<_>>>() {
        Some(x) if !x.is_empty() => x,
        _ => return e(VALUE),
    };
    let mut max_cols = 0usize;
    for arr in &arrays {
        let (_, c) = matrix_size(arr);
        max_cols = max_cols.max(if c.is_nan() { 0 } else { c as usize });
    }
    let mut out = Vec::new();
    for arr in arrays {
        for (r, row) in arr.iter().enumerate() {
            let len = len_of(row);
            let mut nr = Vec::new();
            for c in 0..max_cols {
                nr.push(match cell(arr, r, c) {
                    Some(x) if !x.is_null() => x.clone(),
                    _ => {
                        if (c as f64) < len {
                            n(0.0)
                        } else {
                            na_v()
                        }
                    }
                });
            }
            out.push(nr);
        }
    }
    to_arr2(out)
}
