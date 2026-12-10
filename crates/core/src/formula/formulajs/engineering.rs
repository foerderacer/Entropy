//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "engineering" (BESSEL*, BIN2*, BIT*,
//! COMPLEX, CONVERT, DEC2*, DELTA, ERF, ERFC, GESTEP, HEX2*, IM*, OCT2*) und das npm-Paket
//! `bessel` 1.0.2 (SheetJS). Zusatz ab 1.0.5 (vorher `#NAME?`).
//!
//! Wie im Original: Werte behalten ihre JavaScript-Typen (IMREAL/IMAGINARY liefern teils Text),
//! Bitfunktionen rechnen mit 32-Bit-Ganzzahlen (`&`, `|`, `^`, `<<`, `>>`), Methodenaufrufe auf
//! Nicht-Text (`inumber.substring`) enden als `#VALUE!` (Ausnahme in der Engine).

use super::units::{BINARY_PREFIXES, UNITS, UNIT_PREFIXES};
use super::*;
use crate::formula::formulajs::info_logic::js_int32;

// ---------------------------------------------------------------- Hilfen

/// `String.prototype.substring` auf UTF-16-Einheiten.
fn js_sub(s: &str, a: usize, b: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    let (a, b) = (a.min(u.len()), b.min(u.len()));
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    String::from_utf16_lossy(&u[a..b])
}

fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `Number.prototype.toString(radix)` fuer ganze Zahlen.
fn to_radix(x: f64, radix: u32) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if radix == 10 {
        return jsnum::num_to_string(x);
    }
    let neg = x < 0.0;
    let mut v = x.abs().trunc() as u128;
    if v == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while v > 0 {
        digits.push(std::char::from_digit((v % radix as u128) as u32, radix).unwrap());
        v /= radix as u128;
    }
    let s: String = digits.into_iter().rev().collect();
    if neg { format!("-{s}") } else { s }
}

/// `parseInt(String(v), radix)` (fuer bereits geprueften Text).
fn parse_int_radix(s: &str, radix: u32) -> f64 {
    let t = jsnum::js_trim(s);
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let mut v = 0f64;
    let mut any = false;
    for c in t.chars() {
        match c.to_digit(radix) {
            Some(d) => {
                v = v * radix as f64 + d as f64;
                any = true;
            }
            None => break,
        }
    }
    if !any {
        return f64::NAN;
    }
    if neg { -v } else { v }
}

/// `regex.test(v)` (Text des Werts).
fn test(re: &str, v: Option<&Value>) -> bool {
    regex::Regex::new(re).unwrap().is_match(&jstr(v))
}

/// `places`-Behandlung der Umrechnungsfunktionen.
fn pad(result: String, places: Option<&Value>) -> Value {
    let Some(p) = places else { return Value::Str(result) };
    let p = to_number(Some(p));
    if p.is_nan() {
        return e(VALUE);
    }
    if p < 0.0 {
        return e(NUM);
    }
    let p = p.floor();
    let len = result.len() as f64;
    if p >= len { Value::Str("0".repeat((p - len) as usize) + &result) } else { e(NUM) }
}

fn any_is_error(list: &[&Value]) -> bool {
    list.iter().any(|v| v.is_err())
}

/// Ergebnis von `parseNumber` als Wert (Fehler bleibt Fehler).
fn pn(v: Option<&Value>) -> Value {
    match parse_number(v) {
        Ok(x) => n(x),
        Err(err) => err,
    }
}

// ---------------------------------------------------------------- Bessel (npm `bessel`)

fn horner(arr: &[f64], v: f64) -> f64 {
    // die Tabellen stehen im Original umgekehrt (`.reverse()`)
    let mut z = 0.0;
    for a in arr.iter().rev() {
        z = v * z + a;
    }
    z
}

fn bessel_iter(x: f64, n: f64, mut f0: f64, mut f1: f64, sign: f64) -> f64 {
    if n == 0.0 {
        return f0;
    }
    if n == 1.0 {
        return f1;
    }
    let tdx = 2.0 / x;
    let mut f2 = f1;
    let mut o = 1.0;
    while o < n {
        f2 = f1 * o * tdx + sign * f0;
        f0 = f1;
        f1 = f2;
        o += 1.0;
    }
    f2
}

fn bessel_wrap(b0: fn(f64) -> f64, b1: fn(f64) -> f64, nonzero: u8, sign: f64, x: f64, n: f64) -> f64 {
    if nonzero > 0 {
        if x == 0.0 {
            return if nonzero == 1 { f64::NEG_INFINITY } else { f64::INFINITY };
        } else if x < 0.0 {
            return f64::NAN;
        }
    }
    if n == 0.0 {
        return b0(x);
    }
    if n == 1.0 {
        return b1(x);
    }
    if n < 0.0 {
        return f64::NAN;
    }
    let n = js_int32(n) as f64;
    bessel_iter(x, n, b0(x), b1(x), sign)
}

const W: f64 = 0.636619772;

