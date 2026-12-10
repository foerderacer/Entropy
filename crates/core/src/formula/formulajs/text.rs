//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "text".
//! Zeichenpositionen wie in JavaScript in UTF-16-Einheiten.

use super::math::round_base;
use super::*;

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn from16(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

/// ToIntegerOrInfinity
fn to_int(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.trunc() }
}

/// `s.substring(a, b)` (b: None = Ende)
pub(crate) fn substring(s: &str, a: f64, b: Option<f64>) -> String {
    let v = u16s(s);
    let len = v.len() as f64;
    let a = to_int(a).clamp(0.0, len);
    let b = b.map(|b| to_int(b).clamp(0.0, len)).unwrap_or(len);
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    from16(&v[x as usize..y as usize])
}

/// `s.substr(start, length)`
fn substr(s: &str, start: f64, length: Option<f64>) -> String {
    let v = u16s(s);
    let size = v.len() as f64;
    let mut st = to_int(start);
    if st == f64::NEG_INFINITY {
        st = 0.0;
    } else if st < 0.0 {
        st = (size + st).max(0.0);
    } else {
        st = st.min(size);
    }
    let l = match length {
        None => size - st,
        Some(l) => to_int(l).clamp(0.0, size - st),
    };
    if l <= 0.0 {
        return String::new();
    }
    from16(&v[st as usize..(st + l) as usize])
}

/// `s.indexOf(search, pos)`
pub(crate) fn index_of(s: &str, search: &str, pos: f64) -> i64 {
    let v = u16s(s);
    let w = u16s(search);
    let start = to_int(pos).clamp(0.0, v.len() as f64) as usize;
    if w.is_empty() {
        return start as i64;
    }
    if w.len() > v.len() {
        return -1;
    }
    for i in start..=(v.len() - w.len()) {
        if v[i..i + w.len()] == w[..] {
            return i as i64;
        }
    }
    -1
}

fn str_len(s: &str) -> f64 {
    s.encode_utf16().count() as f64
}

pub fn char(a: &[Value]) -> Value {
    let x = match parse_number(arg(a, 0)) {
        Ok(x) => x,
        Err(v) => return v,
    };
    if x == 0.0 {
        return e(VALUE);
    }
    // String.fromCharCode: ToUint16
    let u = if x.is_finite() { x.trunc().rem_euclid(65536.0) as u16 } else { 0 };
    Value::Str(from16(&[u]))
}

pub fn clean(a: &[Value]) -> Value {
    let t = arg(a, 0);
    if is_err(t) {
        return t.unwrap().clone();
    }
    if !truthy(t) {
        return Value::Str(String::new());
    }
    match t {
        Some(Value::Str(s)) => Value::Str(s.chars().filter(|c| (*c as u32) > 0x1F).collect()),
        _ => e(VALUE),
    }
}

pub fn code(a: &[Value]) -> Value {
    let t = arg(a, 0);
    if is_err(t) {
        return t.unwrap().clone();
    }
    if !truthy(t) {
        return e(VALUE);
    }
    match t {
        Some(Value::Str(s)) => match s.encode_utf16().next() {
            Some(u) => n(u as f64),
            None => e(VALUE),
        },
        _ => e(VALUE),
    }
}

fn join(list: &[Value], sep: &str) -> String {
    list.iter().map(|v| if v.is_null() { String::new() } else { jstr(Some(v)) }).collect::<Vec<_>>().join(sep)
}

pub fn concatenate(a: &[Value]) -> Value {
    let args = flatten(a);
    if let Some(err) = any_error(&args) {
        return err;
    }
    let args: Vec<Value> = args
        .into_iter()
        .map(|v| match v {
            Value::Bool(true) => Value::Str("TRUE".into()),
            Value::Bool(false) => Value::Str("FALSE".into()),
            other => other,
        })
        .collect();
    Value::Str(join(&args, ""))
}

