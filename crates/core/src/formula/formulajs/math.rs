//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "math-trig".

use super::stats;
use super::*;
use std::f64::consts::PI;

fn num1(a: &[Value], f: impl Fn(f64) -> Value) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(x) => f(x),
        Err(v) => v,
    }
}

fn nan_num(r: f64) -> Value {
    if r.is_nan() { e(NUM) } else { n(r) }
}

pub fn abs(a: &[Value]) -> Value {
    num1(a, |x| n(x.abs()))
}
pub fn acos(a: &[Value]) -> Value {
    num1(a, |x| nan_num(x.acos()))
}
pub fn acosh(a: &[Value]) -> Value {
    num1(a, |x| nan_num((x + (x * x - 1.0).sqrt()).ln()))
}
pub fn acot(a: &[Value]) -> Value {
    num1(a, |x| n((1.0 / x).atan()))
}
pub fn acoth(a: &[Value]) -> Value {
    num1(a, |x| nan_num(0.5 * ((x + 1.0) / (x - 1.0)).ln()))
}

pub fn aggregate(a: &[Value]) -> Value {
    let f = match parse_number(arg(a, 0)) {
        Ok(x) => x,
        Err(_) => return e(VALUE),
    };
    let r1: Vec<Value> = arg(a, 2).cloned().into_iter().collect();
    let r12: Vec<Value> = vec![arg(a, 2).cloned().unwrap_or(Value::Null), arg(a, 3).cloned().unwrap_or(Value::Null)];
    let r12 = if arg(a, 3).is_none() { vec![r12[0].clone()] } else { r12 };
    match f as i64 {
        _ if f.fract() != 0.0 => Value::Null,
        1 => stats::average(&r1),
        2 => stats::count(&r1),
        3 => stats::counta(&r1),
        4 => stats::max(&r1),
        5 => stats::min(&r1),
        6 => product(&r1),
        7 => stats::stdev_s(&r1),
        8 => stats::stdev_p(&r1),
        9 => sum(&r1),
        10 => stats::var_s(&r1),
        11 => stats::var_p(&r1),
        12 => stats::median(&r1),
        13 => stats::mode_sngl(&r1),
        14 => stats::large(&r12),
        15 => stats::small(&r12),
        16 => stats::percentile_inc(&r12),
        17 => stats::quartile_inc(&r12),
        18 => stats::percentile_exc(&r12),
        19 => stats::quartile_exc(&r12),
        _ => Value::Null,
    }
}

pub fn arabic(a: &[Value]) -> Value {
    let t = match arg(a, 0) {
        None | Some(Value::Null) => return n(0.0),
        Some(Value::Err(_)) => return a[0].clone(),
        Some(v) => jstr(Some(v)),
    };
    let re = regex::Regex::new(r"^M*(?:D?C{0,3}|C[MD])(?:L?X{0,3}|X[CL])(?:V?I{0,3}|I[XV])$").unwrap();
    if !re.is_match(&t) {
        return e(VALUE);
    }
    let tok = regex::Regex::new(r"[MDLV]|C[MD]?|X[CL]?|I[XV]?").unwrap();
    let mut r = 0.0;
    for m in tok.find_iter(&t) {
        r += match m.as_str() {
            "M" => 1000.0,
            "CM" => 900.0,
            "D" => 500.0,
            "CD" => 400.0,
            "C" => 100.0,
            "XC" => 90.0,
            "L" => 50.0,
            "XL" => 40.0,
            "X" => 10.0,
            "IX" => 9.0,
            "V" => 5.0,
            "IV" => 4.0,
            "I" => 1.0,
            _ => 0.0,
        };
    }
    n(r)
}