fn besselj0(x: f64) -> f64 {
    const A1A: [f64; 6] = [57568490574.0, -13362590354.0, 651619640.7, -11214424.18, 77392.33017, -184.9052456];
    const A2A: [f64; 6] = [57568490411.0, 1029532985.0, 9494680.718, 59272.64853, 267.8532712, 1.0];
    const A1B: [f64; 5] = [1.0, -0.1098628627e-2, 0.2734510407e-4, -0.2073370639e-5, 0.2093887211e-6];
    const A2B: [f64; 5] = [-0.1562499995e-1, 0.1430488765e-3, -0.6911147651e-5, 0.7621095161e-6, -0.934935152e-7];
    let mut y = x * x;
    if x < 8.0 {
        horner(&A1A, y) / horner(&A2A, y)
    } else {
        let xx = x - 0.785398164;
        y = 64.0 / y;
        (W / x).sqrt() * (xx.cos() * horner(&A1B, y) - xx.sin() * horner(&A2B, y) * 8.0 / x)
    }
}

fn besselj1(x: f64) -> f64 {
    const A1A: [f64; 6] = [72362614232.0, -7895059235.0, 242396853.1, -2972611.439, 15704.48260, -30.16036606];
    const A2A: [f64; 6] = [144725228442.0, 2300535178.0, 18583304.74, 99447.43394, 376.9991397, 1.0];
    const A1B: [f64; 5] = [1.0, 0.183105e-2, -0.3516396496e-4, 0.2457520174e-5, -0.240337019e-6];
    const A2B: [f64; 5] = [0.04687499995, -0.2002690873e-3, 0.8449199096e-5, -0.88228987e-6, 0.105787412e-6];
    let mut y = x * x;
    let xx = x.abs() - 2.356194491;
    if x.abs() < 8.0 {
        x * horner(&A1A, y) / horner(&A2A, y)
    } else {
        y = 64.0 / y;
        let mut a = (W / x.abs()).sqrt() * (xx.cos() * horner(&A1B, y) - xx.sin() * horner(&A2B, y) * 8.0 / x.abs());
        if x < 0.0 {
            a = -a;
        }
        a
    }
}

fn js_rem2(n: f64) -> bool {
    // (n % 2) truthy
    let r = n % 2.0;
    r != 0.0 && !r.is_nan()
}

pub(crate) fn besselj(x: f64, n: f64) -> f64 {
    let n = jsnum::math_round(n);
    if !x.is_finite() {
        return if x.is_nan() { x } else { 0.0 };
    }
    if n < 0.0 {
        return if js_rem2(n) { -1.0 } else { 1.0 } * besselj(x, -n);
    }
    if x < 0.0 {
        return if js_rem2(n) { -1.0 } else { 1.0 } * besselj(-x, n);
    }
    if n == 0.0 {
        return besselj0(x);
    }
    if n == 1.0 {
        return besselj1(x);
    }
    if x == 0.0 {
        return 0.0;
    }
    if x > n {
        return bessel_iter(x, n, besselj0(x), besselj1(x), -1.0);
    }
    let m = 2.0 * ((n + (40.0 * n).sqrt().floor()) / 2.0).floor();
    let mut jsum = false;
    let (mut bjp, mut sum, mut bj, mut ret) = (0.0f64, 0.0f64, 1.0f64, 0.0f64);
    let tox = 2.0 / x;
    let mut j = m;
    while j > 0.0 {
        let bjm = j * tox * bj - bjp;
        bjp = bj;
        bj = bjm;
        if bj.abs() > 1e10 {
            bj *= 1e-10;
            bjp *= 1e-10;
            ret *= 1e-10;
            sum *= 1e-10;
        }
        if jsum {
            sum += bj;
        }
        jsum = !jsum;
        if j == n {
            ret = bjp;
        }
        j -= 1.0;
    }
    sum = 2.0 * sum - bj;
    ret / sum
}

fn bessely0(x: f64) -> f64 {
    const A1A: [f64; 6] = [-2957821389.0, 7062834065.0, -512359803.6, 10879881.29, -86327.92757, 228.4622733];
    const A2A: [f64; 6] = [40076544269.0, 745249964.8, 7189466.438, 47447.26470, 226.1030244, 1.0];
    const A1B: [f64; 5] = [1.0, -0.1098628627e-2, 0.2734510407e-4, -0.2073370639e-5, 0.2093887211e-6];
    const A2B: [f64; 5] = [-0.1562499995e-1, 0.1430488765e-3, -0.6911147651e-5, 0.7621095161e-6, -0.934945152e-7];
    let mut y = x * x;
    let xx = x - 0.785398164;
    if x < 8.0 {
        horner(&A1A, y) / horner(&A2A, y) + W * besselj(x, 0.0) * x.ln()
    } else {
        y = 64.0 / y;
        (W / x).sqrt() * (xx.sin() * horner(&A1B, y) + xx.cos() * horner(&A2B, y) * 8.0 / x)
    }
}

fn bessely1(x: f64) -> f64 {
    const A1A: [f64; 6] = [-0.4900604943e13, 0.1275274390e13, -0.5153438139e11, 0.7349264551e9, -0.4237922726e7, 0.8511937935e4];
    const A2A: [f64; 7] = [0.2499580570e14, 0.4244419664e12, 0.3733650367e10, 0.2245904002e8, 0.1020426050e6, 0.3549632885e3, 1.0];
    const A1B: [f64; 5] = [1.0, 0.183105e-2, -0.3516396496e-4, 0.2457520174e-5, -0.240337019e-6];
    const A2B: [f64; 5] = [0.04687499995, -0.2002690873e-3, 0.8449199096e-5, -0.88228987e-6, 0.105787412e-6];
    let mut y = x * x;
    let xx = x - 2.356194491;
    if x < 8.0 {
        x * horner(&A1A, y) / horner(&A2A, y) + W * (besselj(x, 1.0) * x.ln() - 1.0 / x)
    } else {
        y = 64.0 / y;
        (W / x).sqrt() * (xx.sin() * horner(&A1B, y) + xx.cos() * horner(&A2B, y) * 8.0 / x)
    }
}