/// `n.toLocaleString('en-US', { min/max FractionDigits: d })` ohne Vorzeichen.
fn en_num(x: f64, d: usize) -> String {
    let fixed = jsnum::to_fixed(x.abs(), d);
    let (ip, fp) = match fixed.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (fixed.clone(), None),
    };
    let mut g = String::new();
    let len = ip.len();
    for (i, ch) in ip.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            g.push(',');
        }
        g.push(ch);
    }
    match fp {
        Some(f) => format!("{}.{}", g, f),
        None => g,
    }
}

pub fn dollar(a: &[Value]) -> Value {
    let x = match parse_number(arg(a, 0)) {
        Ok(x) if !x.is_nan() => x,
        _ => return e(VALUE),
    };
    let dec = or_undef(arg(a, 1), n(2.0));
    let rounded = match round_base(Some(&n(x)), Some(&dec), jsnum::math_round) {
        Value::Num(r) => r,
        _ => return e(VALUE),
    };
    let d = if js_ge(Some(&dec), Some(&n(0.0))) { to_number(Some(&dec)) } else { 0.0 };
    if !(0.0..=100.0).contains(&d.trunc()) || d.is_nan() {
        return e(VALUE);
    }
    let body = en_num(rounded, d.trunc() as usize);
    if rounded < 0.0 {
        // "-$1,234.00" → "$(" + "1,234.00" + ")"
        return Value::Str(format!("$({})", body));
    }
    let neg0 = rounded.is_sign_negative();
    Value::Str(format!("{}${}", if neg0 { "-" } else { "" }, body))
}

pub fn exact(a: &[Value]) -> Value {
    if a.len() != 2 {
        return e(NA);
    }
    if let Some(err) = any_error(a) {
        return err;
    }
    let (x, y) = (parse_string(arg(a, 0)).unwrap_or_default(), parse_string(arg(a, 1)).unwrap_or_default());
    Value::Bool(x == y)
}

/// Text fuer `indexOf`-Argumente: Fehler werden zu "Error: ..."
fn str_arg(v: Option<&Value>) -> Result<String, Value> {
    match v {
        Some(Value::Err(_)) => Ok(jstr(v)),
        _ => parse_string(v),
    }
}

pub fn find(a: &[Value]) -> Value {
    if a.len() < 2 {
        return e(NA);
    }
    let f = str_arg(arg(a, 0)).unwrap_or_default();
    if is_err(arg(a, 1)) {
        return e(VALUE);
    }
    let w = parse_string(arg(a, 1)).unwrap_or_default();
    let start = match arg(a, 2) {
        None => 0.0,
        Some(v) => sub_one(v),
    };
    let start = if arg(a, 2).is_none() { -1.0 } else { start };
    let i = index_of(&w, &f, start);
    if i == -1 { e(VALUE) } else { n((i + 1) as f64) }
}

/// `x - 1` mit JS-Umwandlung
fn sub_one(v: &Value) -> f64 {
    to_number(Some(v)) - 1.0
}

/// `FIXED` als Text oder Fehler (auch fuer TEXT).
pub(crate) fn fixed_str(number: Option<&Value>, decimals: Option<&Value>, no_commas: Option<&Value>) -> Result<String, Value> {
    let x = match parse_number(number) {
        Ok(x) if !x.is_nan() => x,
        _ => return Err(e(VALUE)),
    };
    let dec_v = or_undef(decimals, n(2.0));
    let d = match parse_number(Some(&dec_v)) {
        Ok(d) if !d.is_nan() => d,
        _ => return Err(e(VALUE)),
    };
    let s = if d < 0.0 {
        let factor = jsnum::math_pow(10.0, -d);
        jsnum::num_to_string(jsnum::math_round(x / factor) * factor)
    } else {
        let dt = d.trunc();
        if dt > 100.0 {
            return Err(e(VALUE));
        }
        jsnum::to_fixed(x, dt as usize)
    };
    if truthy(no_commas) {
        return Ok(s.replace(',', ""));
    }
    let mut parts: Vec<String> = s.split('.').map(str::to_string).collect();
    parts[0] = group_commas(&parts[0]);
    Ok(parts.join("."))
}