pub fn asin(a: &[Value]) -> Value {
    num1(a, |x| nan_num(x.asin()))
}
pub fn asinh(a: &[Value]) -> Value {
    num1(a, |x| n((x + (x * x + 1.0).sqrt()).ln()))
}
pub fn atan(a: &[Value]) -> Value {
    num1(a, |x| n(x.atan()))
}
pub fn atan2(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => n(v[0].atan2(v[1])),
        Err(x) => x,
    }
}
pub fn atanh(a: &[Value]) -> Value {
    num1(a, |x| nan_num(((1.0 + x) / (1.0 - x)).ln() / 2.0))
}

/// `Number.prototype.toString(radix)`
fn to_radix(x: f64, radix: u32) -> Option<String> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    if x.is_nan() {
        return Some("NaN".into());
    }
    if x.is_infinite() {
        return Some(if x > 0.0 { "Infinity".into() } else { "-Infinity".into() });
    }
    if radix == 10 {
        return Some(jsnum::num_to_string(x));
    }
    let neg = x < 0.0;
    let mut ip = x.abs().trunc();
    let mut fp = x.abs() - ip;
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = Vec::new();
    if ip == 0.0 {
        s.push(b'0');
    }
    while ip >= 1.0 {
        let d = (ip % radix as f64) as usize;
        s.push(digits[d]);
        ip = ((ip - d as f64) / radix as f64).trunc();
    }
    s.reverse();
    let mut out = String::from_utf8(s).unwrap();
    if fp > 0.0 {
        out.push('.');
        let mut k = 0;
        while fp > 0.0 && k < 52 {
            fp *= radix as f64;
            let d = fp.trunc() as usize;
            out.push(digits[d] as char);
            fp -= d as f64;
            k += 1;
        }
    }
    Some(if neg { format!("-{}", out) } else { out })
}

pub fn base(a: &[Value]) -> Value {
    let v = match nums_or_first(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[1] == 0.0 {
        return e(NUM);
    }
    let r = to_radix(v[0], v[1].trunc() as u32);
    let Some(r) = r else { return e(VALUE) };
    let pad = (v[2] + 1.0 - r.encode_utf16().count() as f64).max(0.0);
    if !(pad.fract() == 0.0 && pad < 4294967296.0) {
        return e(VALUE);
    }
    Value::Str("0".repeat((pad as usize).saturating_sub(1)) + &r)
}

pub fn ceiling(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            let (x, s) = (v[0], v[1]);
            if s == 0.0 {
                return n(0.0);
            }
            if x > 0.0 && s < 0.0 {
                return e(NUM);
            }
            n((x / s).ceil() * s)
        }
        Err(x) => x,
    }
}

pub(crate) fn ceiling_math_v(number: Option<&Value>, significance: Option<&Value>, mode: Option<&Value>) -> Value {
    let sig = match significance {
        None => n(if js_gt(number, Some(&n(0.0))) { 1.0 } else { -1.0 }),
        Some(v) => v.clone(),
    };
    let mode = or_undef(mode, n(0.0));
    let (x, s, m) = match (parse_number(number), parse_number(Some(&sig)), parse_number(Some(&mode))) {
        (Ok(x), Ok(s), Ok(m)) => (x, s, m),
        (Err(v), _, _) | (_, Err(v), _) | (_, _, Err(v)) => return v,
    };
    if s == 0.0 {
        return n(0.0);
    }
    let s = s.abs();
    if m == 0.0 {
        n((x / s).ceil() * s)
    } else if x > 0.0 {
        n((x / s).ceil() * s)
    } else {
        n((x / s).floor() * s)
    }
}

pub fn ceiling_math(a: &[Value]) -> Value {
    ceiling_math_v(arg(a, 0), arg(a, 1), arg(a, 2))
}
pub fn ceiling_precise(a: &[Value]) -> Value {
    ceiling_math_v(arg(a, 0), arg(a, 1), None)
}

pub(crate) fn fact_f(x: f64) -> f64 {
    let n = x.floor();
    if n == 0.0 || n == 1.0 {
        return 1.0;
    }
    // Rekursion FACT(n - 1) * n; fuer negative/NaN wie im Original (Rekursion bricht ab → RangeError)
    if n < 0.0 || n.is_nan() {
        return f64::NAN;
    }
    let mut r = 1.0;
    let mut k = 2.0;
    while k <= n {
        r *= k;
        k += 1.0;
    }
    r
}