fn bessely(x: f64, n: f64) -> f64 {
    bessel_wrap(bessely0, bessely1, 1, -1.0, x, n)
}

fn besseli0(x: f64) -> f64 {
    const A: [f64; 7] = [1.0, 3.5156229, 3.0899424, 1.2067492, 0.2659732, 0.360768e-1, 0.45813e-2];
    const B: [f64; 9] = [0.39894228, 0.1328592e-1, 0.225319e-2, -0.157565e-2, 0.916281e-2, -0.2057706e-1, 0.2635537e-1, -0.1647633e-1, 0.392377e-2];
    if x <= 3.75 {
        return horner(&A, x * x / (3.75 * 3.75));
    }
    x.abs().exp() / x.abs().sqrt() * horner(&B, 3.75 / x.abs())
}

fn besseli1(x: f64) -> f64 {
    const A: [f64; 7] = [0.5, 0.87890594, 0.51498869, 0.15084934, 0.2658733e-1, 0.301532e-2, 0.32411e-3];
    const B: [f64; 9] = [0.39894228, -0.3988024e-1, -0.362018e-2, 0.163801e-2, -0.1031555e-1, 0.2282967e-1, -0.2895312e-1, 0.1787654e-1, -0.420059e-2];
    if x < 3.75 {
        return x * horner(&A, x * x / (3.75 * 3.75));
    }
    (if x < 0.0 { -1.0 } else { 1.0 }) * x.abs().exp() / x.abs().sqrt() * horner(&B, 3.75 / x.abs())
}