/// `replace(/\B(?=(\d{3})+$)/g, ',')`
fn group_commas(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    let mut out = String::new();
    for i in 0..c.len() {
        if i > 0 && word(c[i - 1]) == word(c[i]) {
            let rest = &c[i..];
            if !rest.is_empty() && rest.len() % 3 == 0 && rest.iter().all(|x| x.is_ascii_digit()) {
                out.push(',');
            }
        }
        out.push(c[i]);
    }
    out
}

pub fn fixed(a: &[Value]) -> Value {
    match fixed_str(arg(a, 0), arg(a, 1), arg(a, 2)) {
        Ok(s) => Value::Str(s),
        Err(v) => v,
    }
}

pub fn left(a: &[Value]) -> Value {
    if let Some(err) = any_error(&a[..a.len().min(2)]) {
        return err;
    }
    let t = parse_string(arg(a, 0)).unwrap_or_default();
    let nc = or_undef(arg(a, 1), n(1.0));
    let k = match parse_number(Some(&nc)) {
        Ok(k) => k,
        Err(_) => return e(VALUE),
    };
    Value::Str(substring(&t, 0.0, Some(k)))
}

pub fn len(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(ERROR);
    }
    match &a[0] {
        Value::Err(_) => a[0].clone(),
        Value::Arr(_) => e(VALUE),
        v => n(str_len(&parse_string(Some(v)).unwrap_or_default())),
    }
}

pub fn lower(a: &[Value]) -> Value {
    if a.len() != 1 {
        return e(VALUE);
    }
    match parse_string(arg(a, 0)) {
        Ok(s) => Value::Str(s.to_lowercase()),
        Err(v) => v,
    }
}

pub fn mid(a: &[Value]) -> Value {
    if let Some(err) = any_error(&a[..a.len().min(3)]) {
        return err;
    }
    let mut nums = Vec::new();
    for i in [1, 2] {
        match parse_number(arg(a, i)) {
            Ok(x) if x > 0.0 => nums.push(x),
            _ => return e(VALUE),
        }
    }
    let t = match arg(a, 0) {
        None | Some(Value::Null) => String::new(),
        Some(v) => jstr(Some(v)),
    };
    let begin = nums[0] - 1.0;
    Value::Str(substring(&t, begin, Some(begin + nums[1])))
}

pub fn numbervalue(a: &[Value]) -> Value {
    let t = match arg(a, 0) {
        None | Some(Value::Null) => Value::Str(String::new()),
        Some(v) => v.clone(),
    };
    let s = match t {
        Value::Num(_) => return t,
        Value::Str(s) => s,
        _ => return e(NA),
    };
    let dec = arg(a, 1).map(|v| jstr(Some(v))).unwrap_or_else(|| ".".into());
    let grp = arg(a, 2).map(|v| jstr(Some(v))).unwrap_or_else(|| ",".into());
    let s = s.replacen(&dec, ".", 1).replacen(&grp, "", 1);
    n(jsnum::str_to_number(&s))
}