pub(crate) fn combin_f(a: f64, b: f64) -> f64 {
    fact_f(a) / (fact_f(b) * fact_f(a - b))
}

pub fn combin(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            if v[0] < v[1] {
                return e(NUM);
            }
            fact_or_err(combin_f(v[0], v[1]))
        }
        Err(x) => x,
    }
}

/// NaN aus FACT mit negativer Zahl: im Original Stapelueberlauf (RangeError → #VALUE!)
fn fact_or_err(x: f64) -> Value {
    if x.is_nan() { e(VALUE) } else { n(x) }
}

pub fn combina(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            if v[0] < v[1] {
                return e(NUM);
            }
            if v[0] == 0.0 && v[1] == 0.0 {
                return n(1.0);
            }
            let (x, y) = (v[0] + v[1] - 1.0, v[0] - 1.0);
            if x < y {
                return e(NUM);
            }
            fact_or_err(combin_f(x, y))
        }
        Err(x) => x,
    }
}

pub fn cos(a: &[Value]) -> Value {
    num1(a, |x| n(x.cos()))
}
pub fn cosh(a: &[Value]) -> Value {
    num1(a, |x| n((x.exp() + (-x).exp()) / 2.0))
}
pub fn cot(a: &[Value]) -> Value {
    num1(a, |x| if x == 0.0 { e(DIV0) } else { n(1.0 / x.tan()) })
}
pub fn coth(a: &[Value]) -> Value {
    num1(a, |x| {
        if x == 0.0 {
            return e(DIV0);
        }
        let e2 = (2.0 * x).exp();
        n((e2 + 1.0) / (e2 - 1.0))
    })
}
pub fn csc(a: &[Value]) -> Value {
    num1(a, |x| if x == 0.0 { e(DIV0) } else { n(1.0 / x.sin()) })
}
pub fn csch(a: &[Value]) -> Value {
    num1(a, |x| if x == 0.0 { e(DIV0) } else { n(2.0 / (x.exp() - (-x).exp())) })
}

pub fn decimal(a: &[Value]) -> Value {
    if a.len() < 2 {
        return e(NA);
    }
    let text = or_falsy(arg(a, 0), Value::Str("0".into()));
    let radix = match parse_number(arg(a, 1)) {
        Ok(r) => r,
        Err(v) => return v,
    };
    if text.is_err() {
        return text;
    }
    if radix == 0.0 {
        return e(NUM);
    }
    // parseInt(text, radix)
    let r = radix.trunc() as i64;
    if !(2..=36).contains(&r) {
        return e(NUM);
    }
    let s = jstr(Some(&text));
    let s = s.trim_start_matches(jsnum::is_js_space);
    let (neg, s) = if let Some(x) = s.strip_prefix('-') { (true, x) } else { (false, s.strip_prefix('+').unwrap_or(s)) };
    let s = if r == 16 { s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s) } else { s };
    let mut v = 0f64;
    let mut any = false;
    for c in s.chars() {
        match c.to_digit(r as u32) {
            Some(d) => {
                v = v * r as f64 + d as f64;
                any = true;
            }
            None => break,
        }
    }
    if !any {
        return e(NUM);
    }
    n(if neg { -v } else { v })
}

pub fn degrees(a: &[Value]) -> Value {
    num1(a, |x| n((x * 180.0) / PI))
}

pub fn even(a: &[Value]) -> Value {
    num1(a, |x| ceiling_math_v(Some(&n(x)), Some(&n(-2.0)), Some(&n(-1.0))))
}

pub fn exp(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(NA);
    }
    if a.len() > 1 {
        return e(ERROR);
    }
    num1(a, |x| n(x.exp()))
}