pub(crate) fn besseli(x: f64, n: f64) -> f64 {
    let n = jsnum::math_round(n);
    if n == 0.0 {
        return besseli0(x);
    }
    if n == 1.0 {
        return besseli1(x);
    }
    if n < 0.0 {
        return f64::NAN;
    }
    if x.abs() == 0.0 {
        return 0.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    let (mut ret, tox, mut bip, mut bi) = (0.0f64, 2.0 / x.abs(), 0.0f64, 1.0f64);
    let m = 2.0 * jsnum::math_round((n + jsnum::math_round((40.0 * n).sqrt())) / 2.0);
    let mut j = m;
    while j > 0.0 {
        let bim = j * tox * bi + bip;
        bip = bi;
        bi = bim;
        if bi.abs() > 1e10 {
            bi *= 1e-10;
            bip *= 1e-10;
            ret *= 1e-10;
        }
        if j == n {
            ret = bip;
        }
        j -= 1.0;
    }
    ret *= besseli(x, 0.0) / bi;
    if x < 0.0 && js_rem2(n) { -ret } else { ret }
}

fn besselk0(x: f64) -> f64 {
    const A: [f64; 7] = [-0.57721566, 0.42278420, 0.23069756, 0.3488590e-1, 0.262698e-2, 0.10750e-3, 0.74e-5];
    const B: [f64; 7] = [1.25331414, -0.7832358e-1, 0.2189568e-1, -0.1062446e-1, 0.587872e-2, -0.251540e-2, 0.53208e-3];
    if x <= 2.0 {
        return -(x / 2.0).ln() * besseli(x, 0.0) + horner(&A, x * x / 4.0);
    }
    (-x).exp() / x.sqrt() * horner(&B, 2.0 / x)
}

fn besselk1(x: f64) -> f64 {
    const A: [f64; 7] = [1.0, 0.15443144, -0.67278579, -0.18156897, -0.1919402e-1, -0.110404e-2, -0.4686e-4];
    const B: [f64; 7] = [1.25331414, 0.23498619, -0.3655620e-1, 0.1504268e-1, -0.780353e-2, 0.325614e-2, -0.68245e-3];
    if x <= 2.0 {
        return (x / 2.0).ln() * besseli(x, 1.0) + (1.0 / x) * horner(&A, x * x / 4.0);
    }
    (-x).exp() / x.sqrt() * horner(&B, 2.0 / x)
}

fn besselk(x: f64, n: f64) -> f64 {
    bessel_wrap(besselk0, besselk1, 2, 1.0, x, n)
}

fn bessel_fn(a: &[Value], f: fn(f64, f64) -> f64) -> Value {
    let (x, nn) = (parse_number(arg(a, 0)), parse_number(arg(a, 1)));
    match (x, nn) {
        (Ok(x), Ok(nn)) => n(f(x, nn)),
        _ => e(VALUE),
    }
}

pub fn besseli_fn(a: &[Value]) -> Value {
    bessel_fn(a, besseli)
}
pub fn besselj_fn(a: &[Value]) -> Value {
    bessel_fn(a, besselj)
}
pub fn besselk_fn(a: &[Value]) -> Value {
    bessel_fn(a, besselk)
}
pub fn bessely_fn(a: &[Value]) -> Value {
    bessel_fn(a, bessely)
}

// ---------------------------------------------------------------- Zahlensysteme

fn valid_binary(v: Option<&Value>) -> bool {
    test(r"^[01]{1,10}$", v)
}

pub fn bin2dec(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !valid_binary(v) {
        return e(NUM);
    }
    let s = jstr(v);
    let result = parse_int_radix(&s, 2);
    if js_len(&s) == 10 && js_sub(&s, 0, 1) == "1" {
        n(parse_int_radix(&js_sub(&s, 1, 10), 2) - 512.0)
    } else {
        n(result)
    }
}

pub fn bin2hex(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !valid_binary(v) {
        return e(NUM);
    }
    let s = jstr(v);
    if js_len(&s) == 10 && js_sub(&s, 0, 1) == "1" {
        return Value::Str(to_radix(1099511627264.0 + parse_int_radix(&js_sub(&s, 1, 10), 2), 16));
    }
    pad(to_radix(parse_int_radix(&s, 2), 16), arg(a, 1))
}

pub fn bin2oct(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !valid_binary(v) {
        return e(NUM);
    }
    let s = jstr(v);
    if js_len(&s) == 10 && js_sub(&s, 0, 1) == "1" {
        return Value::Str(to_radix(1073741312.0 + parse_int_radix(&js_sub(&s, 1, 10), 2), 8));
    }
    pad(to_radix(parse_int_radix(&s, 2), 8), arg(a, 1))
}

/// Gemeinsame Pruefung der Bitfunktionen; `None` = weiter.
fn bit_args(a: &[Value], two_numbers: bool) -> Result<(f64, f64), Value> {
    let (x, y) = match (parse_number(arg(a, 0)), parse_number(arg(a, 1))) {
        (Ok(x), Ok(y)) => (x, y),
        _ => return Err(e(VALUE)),
    };
    let max = 281474976710655.0;
    if two_numbers {
        if x < 0.0 || y < 0.0 || x.floor() != x || y.floor() != y || x > max || y > max {
            return Err(e(NUM));
        }
    } else if x < 0.0 || x.floor() != x || x > max || y.abs() > 53.0 {
        return Err(e(NUM));
    }
    Ok((x, y))
}

fn shift_count(y: f64) -> u32 {
    (js_int32(y) as u32) & 31
}

pub fn bitand(a: &[Value]) -> Value {
    match bit_args(a, true) {
        Ok((x, y)) => n((js_int32(x) & js_int32(y)) as f64),
        Err(err) => err,
    }
}
pub fn bitor(a: &[Value]) -> Value {
    match bit_args(a, true) {
        Ok((x, y)) => n((js_int32(x) | js_int32(y)) as f64),
        Err(err) => err,
    }
}
pub fn bitxor(a: &[Value]) -> Value {
    match bit_args(a, true) {
        Ok((x, y)) => n((js_int32(x) ^ js_int32(y)) as f64),
        Err(err) => err,
    }
}
pub fn bitlshift(a: &[Value]) -> Value {
    match bit_args(a, false) {
        Ok((x, s)) => n(if s >= 0.0 { js_int32(x).wrapping_shl(shift_count(s)) } else { js_int32(x) >> shift_count(-s) } as f64),
        Err(err) => err,
    }
}
pub fn bitrshift(a: &[Value]) -> Value {
    match bit_args(a, false) {
        Ok((x, s)) => n(if s >= 0.0 { js_int32(x) >> shift_count(s) } else { js_int32(x).wrapping_shl(shift_count(-s)) } as f64),
        Err(err) => err,
    }
}

fn dec2(a: &[Value], re: &str, min: f64, max: f64, neg_base: f64, radix: u32, bin: bool) -> Value {
    let x = match parse_number(arg(a, 0)) {
        Ok(x) => x,
        Err(err) => return err,
    };
    let s = jsnum::num_to_string(x);
    if !regex::Regex::new(re).unwrap().is_match(&s) || x < min || x > max {
        return e(NUM);
    }
    if x < 0.0 {
        if bin {
            let b = to_radix(512.0 + x, 2);
            return Value::Str(format!("1{}{}", "0".repeat(9usize.saturating_sub(b.len())), b));
        }
        return Value::Str(to_radix(neg_base + x, radix));
    }
    pad(to_radix(jsnum::parse_int(&s), radix), arg(a, 1))
}

pub fn dec2bin(a: &[Value]) -> Value {
    dec2(a, r"^-?[0-9]{1,3}$", -512.0, 511.0, 0.0, 2, true)
}
pub fn dec2hex(a: &[Value]) -> Value {
    dec2(a, r"^-?[0-9]{1,12}$", -549755813888.0, 549755813887.0, 1099511627776.0, 16, false)
}
pub fn dec2oct(a: &[Value]) -> Value {
    dec2(a, r"^-?[0-9]{1,9}$", -536870912.0, 536870911.0, 1073741824.0, 8, false)
}

pub fn delta(a: &[Value]) -> Value {
    let second = arg(a, 1).cloned().unwrap_or(n(0.0));
    match (parse_number(arg(a, 0)), parse_number(Some(&second))) {
        (Ok(x), Ok(y)) => n(if x == y { 1.0 } else { 0.0 }),
        _ => e(VALUE),
    }
}

pub fn erf(a: &[Value]) -> Value {
    let upper = arg(a, 1).cloned().unwrap_or(n(0.0));
    match (parse_number(arg(a, 0)), parse_number(Some(&upper))) {
        (Ok(x), Ok(_)) => n(super::jstat::erf(x)),
        _ => e(VALUE),
    }
}

pub fn erfc(a: &[Value]) -> Value {
    if is_nan(arg(a, 0)) {
        return e(VALUE);
    }
    n(super::jstat::erfc(to_number(arg(a, 0))))
}

pub fn gestep(a: &[Value]) -> Value {
    let step = or_falsy(arg(a, 1), n(0.0));
    let number = pn(arg(a, 0));
    if any_is_error(&[&step, &number]) {
        return number;
    }
    n(if js_ge(Some(&number), Some(&step)) { 1.0 } else { 0.0 })
}

fn hex_valid(v: Option<&Value>) -> bool {
    test(r"^[0-9A-Fa-f]{1,10}$", v)
}

/// `number.length === 10 && number.substring(0, 1)…` (nur bei Text, sonst `undefined`).
fn ten_digit_first(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Str(s)) if js_len(s) == 10 => Some(js_sub(s, 0, 1)),
        _ => None,
    }
}