pub fn proper(a: &[Value]) -> Value {
    let t = arg(a, 0);
    if is_err(t) {
        return t.unwrap().clone();
    }
    if matches!(t, Some(Value::Num(x)) if x.is_nan()) {
        return e(VALUE);
    }
    let s = parse_string(t).unwrap_or_default();
    let c: Vec<char> = s.chars().collect();
    let word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if word(c[i]) {
            let mut j = i + 1;
            while j < c.len() && !jsnum::is_js_space(c[j]) {
                j += 1;
            }
            out.extend(c[i].to_uppercase());
            let rest: String = c[i + 1..j].iter().collect();
            out.push_str(&rest.to_lowercase());
            i = j;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    Value::Str(out)
}

pub fn replace(a: &[Value]) -> Value {
    let (nc, l) = (parse_number(arg(a, 1)), parse_number(arg(a, 2)));
    let (Ok(nc), Ok(l), Some(Value::Str(old)), Some(Value::Str(new))) = (nc, l, arg(a, 0), arg(a, 3)) else { return e(VALUE) };
    Value::Str(format!("{}{}{}", substr(old, 0.0, Some(nc - 1.0)), new, substr(old, nc - 1.0 + l, None)))
}

pub fn rept(a: &[Value]) -> Value {
    if let Some(err) = any_error(&a[..a.len().min(2)]) {
        return err;
    }
    let t = parse_string(arg(a, 0)).unwrap_or_default();
    let k = match parse_number(arg(a, 1)) {
        Ok(k) => k,
        Err(v) => return v,
    };
    let len = k + 1.0;
    if !(len >= 0.0 && len.fract() == 0.0 && len < 4294967296.0) {
        return e(VALUE);
    }
    Value::Str(t.repeat((len as usize).saturating_sub(1)))
}

pub fn right(a: &[Value]) -> Value {
    if let Some(err) = any_error(&a[..a.len().min(2)]) {
        return err;
    }
    let t = parse_string(arg(a, 0)).unwrap_or_default();
    let nc = or_undef(arg(a, 1), n(1.0));
    let k = match parse_number(Some(&nc)) {
        Ok(k) => k,
        Err(v) => return v,
    };
    Value::Str(substring(&t, str_len(&t) - k, None))
}

pub fn search(a: &[Value]) -> Value {
    let (Some(Value::Str(f)), Some(Value::Str(w))) = (arg(a, 0), arg(a, 1)) else { return e(VALUE) };
    let start = match arg(a, 2) {
        None => -1.0,
        Some(v) => sub_one(v),
    };
    let found = index_of(&w.to_lowercase(), &f.to_lowercase(), start) + 1;
    if found == 0 { e(VALUE) } else { n(found as f64) }
}

pub fn substitute(a: &[Value]) -> Value {
    if a.len() < 3 {
        return e(NA);
    }
    let text = arg(a, 0);
    if !truthy(text) || !truthy(arg(a, 1)) {
        return text.cloned().unwrap_or(Value::Null);
    }
    let Some(Value::Str(t)) = text else { return e(VALUE) };
    let old = jstr(arg(a, 1));
    let new_s = match arg(a, 2) {
        None => ",".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(v) => jstr(Some(v)),
    };
    match arg(a, 3) {
        None => Value::Str(t.split(old.as_str()).collect::<Vec<_>>().join(&new_s)),
        Some(inst) => {
            let k = to_number(Some(inst)).floor();
            if k.is_nan() || k <= 0.0 {
                return e(VALUE);
            }
            let new_s = jstr(arg(a, 2));
            let mut index: i64 = 0;
            let mut i = 0.0;
            while index > -1 && index_of(t, &old, index as f64) > -1 {
                index = index_of(t, &old, (index + 1) as f64);
                i += 1.0;
                if index > -1 && i == k {
                    return Value::Str(format!("{}{}{}", substring(t, 0.0, Some(index as f64)), new_s, substring(t, index as f64 + str_len(&old), None)));
                }
            }
            Value::Str(t.clone())
        }
    }
}

pub fn t(a: &[Value]) -> Value {
    match arg(a, 0) {
        Some(Value::Err(_)) => a[0].clone(),
        Some(Value::Str(s)) => Value::Str(s.clone()),
        _ => Value::Str(String::new()),
    }
}

pub fn text(a: &[Value]) -> Value {
    let v = arg(a, 0);
    let f = arg(a, 1);
    if v.is_none() || is_err(v) || is_err(f) {
        return e(NA);
    }
    let fmt = match f {
        None | Some(Value::Null) => return Value::Str(String::new()),
        Some(Value::Num(x)) => return Value::Str(jsnum::num_to_string(*x)),
        Some(Value::Str(s)) => s.clone(),
        _ => return e(VALUE),
    };
    let currency = if fmt.starts_with('$') { "$" } else { "" };
    let is_percent = fmt.ends_with('%');
    let fmt = fmt.replace('%', "").replace('$', "");
    let dp = if fmt.contains('.') {
        let after = fmt.split('.').nth(1).unwrap_or("");
        let zeros = after.matches('0').count();
        if zeros == 0 {
            return e(VALUE);
        }
        zeros
    } else {
        0
    };
    let no_commas = !fmt.contains(',');
    let mut val = v.unwrap().clone();
    if is_percent {
        val = n(to_number(Some(&val)) * 100.0);
    }
    let s = match fixed_str(Some(&val), Some(&n(dp as f64)), Some(&Value::Bool(no_commas))) {
        Ok(s) => s,
        Err(_) => return e(VALUE),
    };
    let mut s = if let Some(rest) = s.strip_prefix('-') { format!("-{}{}", currency, rest) } else { format!("{}{}", currency, s) };
    if is_percent {
        s.push('%');
    }
    Value::Str(s)
}

pub fn textjoin(a: &[Value]) -> Value {
    let ignore = match arg(a, 1) {
        Some(Value::Bool(b)) => *b,
        other => match parse_bool(other) {
            Ok(b) => b,
            Err(_) => true, // Fehlerobjekt ist truthy
        },
    };
    if a.len() < 3 {
        return e(NA);
    }
    let delim = match arg(a, 0) {
        None | Some(Value::Null) => Value::Str(String::new()),
        Some(v) => v.clone(),
    };
    let flat = flatten(&a[2..]);
    let items: Vec<Value> = if ignore { flat.into_iter().filter(|v| truthy(Some(v))).collect() } else { flat };
    if let Value::Arr(_) = delim {
        let d = flatten(std::slice::from_ref(&delim));
        let mut out = Vec::new();
        let mut k = 0;
        for (i, it) in items.iter().enumerate() {
            out.push(it.clone());
            if i + 1 < items.len() {
                out.push(d.get(k).cloned().unwrap_or(Value::Null));
                k += 1;
                if k == d.len() {
                    k = 0;
                }
            }
        }
        return Value::Str(join(&out, ""));
    }
    Value::Str(join(&items, &jstr(Some(&delim))))
}

pub fn trim(a: &[Value]) -> Value {
    match parse_string(arg(a, 0)) {
        Ok(s) => {
            let mut out = String::new();
            let mut sp = false;
            for c in s.chars() {
                if jsnum::is_js_space(c) {
                    if !sp {
                        out.push(' ');
                    }
                    sp = true;
                } else {
                    out.push(c);
                    sp = false;
                }
            }
            Value::Str(jsnum::js_trim(&out).to_string())
        }
        Err(v) => v,
    }
}

pub fn upper(a: &[Value]) -> Value {
    match parse_string(arg(a, 0)) {
        Ok(s) => Value::Str(s.to_uppercase()),
        Err(v) => v,
    }
}

pub fn value(a: &[Value]) -> Value {
    let t = arg(a, 0);
    if is_err(t) {
        return t.unwrap().clone();
    }
    let s = match t {
        Some(Value::Num(_)) => return t.unwrap().clone(),
        None | Some(Value::Null) => String::new(),
        Some(Value::Str(s)) => s.clone(),
        _ => return e(VALUE),
    };
    let is_percent = s.ends_with('%') || s.starts_with('%');
    let c: Vec<char> = s.chars().collect();
    let lead = c.iter().take(3).take_while(|ch| !ch.is_ascii_digit() && **ch != '-').count();
    let c = &c[lead..];
    let trail = c.iter().rev().take_while(|ch| !ch.is_ascii_digit()).count().min(3);
    let c = &c[..c.len() - trail];
    let s: String = c.iter().filter(|ch| **ch != ' ' && **ch != ',').collect();
    if s.is_empty() {
        return n(0.0);
    }
    let mut out = jsnum::str_to_number(&s);
    if out.is_nan() {
        return e(VALUE);
    }
    if out == 0.0 {
        out = 0.0;
    }
    if is_percent {
        out *= 0.01;
    }
    n(out)
}