pub fn fact(a: &[Value]) -> Value {
    num1(a, |x| fact_or_err(fact_f(x)))
}

pub fn factdouble(a: &[Value]) -> Value {
    num1(a, |x| {
        let mut k = x.floor();
        let mut r = 1.0;
        while k > 0.0 {
            r *= k;
            k = (k - 2.0).floor();
        }
        n(r)
    })
}

pub fn floor(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            let (x, s) = (v[0], v[1]);
            if s == 0.0 || s.is_nan() {
                return e(DIV0);
            }
            if x > 0.0 && s < 0.0 {
                return e(NUM);
            }
            n((x / s).floor() * s)
        }
        Err(x) => x,
    }
}

fn floor_math_v(number: Option<&Value>, significance: Option<&Value>, mode: Option<&Value>) -> Value {
    let sig = or_undef(significance, n(1.0));
    let mode = or_undef(mode, n(0.0));
    let (x, s, m) = match (parse_number(number), parse_number(Some(&sig)), parse_number(Some(&mode))) {
        (Ok(x), Ok(s), Ok(m)) => (x, s, m),
        (Err(v), _, _) | (_, Err(v), _) | (_, _, Err(v)) => return v,
    };
    if s == 0.0 {
        return n(0.0);
    }
    let s = s.abs();
    if m == 0.0 || x > 0.0 {
        n((x / s).floor() * s)
    } else {
        n((x / s).ceil() * s)
    }
}

pub fn floor_math(a: &[Value]) -> Value {
    floor_math_v(arg(a, 0), arg(a, 1), arg(a, 2))
}
pub fn floor_precise(a: &[Value]) -> Value {
    floor_math_v(arg(a, 0), arg(a, 1), None)
}

pub fn gcd(a: &[Value]) -> Value {
    let range = match parse_number_array(&flatten(a)) {
        Ok(r) => r,
        Err(v) => return v,
    };
    let r0 = range[0];
    let mut x = if r0 < 0.0 { -r0 } else { r0 };
    for &ri in &range[1..] {
        let mut y = if ri < 0.0 { -ri } else { ri };
        while x != 0.0 && y != 0.0 && !x.is_nan() && !y.is_nan() {
            if x > y {
                x %= y;
            } else {
                y %= x;
            }
        }
        x += y;
    }
    n(x)
}

pub fn int(a: &[Value]) -> Value {
    num1(a, |x| n(x.floor()))
}

pub fn lcm(a: &[Value]) -> Value {
    let mut o = match parse_number_array(&flatten(a)) {
        Ok(r) => r,
        Err(v) => return v,
    };
    let mut r = 1.0;
    while let Some(mut nn) = o.pop() {
        if nn == 0.0 {
            return n(0.0);
        }
        let mut guard = 0;
        while nn > 1.0 {
            guard += 1;
            if guard > 100000 {
                return e(VALUE);
            }
            let d;
            if nn % 2.0 != 0.0 {
                let j = nn.sqrt().floor();
                let mut i = 3.0;
                while i <= j && nn % i != 0.0 {
                    i += 2.0;
                }
                d = if i <= j { i } else { nn };
            } else {
                d = 2.0;
            }
            nn /= d;
            r *= d;
            let mut i = o.len();
            while i > 0 {
                i -= 1;
                if o[i] % d == 0.0 {
                    o[i] /= d;
                    if o[i] == 1.0 {
                        o.remove(i);
                    }
                }
            }
        }
    }
    n(r)
}

pub fn ln(a: &[Value]) -> Value {
    num1(a, |x| if x == 0.0 { e(NUM) } else { n(x.ln()) })
}

pub fn log(a: &[Value]) -> Value {
    let x = parse_number(arg(a, 0));
    let b = if truthy(arg(a, 1)) { parse_number(arg(a, 1)) } else { Ok(10.0) };
    match (x, b) {
        (Ok(x), Ok(b)) => {
            if x == 0.0 || b == 0.0 {
                e(NUM)
            } else {
                n(x.ln() / b.ln())
            }
        }
        (Err(v), _) | (_, Err(v)) => v,
    }
}