pub fn hex2bin(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !hex_valid(v) {
        return e(NUM);
    }
    let negative = ten_digit_first(v).map(|f| f.to_lowercase() == "f").unwrap_or(false);
    let s = jstr(v);
    let decimal = if negative { parse_int_radix(&s, 16) - 1099511627776.0 } else { parse_int_radix(&s, 16) };
    if !(-512.0..=511.0).contains(&decimal) {
        return e(NUM);
    }
    if negative {
        let b = to_radix(512.0 + decimal, 2);
        return Value::Str(format!("1{}{}", "0".repeat(9usize.saturating_sub(b.len())), b));
    }
    pad(to_radix(decimal, 2), arg(a, 1))
}

pub fn hex2dec(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !hex_valid(v) {
        return e(NUM);
    }
    let d = parse_int_radix(&jstr(v), 16);
    n(if d >= 549755813888.0 { d - 1099511627776.0 } else { d })
}

pub fn hex2oct(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !hex_valid(v) {
        return e(NUM);
    }
    let d = parse_int_radix(&jstr(v), 16);
    if d > 536870911.0 && d < 1098974756864.0 {
        return e(NUM);
    }
    if d >= 1098974756864.0 {
        return Value::Str(to_radix(d - 1098437885952.0, 8));
    }
    pad(to_radix(d, 8), arg(a, 1))
}

fn oct_valid(v: Option<&Value>) -> bool {
    test(r"^[0-7]{1,10}$", v)
}

pub fn oct2bin(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !oct_valid(v) {
        return e(NUM);
    }
    let negative = ten_digit_first(v).map(|f| f == "7").unwrap_or(false);
    let s = jstr(v);
    let decimal = if negative { parse_int_radix(&s, 8) - 1073741824.0 } else { parse_int_radix(&s, 8) };
    if !(-512.0..=511.0).contains(&decimal) {
        return e(NUM);
    }
    if negative {
        let b = to_radix(512.0 + decimal, 2);
        return Value::Str(format!("1{}{}", "0".repeat(9usize.saturating_sub(b.len())), b));
    }
    pad(to_radix(decimal, 2), arg(a, 1))
}

pub fn oct2dec(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !oct_valid(v) {
        return e(NUM);
    }
    let d = parse_int_radix(&jstr(v), 8);
    n(if d >= 536870912.0 { d - 1073741824.0 } else { d })
}

pub fn oct2hex(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if !oct_valid(v) {
        return e(NUM);
    }
    let d = parse_int_radix(&jstr(v), 8);
    if d >= 536870912.0 {
        return Value::Str(format!("ff{}", to_radix(d + 3221225472.0, 16)));
    }
    pad(to_radix(d, 16), arg(a, 1))
}

// ---------------------------------------------------------------- CONVERT

fn find_unit(base: &str) -> Option<&'static (&'static str, &'static str, &'static [&'static str], &'static str, bool, bool, f64)> {
    let mut found = None;
    for u in UNITS {
        if u.1 == base || u.2.contains(&base) {
            found = Some(u);
        }
    }
    found
}

/// Einheit mit Praefix: (Einheit, Faktor); `Err` = Methodenaufruf auf Nicht-Text.
fn unit_with_prefix(v: Option<&Value>) -> Result<Option<(&'static (&'static str, &'static str, &'static [&'static str], &'static str, bool, bool, f64), f64)>, Value> {
    let direct = match v {
        Some(Value::Str(s)) => find_unit(s),
        _ => None,
    };
    if let Some(u) = direct {
        return Ok(Some((u, 1.0)));
    }
    let Some(Value::Str(unit)) = v else { return Err(e(VALUE)) };
    let two = js_sub(unit, 0, 2);
    let one = js_sub(unit, 0, 1);
    let binary = BINARY_PREFIXES.iter().find(|(k, _)| *k == two);
    let mut prefix = UNIT_PREFIXES.iter().find(|(k, _, _)| *k == one).map(|(_, f, p)| (*f, *p));
    if two == "da" {
        prefix = Some((1e1, "da"));
    }
    let (mult, base) = if let Some((_, f)) = binary {
        (*f, js_sub(unit, 2, js_len(unit)))
    } else if let Some((f, p)) = prefix {
        (f, js_sub(unit, js_len(p), js_len(unit)))
    } else {
        (1.0, unit.clone())
    };
    Ok(find_unit(&base).map(|u| (u, mult)))
}

pub fn convert(a: &[Value]) -> Value {
    let number = match parse_number(arg(a, 0)) {
        Ok(x) => x,
        Err(err) => return err,
    };
    let from = match unit_with_prefix(arg(a, 1)) {
        Ok(x) => x,
        Err(err) => return err,
    };
    let to = match unit_with_prefix(arg(a, 2)) {
        Ok(x) => x,
        Err(err) => return err,
    };
    let (Some((from, fm)), Some((to, tm))) = (from, to) else { return e(NA) };
    if from.3 != to.3 {
        return e(NA);
    }
    n((number * from.6 * fm) / (to.6 * tm))
}

// ---------------------------------------------------------------- Komplexe Zahlen

/// `COMPLEX(real, imag, suffix)` mit Werten (Zahlen oder Text).
fn complex_v(re: &Value, im: &Value, suffix: Option<&Value>) -> Value {
    let r = pn(Some(re));
    let i = pn(Some(im));
    if any_is_error(&[&r, &i]) {
        return r;
    }
    let (Value::Num(r), Value::Num(i)) = (r, i) else { return e(VALUE) };
    let suffix = match suffix {
        None => "i".to_string(),
        Some(Value::Str(s)) if s == "i" || s == "j" => s.clone(),
        Some(_) => return e(VALUE),
    };
    let ns = jsnum::num_to_string;
    if r == 0.0 && i == 0.0 {
        n(0.0)
    } else if r == 0.0 {
        Value::Str(if i == 1.0 { suffix } else { ns(i) + &suffix })
    } else if i == 0.0 {
        Value::Str(ns(r))
    } else {
        let sign = if i > 0.0 { "+" } else { "" };
        Value::Str(ns(r) + sign + &if i == 1.0 { suffix } else { ns(i) + &suffix })
    }
}

fn cx(re: f64, im: f64, unit: &str) -> Value {
    complex_v(&n(re), &n(im), Some(&Value::Str(unit.into())))
}

pub fn complex(a: &[Value]) -> Value {
    complex_v(arg(a, 0).unwrap_or(&Value::Null), arg(a, 1).unwrap_or(&Value::Null), arg(a, 2))
}

/// Gemeinsamer Teil von IMREAL/IMAGINARY nach den Sonderfaellen.
fn split_complex(s: &str) -> (Option<usize>, Option<usize>, bool) {
    let u: Vec<u16> = s.encode_utf16().collect();
    let find = |ch: u16, from: usize| u.iter().skip(from).position(|c| *c == ch).map(|p| p + from);
    let mut plus = find(b'+' as u16, 0);
    let mut minus = find(b'-' as u16, 0);
    if plus == Some(0) {
        plus = find(b'+' as u16, 1);
    }
    if minus == Some(0) {
        minus = find(b'-' as u16, 1);
    }
    let last = js_sub(s, u.len().saturating_sub(1), u.len());
    (plus, minus, last == "i" || last == "j")
}

fn imreal_v(v: Option<&Value>) -> Value {
    match v {
        None | Some(Value::Bool(_)) => return e(VALUE),
        Some(Value::Num(x)) if *x == 0.0 => return n(0.0),
        Some(Value::Str(s)) if s == "0" => return n(0.0),
        Some(Value::Str(s)) if ["i", "+i", "1i", "+1i", "-i", "-1i", "j", "+j", "1j", "+1j", "-j", "-1j"].contains(&s.as_str()) => return n(0.0),
        _ => {}
    }
    let s = jstr(v);
    let (plus, minus, unit) = split_complex(&s);
    let len = js_len(&s);
    let nan = |t: &str| jsnum::str_to_number(t).is_nan();
    if plus.is_some() || minus.is_some() {
        if !unit {
            return e(NUM);
        }
        let p = plus.or(minus).unwrap();
        if nan(&js_sub(&s, 0, p)) || nan(&js_sub(&s, p + 1, len - 1)) { e(NUM) } else { n(jsnum::str_to_number(&js_sub(&s, 0, p))) }
    } else if unit {
        if nan(&js_sub(&s, 0, len - 1)) { e(NUM) } else { n(0.0) }
    } else if nan(&s) {
        e(NUM)
    } else {
        Value::Str(s)
    }
}

fn imaginary_v(v: Option<&Value>) -> Value {
    match v {
        None | Some(Value::Bool(_)) => return e(VALUE),
        Some(Value::Num(x)) if *x == 0.0 => return n(0.0),
        Some(Value::Str(s)) if s == "0" => return n(0.0),
        Some(Value::Str(s)) if s == "i" || s == "j" => return n(1.0),
        _ => {}
    }
    let s = jstr(v).replacen("+i", "+1i", 1).replacen("-i", "-1i", 1).replacen("+j", "+1j", 1).replacen("-j", "-1j", 1);
    let (plus, minus, unit) = split_complex(&s);
    let len = js_len(&s);
    let nan = |t: &str| jsnum::str_to_number(t).is_nan();
    if plus.is_some() || minus.is_some() {
        if !unit {
            return e(NUM);
        }
        if let Some(p) = plus {
            if nan(&js_sub(&s, 0, p)) || nan(&js_sub(&s, p + 1, len - 1)) { e(NUM) } else { n(jsnum::str_to_number(&js_sub(&s, p + 1, len - 1))) }
        } else {
            let m = minus.unwrap();
            if nan(&js_sub(&s, 0, m)) || nan(&js_sub(&s, m + 1, len - 1)) { e(NUM) } else { n(-jsnum::str_to_number(&js_sub(&s, m + 1, len - 1))) }
        }
    } else if unit {
        let head = js_sub(&s, 0, len - 1);
        if nan(&head) { e(NUM) } else { Value::Str(head) }
    } else if nan(&s) {
        e(NUM)
    } else {
        n(0.0)
    }
}