pub fn log10(a: &[Value]) -> Value {
    num1(a, |x| if x == 0.0 { e(NUM) } else { n(x.ln() / 10f64.ln()) })
}

pub fn mmult(a: &[Value]) -> Value {
    let (Some(Value::Arr(m1)), Some(Value::Arr(m2))) = (arg(a, 0), arg(a, 1)) else { return e(VALUE) };
    let rows = |m: &Vec<Value>| -> Option<Vec<Vec<f64>>> {
        m.iter()
            .map(|r| match r {
                Value::Arr(x) if !x.is_empty() => x.iter().map(|v| if let Value::Num(f) = v { Some(*f) } else { None }).collect(),
                _ => None,
            })
            .collect()
    };
    let (Some(x), Some(y)) = (rows(m1), rows(m2)) else { return e(VALUE) };
    if x[0].len() != y.len() {
        return e(VALUE);
    }
    let cols = y[0].len();
    Value::Arr(
        x.iter()
            .map(|row| Value::Arr((0..cols).map(|j| n(row.iter().enumerate().fold(0.0, |s, (k, el)| s + el * y.get(k).and_then(|r| r.get(j)).copied().unwrap_or(f64::NAN)))).collect()))
            .collect(),
    )
}

pub fn mod_fn(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            let (x, d) = (v[0], v[1]);
            if d == 0.0 {
                return e(DIV0);
            }
            let mut m = (x % d).abs();
            m = if x < 0.0 { d - m } else { m };
            n(if d > 0.0 { m } else { -m })
        }
        Err(x) => x,
    }
}

pub fn mround(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            if v[0] * v[1] == 0.0 {
                return n(0.0);
            }
            if v[0] * v[1] < 0.0 {
                return e(NUM);
            }
            n(jsnum::math_round(v[0] / v[1]) * v[1])
        }
        Err(x) => x,
    }
}

pub fn multinomial(a: &[Value]) -> Value {
    let args = match parse_number_array(&flatten(a)) {
        Ok(r) => r,
        Err(v) => return v,
    };
    let mut s = 0.0;
    let mut d = 1.0;
    for x in args {
        s += x;
        d *= fact_f(x);
    }
    fact_or_err(fact_f(s) / d)
}

pub fn munit(a: &[Value]) -> Value {
    if a.len() > 1 {
        return e(NA);
    }
    let d = parse_int_v(arg(a, 0));
    if d.is_nan() || d <= 0.0 {
        return e(VALUE);
    }
    let d = d as usize;
    Value::Arr((0..d).map(|i| Value::Arr((0..d).map(|j| n(if i == j { 1.0 } else { 0.0 })).collect())).collect())
}

pub fn odd(a: &[Value]) -> Value {
    num1(a, |x| {
        let mut t = x.abs().ceil();
        t = if super::info_logic::js_int32(t) & 1 == 1 { t } else { t + 1.0 };
        n(if x >= 0.0 { t } else { -t })
    })
}

pub fn pi(_a: &[Value]) -> Value {
    n(PI)
}

pub fn power(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            if v[0] == 0.0 && v[1] == 0.0 {
                return e(NUM);
            }
            nan_num(jsnum::math_pow(v[0], v[1]))
        }
        Err(x) => x,
    }
}

pub fn product(a: &[Value]) -> Value {
    let defined: Vec<Value> = flatten(a).into_iter().filter(|v| !v.is_null()).collect();
    if defined.is_empty() {
        return n(0.0);
    }
    match parse_number_array(&defined) {
        Ok(v) => n(v.iter().fold(1.0, |p, x| p * x)),
        Err(x) => x,
    }
}

pub fn quotient(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => n(jsnum::parse_int(&jsnum::num_to_string(v[0] / v[1]))),
        Err(x) => x,
    }
}