pub fn imreal(a: &[Value]) -> Value {
    imreal_v(arg(a, 0))
}
pub fn imaginary(a: &[Value]) -> Value {
    imaginary_v(arg(a, 0))
}

/// `inumber.substring(inumber.length - 1)` → 'i' | 'j' (sonst 'i'); Nicht-Text → `#VALUE!`.
fn unit_of(v: Option<&Value>) -> Result<String, Value> {
    match v {
        Some(Value::Str(s)) => {
            let last = js_sub(s, js_len(s).saturating_sub(1), js_len(s));
            Ok(if last == "i" || last == "j" { last } else { "i".into() })
        }
        _ => Err(e(VALUE)),
    }
}

/// Letztes Zeichen (fuer IMDIV/IMSUB); Nicht-Text → `#VALUE!`.
fn last_char(v: Option<&Value>) -> Result<String, Value> {
    match v {
        Some(Value::Str(s)) => Ok(js_sub(s, js_len(s).saturating_sub(1), js_len(s))),
        _ => Err(e(VALUE)),
    }
}

/// x, y als Zahl (`Math.*` wandelt Text um).
fn parts(v: Option<&Value>) -> Result<(f64, f64, Value, Value), Value> {
    let (x, y) = (imreal_v(v), imaginary_v(v));
    if any_is_error(&[&x, &y]) {
        return Err(e(VALUE));
    }
    Ok((to_number(Some(&x)), to_number(Some(&y)), x, y))
}

macro_rules! try_v {
    ($e:expr) => {
        match $e {
            Ok(x) => x,
            Err(err) => return err,
        }
    };
}

fn imabs_v(v: Option<&Value>) -> Value {
    let (x, y, _, _) = try_v!(parts(v));
    n((x.powi(2) + y.powi(2)).sqrt())
}

pub fn imabs(a: &[Value]) -> Value {
    imabs_v(arg(a, 0))
}

fn imargument_v(v: Option<&Value>) -> Value {
    let (x, y, xv, yv) = try_v!(parts(v));
    let zero = |w: &Value| matches!(w, Value::Num(z) if *z == 0.0);
    let pos = |w: &Value| js_gt(Some(w), Some(&n(0.0)));
    let negv = |w: &Value| js_lt(Some(w), Some(&n(0.0)));
    use std::f64::consts::PI;
    if zero(&xv) && zero(&yv) {
        return e(DIV0);
    }
    if zero(&xv) && pos(&yv) {
        return n(PI / 2.0);
    }
    if zero(&xv) && negv(&yv) {
        return n(-PI / 2.0);
    }
    if zero(&yv) && pos(&xv) {
        return n(0.0);
    }
    if zero(&yv) && negv(&xv) {
        return n(-PI);
    }
    if pos(&xv) {
        n((y / x).atan())
    } else if negv(&xv) && js_ge(Some(&yv), Some(&n(0.0))) {
        n((y / x).atan() + PI)
    } else {
        n((y / x).atan() - PI)
    }
}

pub fn imargument(a: &[Value]) -> Value {
    imargument_v(arg(a, 0))
}

pub fn imconjugate(a: &[Value]) -> Value {
    let v = arg(a, 0);
    let (x, y, _, yv) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    let _ = x;
    if !matches!(yv, Value::Num(z) if z == 0.0) { complex_v(&imreal_v(v), &n(-y), Some(&Value::Str(unit))) } else { v.cloned().unwrap_or(Value::Null) }
}

fn imcos_v(v: Option<&Value>) -> Value {
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    cx((x.cos() * (y.exp() + (-y).exp())) / 2.0, (-x.sin() * (y.exp() - (-y).exp())) / 2.0, &unit)
}
fn imcosh_v(v: Option<&Value>) -> Value {
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    cx((y.cos() * (x.exp() + (-x).exp())) / 2.0, (y.sin() * (x.exp() - (-x).exp())) / 2.0, &unit)
}
fn imsin_v(v: Option<&Value>) -> Value {
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    cx((x.sin() * (y.exp() + (-y).exp())) / 2.0, (x.cos() * (y.exp() - (-y).exp())) / 2.0, &unit)
}
fn imsinh_v(v: Option<&Value>) -> Value {
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    cx((y.cos() * (x.exp() - (-x).exp())) / 2.0, (y.sin() * (x.exp() + (-x).exp())) / 2.0, &unit)
}

pub fn imcos(a: &[Value]) -> Value {
    imcos_v(arg(a, 0))
}
pub fn imcosh(a: &[Value]) -> Value {
    imcosh_v(arg(a, 0))
}
pub fn imsin(a: &[Value]) -> Value {
    imsin_v(arg(a, 0))
}
pub fn imsinh(a: &[Value]) -> Value {
    imsinh_v(arg(a, 0))
}

fn imdiv_v(v1: Option<&Value>, v2: Option<&Value>) -> Value {
    let (aa, b, _, _) = match parts(v1) {
        Ok(p) => p,
        Err(err) => return err,
    };
    let (c, d, _, _) = match parts(v2) {
        Ok(p) => p,
        Err(err) => return err,
    };
    let unit1 = try_v!(last_char(v1));
    let unit2 = try_v!(last_char(v2));
    let unit = if unit1 == "j" || unit2 == "j" { "j" } else { "i" };
    if c == 0.0 && d == 0.0 {
        return e(NUM);
    }
    let den = c * c + d * d;
    cx((aa * c + b * d) / den, (b * c - aa * d) / den, unit)
}