pub fn radians(a: &[Value]) -> Value {
    num1(a, |x| n((x * PI) / 180.0))
}

fn random() -> f64 {
    use std::cell::Cell;
    thread_local!(static SEED: Cell<u64> = Cell::new(0));
    SEED.with(|s| {
        let mut x = s.get();
        if x == 0 {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x9E3779B97F4A7C15);
            x = t | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}

pub fn rand(_a: &[Value]) -> Value {
    n(random())
}

pub fn randbetween(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => n(v[0] + ((v[1] - v[0] + 1.0) * random()).ceil() - 1.0),
        Err(x) => x,
    }
}

pub fn roman(a: &[Value]) -> Value {
    num1(a, |x| {
        let key = [
            "", "C", "CC", "CCC", "CD", "D", "DC", "DCC", "DCCC", "CM", "", "X", "XX", "XXX", "XL", "L", "LX", "LXX", "LXXX", "XC", "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX",
        ];
        let mut digits: Vec<char> = jsnum::num_to_string(x).chars().collect();
        let mut roman = String::new();
        for i in (0..3).rev() {
            let d = digits.pop();
            let k = d.map(|c| jsnum::str_to_number(&c.to_string())).unwrap_or(f64::NAN) + (i * 10) as f64;
            let part = if k >= 0.0 && k.fract() == 0.0 && (k as usize) < key.len() { key[k as usize] } else { "" };
            roman = format!("{}{}", part, roman);
        }
        let rest: String = digits.iter().collect();
        let m = jsnum::str_to_number(&rest) + 1.0;
        if !(m >= 0.0 && m.fract() == 0.0 && m < 4294967296.0) {
            return e(VALUE);
        }
        Value::Str("M".repeat((m as usize).saturating_sub(1)) + &roman)
    })
}

/// `roundBase` (Rundung ueber die Exponentenschreibweise als Text)
pub(crate) fn round_base(number: Option<&Value>, digits: Option<&Value>, f: fn(f64) -> f64) -> Value {
    let (x, d) = match (parse_number(number), parse_number(digits)) {
        (Ok(x), Ok(d)) => (x, d),
        (Err(v), _) | (_, Err(v)) => return v,
    };
    let sign = if x >= 0.0 { 1.0 } else { -1.0 };
    let val = x.abs();
    let s = format!("{}e{}", jsnum::num_to_string(val), jsnum::num_to_string(d));
    let pair: Vec<&str> = s.split('e').collect();
    let shifted = f(jsnum::str_to_number(&format!("{}e{}", pair[0], pair.get(1).unwrap_or(&"undefined"))));
    let s2 = format!("{}e{}", jsnum::num_to_string(shifted), jsnum::num_to_string(-d));
    let pair2: Vec<&str> = s2.split('e').collect();
    let rounded = jsnum::str_to_number(&format!("{}e{}", pair2[0], pair2.get(1).unwrap_or(&"undefined")));
    n(rounded * sign)
}

pub fn round(a: &[Value]) -> Value {
    round_base(arg(a, 0), arg(a, 1), jsnum::math_round)
}
pub fn rounddown(a: &[Value]) -> Value {
    round_base(arg(a, 0), arg(a, 1), f64::floor)
}
pub fn roundup(a: &[Value]) -> Value {
    round_base(arg(a, 0), arg(a, 1), f64::ceil)
}

pub fn sec(a: &[Value]) -> Value {
    num1(a, |x| n(1.0 / x.cos()))
}
pub fn sech(a: &[Value]) -> Value {
    num1(a, |x| n(2.0 / (x.exp() + (-x).exp())))
}

pub fn seriessum(a: &[Value]) -> Value {
    let v = nums_or_value(a, &[0, 1, 2]);
    let coef = match arg(a, 3) {
        Some(Value::Arr(c)) => parse_number_array(c),
        _ => Err(e(VALUE)),
    };
    let (Ok(v), Ok(c)) = (v, coef) else { return e(VALUE) };
    let (x, nn, m) = (v[0], v[1], v[2]);
    let mut r = c[0] * jsnum::math_pow(x, nn);
    for (i, ci) in c.iter().enumerate().skip(1) {
        r += ci * jsnum::math_pow(x, nn + i as f64 * m);
    }
    n(r)
}

pub fn sign(a: &[Value]) -> Value {
    num1(a, |x| n(if x < 0.0 { -1.0 } else if x == 0.0 { 0.0 } else { 1.0 }))
}
pub fn sin(a: &[Value]) -> Value {
    num1(a, |x| n(x.sin()))
}
pub fn sinh(a: &[Value]) -> Value {
    num1(a, |x| n((x.exp() - (-x).exp()) / 2.0))
}
pub fn sqrt(a: &[Value]) -> Value {
    num1(a, |x| if x < 0.0 { e(NUM) } else { n(x.sqrt()) })
}
pub fn sqrtpi(a: &[Value]) -> Value {
    num1(a, |x| n((x * PI).sqrt()))
}

pub fn subtotal(a: &[Value]) -> Value {
    let f = match parse_number(arg(a, 0)) {
        Ok(x) => x,
        Err(v) => return v,
    };
    let r1: Vec<Value> = arg(a, 1).cloned().into_iter().collect();
    if f.fract() != 0.0 {
        return Value::Null;
    }
    match f as i64 {
        1 | 101 => stats::average(&r1),
        2 | 102 => stats::count(&r1),
        3 | 103 => stats::counta(&r1),
        4 | 104 => stats::max(&r1),
        5 | 105 => stats::min(&r1),
        6 | 106 => product(&r1),
        7 | 107 => stats::stdev_s(&r1),
        8 | 108 => stats::stdev_p(&r1),
        9 | 109 => sum(&r1),
        10 | 110 => stats::var_s(&r1),
        11 | 111 => stats::var_p(&r1),
        _ => Value::Null,
    }
}

pub fn sum(a: &[Value]) -> Value {
    let mut result = 0.0;
    for v in a {
        match v {
            Value::Err(_) => return v.clone(),
            Value::Num(x) => result += x,
            Value::Str(s) => {
                let p = jsnum::parse_float(s);
                if !p.is_nan() {
                    result += p;
                }
            }
            Value::Arr(inner) => match sum(inner) {
                Value::Num(x) => result += x,
                other => return other,
            },
            _ => {}
        }
    }
    n(result)
}

/// `result += value` mit JS-Umwandlung (Zahl + Text = Verkettung).
fn js_add(acc: &Value, v: Option<&Value>) -> Value {
    let (pa, pb) = (prim(Some(acc)), prim(v));
    if let (Prim::Str(_), _) | (_, Prim::Str(_)) = (&pa, &pb) {
        return Value::Str(format!("{}{}", jstr(Some(acc)), jstr(v)));
    }
    n(to_number(Some(acc)) + to_number(v))
}

pub fn sumif(a: &[Value]) -> Value {
    let range = flatten1(arg(a, 0));
    let sum_range = if truthy(arg(a, 2)) { flatten1(arg(a, 2)) } else { range.clone() };
    let crit = arg(a, 1);
    if matches!(crit, None | Some(Value::Null) | Some(Value::Err(_))) {
        return n(0.0);
    }
    let wild = matches!(crit, Some(Value::Str(s)) if s == "*");
    let c = parse_criteria(crit);
    let mut result = n(0.0);
    for (i, v) in range.iter().enumerate() {
        if wild {
            result = js_add(&result, Some(v));
        } else {
            let add = if criteria_match(Some(v), &c) { sum_range.get(i).cloned() } else { Some(n(0.0)) };
            result = js_add(&result, add.as_ref());
        }
    }
    result
}

pub fn sumifs(a: &[Value]) -> Value {
    let mut args = a.to_vec();
    if args.is_empty() {
        args.push(Value::Null);
    }
    args[0] = Value::Arr(array_values_to_numbers(&flatten1(a.first())));
    match apply_criteria(&args) {
        Ok(v) => sum(&v.into_iter().map(n).collect::<Vec<_>>()),
        Err(x) => x,
    }
}

pub fn sumproduct(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(VALUE);
    }
    let first = match &a[0] {
        Value::Arr(x) => x.clone(),
        Value::Str(s) => s.chars().map(|c| Value::Str(c.to_string())).collect(),
        _ => vec![],
    };
    let get = |k: usize, i: usize, j: Option<usize>| -> Result<Option<Value>, Value> {
        let base = match &a[k] {
            Value::Arr(x) => x.get(i).cloned(),
            Value::Null => return Err(e(VALUE)),
            _ => None,
        };
        Ok(match j {
            None => base,
            Some(j) => match base {
                Some(Value::Arr(r)) => r.get(j).cloned(),
                None | Some(Value::Null) => return Err(e(VALUE)),
                _ => None,
            },
        })
    };
    let mut result = 0.0;
    for (i, fi) in first.iter().enumerate() {
        if let Value::Arr(row) = fi {
            for j in 0..row.len() {
                let mut p = 1.0;
                for k in 0..a.len() {
                    let v = match get(k, i, Some(j)) {
                        Ok(v) => v,
                        Err(x) => return x,
                    };
                    if is_err(v.as_ref()) {
                        return v.unwrap();
                    }
                    match parse_number(v.as_ref()) {
                        Ok(x) => p *= x,
                        Err(x) => return x,
                    }
                }
                result += p;
            }
        } else {
            let mut p = 1.0;
            for k in 0..a.len() {
                let v = match get(k, i, None) {
                    Ok(v) => v,
                    Err(x) => return x,
                };
                if is_err(v.as_ref()) {
                    return v.unwrap();
                }
                match parse_number(v.as_ref()) {
                    Ok(x) => p *= x,
                    Err(x) => return x,
                }
            }
            result += p;
        }
    }
    n(result)
}