pub fn imdiv(a: &[Value]) -> Value {
    imdiv_v(arg(a, 0), arg(a, 1))
}

pub fn imcot(a: &[Value]) -> Value {
    let v = arg(a, 0);
    try_v!(parts(v));
    imdiv_v(Some(&imcos_v(v)), Some(&imsin_v(v)))
}

pub fn imexp(a: &[Value]) -> Value {
    let v = arg(a, 0);
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    let ex = x.exp();
    cx(ex * y.cos(), ex * y.sin(), &unit)
}

fn imlog(a: &[Value], base: f64) -> Value {
    let v = arg(a, 0);
    let (x, y, _, _) = try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    let (re, im) = ((x * x + y * y).sqrt().ln(), (y / x).atan());
    if base == 0.0 { cx(re, im, &unit) } else { cx(re / base.ln(), im / base.ln(), &unit) }
}

pub fn imln(a: &[Value]) -> Value {
    imlog(a, 0.0)
}
pub fn imlog10(a: &[Value]) -> Value {
    imlog(a, 10.0)
}
pub fn imlog2(a: &[Value]) -> Value {
    imlog(a, 2.0)
}

pub fn impower(a: &[Value]) -> Value {
    let v = arg(a, 0);
    let number = parse_number(arg(a, 1));
    let parts_ok = parts(v);
    let (Ok(number), Ok(_)) = (number, &parts_ok) else { return e(VALUE) };
    let unit = try_v!(unit_of(v));
    let p = jsnum::math_pow(to_number(Some(&imabs_v(v))), number);
    let t = to_number(Some(&imargument_v(v)));
    cx(p * (number * t).cos(), p * (number * t).sin(), &unit)
}

pub fn improduct(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(VALUE);
    }
    let mut result = a[0].clone();
    for item in &a[1..] {
        let (x, y) = (imreal_v(Some(&result)), imaginary_v(Some(&result)));
        let (c, d) = (imreal_v(Some(item)), imaginary_v(Some(item)));
        if any_is_error(&[&x, &y, &c, &d]) {
            return e(VALUE);
        }
        let (x, y, c, d) = (to_number(Some(&x)), to_number(Some(&y)), to_number(Some(&c)), to_number(Some(&d)));
        result = complex_v(&n(x * c - y * d), &n(x * d + y * c), None);
    }
    result
}

pub fn imsec(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if matches!(v, Some(Value::Bool(_))) {
        return e(VALUE);
    }
    try_v!(parts(v));
    imdiv_v(Some(&Value::Str("1".into())), Some(&imcos_v(v)))
}

pub fn imsech(a: &[Value]) -> Value {
    let v = arg(a, 0);
    try_v!(parts(v));
    imdiv_v(Some(&Value::Str("1".into())), Some(&imcosh_v(v)))
}

pub fn imcsc(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if matches!(v, Some(Value::Bool(_))) {
        return e(VALUE);
    }
    if parts(v).is_err() {
        return e(NUM);
    }
    imdiv_v(Some(&Value::Str("1".into())), Some(&imsin_v(v)))
}

pub fn imcsch(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if matches!(v, Some(Value::Bool(_))) {
        return e(VALUE);
    }
    if parts(v).is_err() {
        return e(NUM);
    }
    imdiv_v(Some(&Value::Str("1".into())), Some(&imsinh_v(v)))
}

pub fn imsqrt(a: &[Value]) -> Value {
    let v = arg(a, 0);
    try_v!(parts(v));
    let unit = try_v!(unit_of(v));
    let s = to_number(Some(&imabs_v(v))).sqrt();
    let t = to_number(Some(&imargument_v(v)));
    cx(s * (t / 2.0).cos(), s * (t / 2.0).sin(), &unit)
}

pub fn imsub(a: &[Value]) -> Value {
    let (v1, v2) = (arg(a, 0), arg(a, 1));
    let (x, y, _, _) = match parts(v1) {
        Ok(p) => p,
        Err(err) => return err,
    };
    let (c, d, _, _) = match parts(v2) {
        Ok(p) => p,
        Err(err) => return err,
    };
    let unit1 = try_v!(last_char(v1));
    let unit2 = try_v!(last_char(v2));
    let unit = if unit1 == "j" || unit2 == "j" { "j" } else { "i" };
    cx(x - c, y - d, unit)
}

pub fn imsum(a: &[Value]) -> Value {
    if a.is_empty() {
        return e(VALUE);
    }
    let (mut re, mut im) = (0.0, 0.0);
    for v in flatten(a) {
        // unaeres Plus: Fehler werden NaN, nie Fehlerwert
        re += to_number(Some(&imreal_v(Some(&v))));
        im += to_number(Some(&imaginary_v(Some(&v))));
    }
    cx(re, im, "i")
}

pub fn imtan(a: &[Value]) -> Value {
    let v = arg(a, 0);
    if matches!(v, Some(Value::Bool(_))) {
        return e(VALUE);
    }
    try_v!(parts(v));
    imdiv_v(Some(&imsin_v(v)), Some(&imcos_v(v)))
}