pub fn sumsq(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(v) => n(v.iter().fold(0.0, |s, x| s + if x.is_finite() { x * x } else { 0.0 })),
        Err(x) => x,
    }
}

fn two_arrays(a: &[Value]) -> Result<(Vec<f64>, Vec<f64>), Value> {
    match (parse_number_array(&flatten1(arg(a, 0))), parse_number_array(&flatten1(arg(a, 1)))) {
        (Ok(x), Ok(y)) => Ok((x, y)),
        _ => Err(e(VALUE)),
    }
}

fn pair_sum(a: &[Value], f: impl Fn(f64, f64) -> f64) -> Value {
    match two_arrays(a) {
        Ok((x, y)) => n((0..x.len()).fold(0.0, |s, i| s + f(x[i], y.get(i).copied().unwrap_or(f64::NAN)))),
        Err(v) => v,
    }
}

pub fn sumx2my2(a: &[Value]) -> Value {
    pair_sum(a, |x, y| x * x - y * y)
}
pub fn sumx2py2(a: &[Value]) -> Value {
    pair_sum(a, |x, y| x * x + y * y)
}
pub fn sumxmy2(a: &[Value]) -> Value {
    pair_sum(a, |x, y| (x - y).powi(2))
}

pub fn tan(a: &[Value]) -> Value {
    num1(a, |x| n(x.tan()))
}
pub fn tanh(a: &[Value]) -> Value {
    num1(a, |x| {
        let e2 = (2.0 * x).exp();
        n((e2 - 1.0) / (e2 + 1.0))
    })
}

pub fn trunc(a: &[Value]) -> Value {
    match nums_or_first(a, &[0, 1]) {
        Ok(v) => {
            let sign = if v[0] > 0.0 { 1.0 } else { -1.0 };
            let p = jsnum::math_pow(10.0, v[1]);
            n((sign * (v[0].abs() * p).floor()) / p)
        }
        Err(x) => x,
    }
}
