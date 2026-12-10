//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "statistical" (mit jStat 1.9).

use super::jstat;
use super::math;
use super::*;

const SQRT2PI: f64 = 2.5066282746310002;

/// `parseNumberArray(flatten(x))`
fn arr(a: &[Value], i: usize) -> Result<Vec<f64>, Value> {
    parse_number_array(&flatten1(arg(a, i)))
}

/// `flatten(arguments).filter(isDefined)`
fn defined(a: &[Value]) -> Vec<Value> {
    flatten(a).into_iter().filter(|v| !v.is_null()).collect()
}

/// Wert nur, wenn `typeof x === 'number'`.
fn rawn(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Num(x)) => Some(*x),
        _ => None,
    }
}

fn lt(v: Option<&Value>, x: f64) -> bool {
    js_lt(v, Some(&n(x)))
}
fn gt(v: Option<&Value>, x: f64) -> bool {
    js_gt(v, Some(&n(x)))
}
fn le(v: Option<&Value>, x: f64) -> bool {
    js_le(v, Some(&n(x)))
}

/// `cleanFloat`
fn clean_float(x: f64) -> f64 {
    jsnum::math_round(x * 1e14) / 1e14
}

fn nums(list: Vec<f64>) -> Value {
    Value::Arr(list.into_iter().map(n).collect())
}

/// `COMBIN(a, b)` als Zahl (Fehler → NaN wie bei Rechnung mit einem Fehlerobjekt).
fn combin_num(a: f64, b: f64) -> f64 {
    if a < b {
        return f64::NAN;
    }
    math::combin_f(a, b)
}

pub fn avedev(a: &[Value]) -> Value {
    let d = defined(a);
    if d.is_empty() {
        return e(NUM);
    }
    let range = match parse_number_array(&d) {
        Ok(r) => r,
        Err(x) => return x,
    };
    let m = jstat::mean(&range);
    let dev: Vec<f64> = range.iter().map(|x| (x - m).abs()).collect();
    n(jstat::sum(&dev) / range.len() as f64)
}

pub fn average(a: &[Value]) -> Value {
    let d = defined(a);
    if d.is_empty() {
        return e(DIV0);
    }
    if let Some(err) = any_error(&d) {
        return err;
    }
    let range = numbers(&d);
    let mut s = 0.0;
    let mut c = 0.0;
    for x in &range {
        s += x;
        c += 1.0;
    }
    let r = s / c;
    if r.is_nan() { e(NUM) } else { n(r) }
}

fn averagea_f(d: &[Value]) -> Result<f64, Value> {
    if d.is_empty() {
        return Err(e(DIV0));
    }
    if let Some(err) = any_error(d) {
        return Err(err);
    }
    let mut s = 0.0;
    let mut c = 0.0;
    for el in d {
        match el {
            Value::Num(x) => s += x,
            Value::Bool(true) => s += 1.0,
            _ => {}
        }
        if !el.is_null() {
            c += 1.0;
        }
    }
    let r = s / c;
    if r.is_nan() { Err(e(NUM)) } else { Ok(r) }
}

pub fn averagea(a: &[Value]) -> Value {
    match averagea_f(&defined(a)) {
        Ok(x) => n(x),
        Err(v) => v,
    }
}

pub fn averageif(a: &[Value]) -> Value {
    if a.len() <= 1 {
        return e(NA);
    }
    let avg = or_falsy(arg(a, 2), a[0].clone());
    let d: Vec<Value> = flatten1(Some(&avg)).into_iter().filter(|v| !v.is_null()).collect();
    let avg = parse_number_array(&d);
    let range = flatten1(arg(a, 0));
    let avg = match avg {
        Ok(x) => x,
        Err(v) => return v,
    };
    let crit = arg(a, 1);
    let wild = matches!(crit, None) || matches!(crit, Some(Value::Str(s)) if s == "*");
    let c = parse_criteria(crit);
    let (mut res, mut cnt) = (0.0, 0.0);
    for (i, v) in range.iter().enumerate() {
        if wild || criteria_match(Some(v), &c) {
            res += avg.get(i).copied().unwrap_or(f64::NAN);
            cnt += 1.0;
        }
    }
    n(res / cnt)
}

pub fn averageifs(a: &[Value]) -> Value {
    match apply_criteria(a) {
        Ok(v) => {
            let s = v.iter().fold(0.0, |s, x| s + x);
            let avg = s / v.len() as f64;
            n(if avg.is_nan() { 0.0 } else { avg })
        }
        // Error.reduce → TypeError
        Err(_) => e(VALUE),
    }
}

pub fn beta_dist(a: &[Value]) -> Value {
    if a.len() < 4 {
        return e(VALUE);
    }
    let lo = or_undef(arg(a, 4), n(0.0));
    let hi = or_undef(arg(a, 5), n(1.0));
    let args = [arg(a, 0).cloned().unwrap_or(Value::Null), a[1].clone(), a[2].clone(), lo, hi];
    let v = match nums_or_value(&args, &[0, 1, 2, 3, 4]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let x = (v[0] - v[3]) / (v[4] - v[3]);
    n(if truthy(arg(a, 3)) { jstat::beta_cdf(x, v[1], v[2]) } else { jstat::beta_pdf(x, v[1], v[2]) })
}

pub fn beta_inv(a: &[Value]) -> Value {
    let mut args: Vec<Value> = (0..3).map(|i| arg(a, i).cloned().unwrap_or(Value::Null)).collect();
    args.push(or_undef(arg(a, 3), n(0.0)));
    args.push(or_undef(arg(a, 4), n(1.0)));
    // fehlende Argumente: parseNumber(undefined) → 0 wie Null
    match nums_or_value(&args, &[0, 1, 2, 3, 4]) {
        Ok(v) => n(jstat::ibetainv(v[0], v[1], v[2]) * (v[4] - v[3]) + v[3]),
        Err(x) => x,
    }
}

pub fn binom_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2, 3]) {
        Ok(v) => {
            let cum = v[3] != 0.0 && !v[3].is_nan();
            n(if cum { jstat::binomial_cdf(v[0], v[1], v[2]) } else { jstat::binomial_pdf(v[0], v[1], v[2]) })
        }
        Err(x) => x,
    }
}

pub fn binom_dist_range(a: &[Value]) -> Value {
    let s2 = or_undef(arg(a, 3), arg(a, 2).cloned().unwrap_or(Value::Null));
    let args = [arg(a, 0).cloned().unwrap_or(Value::Null), arg(a, 1).cloned().unwrap_or(Value::Null), arg(a, 2).cloned().unwrap_or(Value::Null), s2];
    let v = match nums_or_value(&args, &[0, 1, 2, 3]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (t, p) = (v[0], v[1]);
    let mut r = 0.0;
    let mut i = v[2];
    while i <= v[3] {
        r += combin_num(t, i) * jsnum::math_pow(p, i) * jsnum::math_pow(1.0 - p, t - i);
        i += 1.0;
    }
    n(r)
}

pub fn binom_inv(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let mut x = 0.0;
    while x <= v[0] {
        if jstat::binomial_cdf(x, v[0], v[1]) >= v[2] {
            return n(x);
        }
        x += 1.0;
    }
    Value::Null
}

pub fn chisq_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(if truthy(arg(a, 2)) { jstat::chisquare_cdf(v[0], v[1]) } else { jstat::chisquare_pdf(v[0], v[1]) }),
        Err(x) => x,
    }
}

pub fn chisq_dist_rt(a: &[Value]) -> Value {
    let (x, d) = (arg(a, 0), arg(a, 1));
    if !truthy(x) || !truthy(d) {
        return e(NA);
    }
    if lt(x, 1.0) || gt(d, 1e10) {
        return e(NUM);
    }
    match (rawn(x), rawn(d)) {
        (Some(x), Some(d)) => n(1.0 - jstat::chisquare_cdf(x, d)),
        _ => e(VALUE),
    }
}

pub fn chisq_inv(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(jstat::chisquare_inv(v[0], v[1])),
        Err(x) => x,
    }
}

pub fn chisq_inv_rt(a: &[Value]) -> Value {
    let (p, d) = (arg(a, 0), arg(a, 1));
    if !truthy(p) || !truthy(d) {
        return e(NA);
    }
    if lt(p, 0.0) || gt(p, 1.0) || lt(d, 1.0) || gt(d, 1e10) {
        return e(NUM);
    }
    match (rawn(p), rawn(d)) {
        (Some(p), Some(d)) => n(jstat::chisquare_inv(1.0 - p, d)),
        _ => e(VALUE),
    }
}

/// `x.length` fuer Arrays und Texte.
fn js_len(v: Option<&Value>) -> Option<usize> {
    match v {
        Some(Value::Arr(x)) => Some(x.len()),
        Some(Value::Str(s)) => Some(s.encode_utf16().count()),
        _ => None,
    }
}

pub fn chisq_test(a: &[Value]) -> Value {
    if a.len() != 2 {
        return e(NA);
    }
    let (Value::Arr(act), Value::Arr(exp)) = (&a[0], &a[1]) else { return e(VALUE) };
    if act.len() != exp.len() {
        return e(VALUE);
    }
    if truthy(act.first()) && truthy(exp.first()) && js_len(act.first()) != js_len(exp.first()) {
        return e(VALUE);
    }
    let row = act.len();
    let to2 = |m: &Vec<Value>| -> Vec<Value> { m.iter().map(|r| if let Value::Arr(_) = r { r.clone() } else { Value::Arr(vec![r.clone()]) }).collect() };
    let (act, exp) = (to2(act), to2(exp));
    let Some(first) = act.first() else { return e(VALUE) }; // actual_range[0].length auf undefined → TypeError
    let col = js_len(Some(first)).unwrap_or(0);
    let dof = if col == 1 { row as f64 - 1.0 } else { (row as f64 - 1.0) * (col as f64 - 1.0) };
    let cell = |m: &Vec<Value>, i: usize, j: usize| -> f64 {
        match &m[i] {
            Value::Arr(r) => to_number(r.get(j)),
            _ => f64::NAN,
        }
    };
    let mut xsqr = 0.0;
    for i in 0..row {
        for j in 0..col {
            let (x, y) = (cell(&act, i, j), cell(&exp, i, j));
            xsqr += jsnum::math_pow(x - y, 2.0) / y;
        }
    }
    let chi = |xsqr: f64, dof: f64| -> f64 {
        let mut p = (-0.5 * xsqr).exp();
        if dof % 2.0 == 1.0 {
            p *= (2.0 * xsqr / std::f64::consts::PI).sqrt();
        }
        let mut k = dof;
        while k >= 2.0 {
            p = p * xsqr / k;
            k -= 2.0;
        }
        let mut t = p;
        let mut aa = dof;
        let mut guard = 0;
        while t > 0.0000000001 * p && guard < 10_000_000 {
            aa += 2.0;
            t = t * xsqr / aa;
            p += t;
            guard += 1;
        }
        1.0 - p
    };
    n(jsnum::math_round(chi(xsqr, dof) * 1000000.0) / 1000000.0)
}

pub fn confidence_norm(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(jstat::normalci(1.0, v[0], v[1], v[2])[1] - 1.0),
        Err(x) => x,
    }
}

pub fn confidence_t(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(jstat::tci(1.0, v[0], v[1], v[2])[1] - 1.0),
        Err(x) => x,
    }
}

pub fn correl(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(x), Ok(y)) => n(jstat::corrcoeff(&x, &y)),
        _ => e(VALUE),
    }
}

pub fn count(a: &[Value]) -> Value {
    n(numbers(&flatten(a)).len() as f64)
}

fn countblank_list(r: &[Value]) -> usize {
    r.iter().filter(|v| matches!(v, Value::Null) || matches!(v, Value::Str(s) if s.is_empty())).count()
}

pub fn counta(a: &[Value]) -> Value {
    let f = flatten(a);
    n((f.len() - countblank_list(&f)) as f64)
}

pub fn countblank(a: &[Value]) -> Value {
    n(countblank_list(&flatten(a)) as f64)
}

pub fn countif(a: &[Value]) -> Value {
    let range = flatten1(arg(a, 0));
    let crit = arg(a, 1);
    if crit.is_none() || matches!(crit, Some(Value::Str(s)) if s == "*") {
        return n(range.len() as f64);
    }
    let c = parse_criteria(crit);
    n(range.iter().filter(|v| criteria_match(Some(v), &c)).count() as f64)
}

pub fn countifs(a: &[Value]) -> Value {
    let mut results = vec![true; flatten1(arg(a, 0)).len()];
    let mut i = 0;
    while i < a.len() {
        let range = flatten1(arg(a, i));
        let crit = arg(a, i + 1);
        let wild = crit.is_none() || matches!(crit, Some(Value::Str(s)) if s == "*");
        if !wild {
            let c = parse_criteria(crit);
            for (j, v) in range.iter().enumerate() {
                if j < results.len() {
                    results[j] = results[j] && criteria_match(Some(v), &c);
                }
            }
        }
        i += 2;
    }
    n(results.iter().filter(|x| **x).count() as f64)
}

pub fn covariance_p(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(x), Ok(y)) => {
            let (m1, m2) = (jstat::mean(&x), jstat::mean(&y));
            let mut r = 0.0;
            for i in 0..x.len() {
                r += (x[i] - m1) * (y.get(i).copied().unwrap_or(f64::NAN) - m2);
            }
            n(r / x.len() as f64)
        }
        _ => e(VALUE),
    }
}

pub fn covariance_s(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(x), Ok(y)) => n(jstat::covariance(&x, &y)),
        _ => e(VALUE),
    }
}

pub fn devsq(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let m = jstat::mean(&r);
            n(r.iter().fold(0.0, |s, x| s + jsnum::math_pow(x - m, 2.0)))
        }
        Err(x) => x,
    }
}

pub fn expon_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(if truthy(arg(a, 2)) { jstat::exponential_cdf(v[0], v[1]) } else { jstat::exponential_pdf(v[0], v[1]) }),
        Err(x) => x,
    }
}

pub fn f_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(if truthy(arg(a, 3)) { jstat::central_f_cdf(v[0], v[1], v[2]) } else { jstat::central_f_pdf(v[0], v[1], v[2]) }),
        Err(x) => x,
    }
}

pub fn f_dist_rt(a: &[Value]) -> Value {
    if a.len() != 3 {
        return e(NA);
    }
    let (x, d1, d2) = (arg(a, 0), arg(a, 1), arg(a, 2));
    if lt(x, 0.0) || lt(d1, 1.0) || lt(d2, 1.0) {
        return e(NUM);
    }
    match (rawn(x), rawn(d1), rawn(d2)) {
        (Some(x), Some(d1), Some(d2)) => n(1.0 - jstat::central_f_cdf(x, d1, d2)),
        _ => e(VALUE),
    }
}

pub fn f_inv(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => {
            if v[0] <= 0.0 || v[0] > 1.0 {
                return e(NUM);
            }
            n(jstat::central_f_inv(v[0], v[1], v[2]))
        }
        Err(x) => x,
    }
}

pub fn f_inv_rt(a: &[Value]) -> Value {
    if a.len() != 3 {
        return e(NA);
    }
    let (p, d1, d2) = (arg(a, 0), arg(a, 1), arg(a, 2));
    if lt(p, 0.0) || gt(p, 1.0) || lt(d1, 1.0) || gt(d1, 1e10) || lt(d2, 1.0) || gt(d2, 1e10) {
        return e(NUM);
    }
    match (rawn(p), rawn(d1), rawn(d2)) {
        (Some(p), Some(d1), Some(d2)) => n(jstat::central_f_inv(1.0 - p, d1, d2)),
        _ => e(VALUE),
    }
}

pub fn f_test(a: &[Value]) -> Value {
    let (x, y) = (arg(a, 0), arg(a, 1));
    if !truthy(x) || !truthy(y) {
        return e(NA);
    }
    let (Some(Value::Arr(x)), Some(Value::Arr(y))) = (x, y) else { return e(NA) };
    if x.len() < 2 || y.len() < 2 {
        return e(DIV0);
    }
    let ss = |vals: &Vec<Value>, m: f64| vals.iter().fold(0.0, |s, v| s + jsnum::math_pow(to_number(Some(v)) - m, 2.0));
    let sum_n = |v: &Vec<Value>| match math::sum(v) {
        Value::Num(s) => s,
        _ => f64::NAN,
    };
    let x1 = sum_n(x) / x.len() as f64;
    let x2 = sum_n(y) / y.len() as f64;
    let s1 = ss(x, x1) / (x.len() as f64 - 1.0);
    let s2 = ss(y, x2) / (y.len() as f64 - 1.0);
    n(s1 / s2)
}

pub fn fisher(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(x) => n(((1.0 + x) / (1.0 - x)).ln() / 2.0),
        Err(v) => v,
    }
}

pub fn fisherinv(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(y) => {
            let e2 = (2.0 * y).exp();
            n((e2 - 1.0) / (e2 + 1.0))
        }
        Err(v) => v,
    }
}

fn forecast_f(x: f64, ys: &[f64], xs: &[f64]) -> f64 {
    let (xm, ym) = (jstat::mean(xs), jstat::mean(ys));
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..xs.len() {
        let y = ys.get(i).copied().unwrap_or(f64::NAN);
        num += (xs[i] - xm) * (y - ym);
        den += jsnum::math_pow(xs[i] - xm, 2.0);
    }
    let b = num / den;
    let aa = ym - b * xm;
    aa + b * x
}

pub fn forecast(a: &[Value]) -> Value {
    match (parse_number(arg(a, 0)), arr(a, 1), arr(a, 2)) {
        (Ok(x), Ok(ys), Ok(xs)) => n(forecast_f(x, &ys, &xs)),
        _ => e(VALUE),
    }
}

pub fn frequency(a: &[Value]) -> Value {
    let (Ok(d), Ok(bins)) = (arr(a, 0), arr(a, 1)) else { return e(VALUE) };
    let b = bins.len();
    let mut r = vec![0.0; b + 1];
    for (i, ri) in r.iter_mut().enumerate() {
        for &x in &d {
            if i == 0 {
                if x <= bins[0] {
                    *ri += 1.0;
                }
            } else if i < b {
                if x > bins[i - 1] && x <= bins[i] {
                    *ri += 1.0;
                }
            } else if x > bins[b - 1] {
                *ri += 1.0;
            }
        }
    }
    nums(r)
}

pub fn gamma(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(x) => {
            if x == 0.0 {
                return e(NUM);
            }
            if jsnum::parse_int(&jsnum::num_to_string(x)) == x && x < 0.0 {
                return e(NUM);
            }
            n(jstat::gammafn(x))
        }
        Err(v) => v,
    }
}

pub fn gamma_dist(a: &[Value]) -> Value {
    if a.len() != 4 {
        return e(NA);
    }
    let (x, al, be) = (arg(a, 0), arg(a, 1), arg(a, 2));
    if lt(x, 0.0) || le(al, 0.0) || le(be, 0.0) {
        return e(VALUE);
    }
    match (rawn(x), rawn(al), rawn(be)) {
        (Some(x), Some(al), Some(be)) => n(if truthy(arg(a, 3)) { jstat::gamma_cdf(x, al, be) } else { jstat::gamma_pdf(x, al, be) }),
        _ => e(VALUE),
    }
}

pub fn gamma_inv(a: &[Value]) -> Value {
    if a.len() != 3 {
        return e(NA);
    }
    let (p, al, be) = (arg(a, 0), arg(a, 1), arg(a, 2));
    if lt(p, 0.0) || gt(p, 1.0) || le(al, 0.0) || le(be, 0.0) {
        return e(NUM);
    }
    match (rawn(p), rawn(al), rawn(be)) {
        (Some(p), Some(al), Some(be)) => n(jstat::gamma_inv(p, al, be)),
        _ => e(VALUE),
    }
}

pub fn gammaln(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(x) => n(jstat::gammaln(x)),
        Err(v) => v,
    }
}

pub fn gammaln_precise(a: &[Value]) -> Value {
    if a.len() != 1 {
        return e(NA);
    }
    if le(arg(a, 0), 0.0) {
        return e(NUM);
    }
    match rawn(arg(a, 0)) {
        Some(x) => n(jstat::gammaln(x)),
        None => e(VALUE),
    }
}

pub fn gauss(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(z) => n(jstat::normal_cdf(z, 0.0, 1.0) - 0.5),
        Err(v) => v,
    }
}

pub fn geomean(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => n(jstat::geomean(&r)),
        Err(v) => v,
    }
}

pub fn growth(a: &[Value]) -> Value {
    let ky = match arr(a, 0) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let kx_v = match arg(a, 1) {
        None => Value::Arr((1..=ky.len()).map(|i| n(i as f64)).collect()),
        Some(v) => v.clone(),
    };
    let nx_v = arg(a, 2).cloned().unwrap_or_else(|| kx_v.clone());
    let (Ok(kx), Ok(nx)) = (parse_number_array(&flatten1(Some(&kx_v))), parse_number_array(&flatten1(Some(&nx_v)))) else { return e(VALUE) };
    let use_const = match arg(a, 3) {
        None => true,
        v => truthy(v),
    };
    let nn = ky.len() as f64;
    let (mut ax, mut ay, mut axy, mut axx) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..ky.len() {
        let x = kx.get(i).copied().unwrap_or(f64::NAN);
        let y = ky[i].ln();
        ax += x;
        ay += y;
        axy += x * y;
        axx += x * x;
    }
    ax /= nn;
    ay /= nn;
    axy /= nn;
    axx /= nn;
    let (beta, alpha) = if use_const {
        let b = (axy - ax * ay) / (axx - ax * ax);
        (b, ay - b * ax)
    } else {
        (axy / axx, 0.0)
    };
    nums(nx.iter().map(|x| (alpha + beta * x).exp()).collect())
}

pub fn harmean(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let den = r.iter().fold(0.0, |s, x| s + 1.0 / x);
            n(r.len() as f64 / den)
        }
        Err(v) => v,
    }
}

pub fn hypgeom_dist(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2, 3]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let pdf = |x: f64, nn: f64, m: f64, big: f64| combin_num(m, x) * combin_num(big - m, nn - x) / combin_num(big, nn);
    if truthy(arg(a, 4)) {
        let mut r = 0.0;
        let mut i = 0.0;
        while i <= v[0] {
            r += pdf(i, v[1], v[2], v[3]);
            i += 1.0;
        }
        n(r)
    } else {
        n(pdf(v[0], v[1], v[2], v[3]))
    }
}

/// `parseNumberArray(x)` ohne `flatten` (Zeilen werden ueber ToNumber gelesen).
fn arr_noflat(v: Option<&Value>) -> Result<Vec<f64>, Value> {
    match v {
        Some(Value::Arr(x)) => parse_number_array(x),
        None | Some(Value::Null) => Err(e(VALUE)),
        Some(other) => parse_number_array(std::slice::from_ref(other)),
    }
}

pub fn intercept(a: &[Value]) -> Value {
    let (Ok(ky), Ok(kx)) = (arr_noflat(arg(a, 0)), arr_noflat(arg(a, 1))) else { return e(VALUE) };
    if ky.len() != kx.len() {
        return e(NA);
    }
    n(forecast_f(0.0, &ky, &kx))
}

pub fn kurt(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let m = jstat::mean(&r);
            let nn = r.len() as f64;
            let mut sigma = r.iter().fold(0.0, |s, x| s + jsnum::math_pow(x - m, 4.0));
            sigma /= jsnum::math_pow(jstat::stdev(&r, true), 4.0);
            n((nn * (nn + 1.0)) / ((nn - 1.0) * (nn - 2.0) * (nn - 3.0)) * sigma - (3.0 * (nn - 1.0) * (nn - 1.0)) / ((nn - 2.0) * (nn - 3.0)))
        }
        Err(v) => v,
    }
}

/// `array[k - 1]` (undefined bei nicht-ganzzahligem/fehlendem Index)
fn idx(list: &[f64], k: f64) -> Value {
    let i = k - 1.0;
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < list.len() {
        n(list[i as usize])
    } else {
        Value::Null
    }
}

pub fn large(a: &[Value]) -> Value {
    let list = match apply_list(arg(a, 0)) {
        Ok(l) => l,
        Err(x) => return x,
    };
    if let Some(err) = any_error(&list) {
        return err;
    }
    if let Some(k @ Value::Err(_)) = arg(a, 1) {
        return k.clone();
    }
    let mut array = numbers(&flatten1(arg(a, 0)));
    let k = parse_number(arg(a, 1));
    let kf = match &k {
        Ok(x) => *x,
        Err(_) => f64::NAN,
    };
    if kf < 0.0 || (array.len() as f64) < kf {
        return e(VALUE);
    }
    sort_desc(&mut array);
    idx(&array, kf)
}

fn linest_f(ky: &[f64], kx: &[f64]) -> (f64, f64) {
    let (ym, xm) = (jstat::mean(ky), jstat::mean(kx));
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..kx.len() {
        num += (kx[i] - xm) * (ky.get(i).copied().unwrap_or(f64::NAN) - ym);
        den += jsnum::math_pow(kx[i] - xm, 2.0);
    }
    let m = num / den;
    (m, ym - m * xm)
}

pub fn linest(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(y), Ok(x)) => {
            let (m, b) = linest_f(&y, &x);
            nums(vec![m, b])
        }
        _ => e(VALUE),
    }
}

pub fn logest(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(y), Ok(x)) => {
            if y.len() != x.len() {
                return e(VALUE);
            }
            let y: Vec<f64> = y.iter().map(|v| v.ln()).collect();
            let (m, b) = linest_f(&y, &x);
            nums(vec![jsnum::math_round(m.exp() * 1000000.0) / 1000000.0, jsnum::math_round(b.exp() * 1000000.0) / 1000000.0])
        }
        _ => e(VALUE),
    }
}

pub fn lognorm_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(if truthy(arg(a, 3)) { jstat::lognormal_cdf(v[0], v[1], v[2]) } else { jstat::lognormal_pdf(v[0], v[1], v[2]) }),
        Err(x) => x,
    }
}

pub fn lognorm_inv(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(jstat::lognormal_inv(v[0], v[1], v[2])),
        Err(x) => x,
    }
}

pub fn max(a: &[Value]) -> Value {
    let f = flatten(a);
    if let Some(err) = any_error(&f) {
        return err;
    }
    let r = numbers(&f);
    n(if r.is_empty() { 0.0 } else { math_max(&r) })
}

/// Werte fuer MAXA/MINA: `arrayValuesToNumbers` und null → 0.
fn a_values(f: &[Value]) -> Vec<f64> {
    array_values_to_numbers(f).iter().map(|v| if v.is_null() { 0.0 } else { to_number(Some(v)) }).collect()
}

pub fn maxa(a: &[Value]) -> Value {
    let f = flatten(a);
    if let Some(err) = any_error(&f) {
        return err;
    }
    let r = a_values(&f);
    n(if r.is_empty() { 0.0 } else { math_max(&r) })
}

pub fn maxifs(a: &[Value]) -> Value {
    match apply_criteria(a) {
        Ok(v) => n(if v.is_empty() { 0.0 } else { math_max(&v) }),
        // Math.max.apply(Math, Fehlerobjekt) → -Infinity
        Err(_) => n(f64::NEG_INFINITY),
    }
}

pub fn median(a: &[Value]) -> Value {
    let f = flatten(a);
    if let Some(err) = any_error(&f) {
        return err;
    }
    // jStat.median: Sortierung mit a - b (null zaehlt als 0), Mittelwert der Mitte
    let mut r = array_values_to_numbers(&f);
    if r.is_empty() {
        return e(NUM);
    }
    let key = |v: &Value| if let Value::Num(x) = v { *x } else { 0.0 };
    r.sort_by(|x, y| key(x).partial_cmp(&key(y)).unwrap_or(std::cmp::Ordering::Equal));
    let len = r.len();
    if len % 2 == 0 {
        let res = (key(&r[len / 2 - 1]) + key(&r[len / 2])) / 2.0;
        if res.is_nan() { e(NUM) } else { n(res) }
    } else {
        match &r[len / 2] {
            Value::Num(x) if x.is_nan() => e(NUM),
            other => other.clone(),
        }
    }
}

pub fn min(a: &[Value]) -> Value {
    let f = flatten(a);
    if let Some(err) = any_error(&f) {
        return err;
    }
    let r = numbers(&f);
    n(if r.is_empty() { 0.0 } else { math_min(&r) })
}

pub fn mina(a: &[Value]) -> Value {
    let f = flatten(a);
    if let Some(err) = any_error(&f) {
        return err;
    }
    let r = a_values(&f);
    n(if r.is_empty() { 0.0 } else { math_min(&r) })
}

pub fn minifs(a: &[Value]) -> Value {
    match apply_criteria(a) {
        Ok(v) => n(if v.is_empty() { 0.0 } else { math_min(&v) }),
        Err(_) => n(f64::INFINITY),
    }
}

fn mode_mult_f(range: &[f64]) -> Vec<f64> {
    let mut count: Vec<(String, usize)> = Vec::new();
    let mut max_items: Vec<f64> = Vec::new();
    let mut max = 0;
    for &x in range {
        let k = jsnum::num_to_string(x);
        let c = match count.iter_mut().find(|(kk, _)| *kk == k) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                count.push((k, 1));
                1
            }
        };
        if c > max {
            max = c;
            max_items.clear();
        }
        if c == max {
            max_items.push(x);
        }
    }
    max_items
}

pub fn mode_mult(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => nums(mode_mult_f(&r)),
        Err(v) => v,
    }
}

pub fn mode_sngl(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let mut m = mode_mult_f(&r);
            sort_asc(&mut m);
            m.first().map(|x| n(*x)).unwrap_or(Value::Null)
        }
        Err(v) => v,
    }
}

pub fn negbinom_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(if truthy(arg(a, 3)) { jstat::negbin_cdf(v[0], v[1], v[2]) } else { jstat::negbin_pdf(v[0], v[1], v[2]) }),
        Err(x) => x,
    }
}

pub fn norm_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => {
            if v[2] <= 0.0 {
                return e(NUM);
            }
            n(if truthy(arg(a, 3)) { jstat::normal_cdf(v[0], v[1], v[2]) } else { jstat::normal_pdf(v[0], v[1], v[2]) })
        }
        Err(x) => x,
    }
}

pub fn norm_inv(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n(jstat::normal_inv(v[0], v[1], v[2])),
        Err(x) => x,
    }
}

pub fn norm_s_dist(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(z) => n(if truthy(arg(a, 1)) { jstat::normal_cdf(z, 0.0, 1.0) } else { jstat::normal_pdf(z, 0.0, 1.0) }),
        Err(_) => e(VALUE),
    }
}

pub fn norm_s_inv(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(p) => n(jstat::normal_inv(p, 0.0, 1.0)),
        Err(_) => e(VALUE),
    }
}

fn pearson_f(x: &[f64], y: &[f64]) -> f64 {
    let (xm, ym) = (jstat::mean(x), jstat::mean(y));
    let (mut num, mut d1, mut d2) = (0.0, 0.0, 0.0);
    for i in 0..x.len() {
        let yi = y.get(i).copied().unwrap_or(f64::NAN);
        num += (x[i] - xm) * (yi - ym);
        d1 += jsnum::math_pow(x[i] - xm, 2.0);
        d2 += jsnum::math_pow(yi - ym, 2.0);
    }
    num / (d1 * d2).sqrt()
}

pub fn pearson(a: &[Value]) -> Value {
    match (arr(a, 1), arr(a, 0)) {
        (Ok(y), Ok(x)) => n(pearson_f(&x, &y)),
        _ => e(VALUE),
    }
}

fn at(list: &[f64], i: f64) -> f64 {
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < list.len() { list[i as usize] } else { f64::NAN }
}

fn percentile_exc_f(mut array: Vec<f64>, k: f64) -> Value {
    sort_asc(&mut array);
    let nn = array.len() as f64;
    if k < 1.0 / (nn + 1.0) || k > 1.0 - 1.0 / (nn + 1.0) {
        return e(NUM);
    }
    let l = k * (nn + 1.0) - 1.0;
    let fl = l.floor();
    n(clean_float(if l == fl { at(&array, l) } else { at(&array, fl) + (l - fl) * (at(&array, fl + 1.0) - at(&array, fl)) }))
}

fn percentile_inc_f(mut array: Vec<f64>, k: f64) -> Value {
    sort_asc(&mut array);
    let nn = array.len() as f64;
    let l = k * (nn - 1.0);
    let fl = l.floor();
    n(clean_float(if l == fl { at(&array, l) } else { at(&array, fl) + (l - fl) * (at(&array, fl + 1.0) - at(&array, fl)) }))
}

pub fn percentile_exc(a: &[Value]) -> Value {
    match (arr(a, 0), parse_number(arg(a, 1))) {
        (Ok(x), Ok(k)) => percentile_exc_f(x, k),
        _ => e(VALUE),
    }
}

pub fn percentile_inc(a: &[Value]) -> Value {
    match (arr(a, 0), parse_number(arg(a, 1))) {
        (Ok(x), Ok(k)) => percentile_inc_f(x, k),
        _ => e(VALUE),
    }
}

fn percentrank(a: &[Value], exc: bool) -> Value {
    let sig = or_undef(arg(a, 2), n(3.0));
    let (Ok(mut array), Ok(x), Ok(sig)) = (arr(a, 0), parse_number(arg(a, 1)), parse_number(Some(&sig))) else { return e(VALUE) };
    sort_asc(&mut array);
    let mut uniques: Vec<f64> = Vec::new();
    for &v in &array {
        if !uniques.iter().any(|u| *u == v) {
            uniques.push(v);
        }
    }
    let nn = array.len() as f64;
    let m = uniques.len();
    let power = jsnum::math_pow(10.0, sig);
    let index_of = |v: f64| array.iter().position(|x| *x == v).map(|p| p as f64).unwrap_or(-1.0);
    let (off, div) = if exc { (1.0, nn + 1.0) } else { (0.0, nn - 1.0) };
    let mut result = 0.0;
    let mut i = 0;
    while i < m {
        let u = uniques[i];
        let next = uniques.get(i + 1).copied().unwrap_or(f64::NAN);
        if x == u {
            result = (index_of(u) + off) / div;
            break;
        } else if x >= u && (x < next || i == m - 1) {
            result = (index_of(u) + off + (x - u) / (next - u)) / div;
            break;
        }
        i += 1;
    }
    n((result * power).floor() / power)
}

pub fn percentrank_exc(a: &[Value]) -> Value {
    percentrank(a, true)
}
pub fn percentrank_inc(a: &[Value]) -> Value {
    percentrank(a, false)
}

pub fn permut(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => {
            let (f1, f2) = (math::fact_f(v[0]), math::fact_f(v[0] - v[1]));
            if f1.is_nan() || f2.is_nan() {
                return e(VALUE); // Rekursion ohne Ende → RangeError
            }
            n(f1 / f2)
        }
        Err(x) => x,
    }
}

pub fn permutationa(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(jsnum::math_pow(v[0], v[1])),
        Err(x) => x,
    }
}

pub fn phi(a: &[Value]) -> Value {
    match parse_number(arg(a, 0)) {
        Ok(x) => n((-0.5 * x * x).exp() / SQRT2PI),
        Err(_) => e(VALUE),
    }
}

pub fn poisson_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(if truthy(arg(a, 2)) { jstat::poisson_cdf(v[0], v[1]) } else { jstat::poisson_pdf(v[0], v[1]) }),
        Err(x) => x,
    }
}

pub fn prob(a: &[Value]) -> Value {
    let Some(lo) = arg(a, 2) else { return n(0.0) };
    let hi = or_undef(arg(a, 3), lo.clone());
    let (Ok(mut xr), Ok(pr), Ok(lo), Ok(hi)) = (arr(a, 0), arr(a, 1), parse_number(Some(lo)), parse_number(Some(&hi))) else { return e(VALUE) };
    let pget = |i: Option<usize>| i.and_then(|i| pr.get(i).copied()).unwrap_or(f64::NAN);
    if lo == hi {
        return match xr.iter().position(|x| *x == lo) {
            Some(i) => n(pget(Some(i))),
            None => n(0.0),
        };
    }
    sort_asc(&mut xr); // sortiert x_range selbst (sorted === x_range)
    let mut r = 0.0;
    for &s in &xr {
        if s >= lo && s <= hi {
            r += pget(xr.iter().position(|x| *x == s));
        }
    }
    n(r)
}

fn quartile(a: &[Value], exc: bool) -> Value {
    let list: Vec<Value> = numbers(&flatten1(arg(a, 0))).into_iter().map(n).collect();
    let (Ok(r), Ok(q)) = (parse_number_array(&list), parse_number(arg(a, 1))) else { return e(VALUE) };
    let k = match q {
        x if x == 1.0 => 0.25,
        x if x == 2.0 => 0.5,
        x if x == 3.0 => 0.75,
        _ => return e(NUM),
    };
    if exc { percentile_exc_f(r, k) } else { percentile_inc_f(r, k) }
}

pub fn quartile_exc(a: &[Value]) -> Value {
    quartile(a, true)
}
pub fn quartile_inc(a: &[Value]) -> Value {
    quartile(a, false)
}

fn rank_sorted(a: &[Value]) -> Result<(f64, Vec<f64>), Value> {
    let (Ok(x), Ok(mut r)) = (parse_number(arg(a, 0)), arr(a, 1)) else { return Err(e(VALUE)) };
    if truthy(arg(a, 2)) {
        sort_asc(&mut r);
    } else {
        sort_desc(&mut r);
    }
    Ok((x, r))
}

pub fn rank_avg(a: &[Value]) -> Value {
    match rank_sorted(a) {
        Ok((x, r)) => {
            let count = r.iter().filter(|v| **v == x).count() as f64;
            let pos = r.iter().position(|v| *v == x).map(|p| p as f64).unwrap_or(-1.0);
            n(if count > 1.0 { (2.0 * pos + count + 1.0) / 2.0 } else { pos + 1.0 })
        }
        Err(v) => v,
    }
}

pub fn rank_eq(a: &[Value]) -> Value {
    match rank_sorted(a) {
        Ok((x, r)) => n(r.iter().position(|v| *v == x).map(|p| p as f64).unwrap_or(-1.0) + 1.0),
        Err(v) => v,
    }
}

pub fn rsq(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        // PEARSON(known_y, known_x)
        (Ok(y), Ok(x)) => n(jsnum::math_pow(pearson_f(&y, &x), 2.0)),
        _ => e(VALUE),
    }
}

pub fn skew(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let m = jstat::mean(&r);
            let nn = r.len() as f64;
            let sigma = r.iter().fold(0.0, |s, x| s + jsnum::math_pow(x - m, 3.0));
            n((nn * sigma) / ((nn - 1.0) * (nn - 2.0) * jsnum::math_pow(jstat::stdev(&r, true), 3.0)))
        }
        Err(v) => v,
    }
}

pub fn skew_p(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(r) => {
            let m = jstat::mean(&r);
            let nn = r.len() as f64;
            let (mut m2, mut m3) = (0.0, 0.0);
            for x in &r {
                m3 += jsnum::math_pow(x - m, 3.0);
                m2 += jsnum::math_pow(x - m, 2.0);
            }
            m3 /= nn;
            m2 /= nn;
            n(m3 / jsnum::math_pow(m2, 1.5))
        }
        Err(v) => v,
    }
}

pub fn slope(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(y), Ok(x)) => n(linest_f(&y, &x).0),
        _ => e(VALUE),
    }
}

pub fn small(a: &[Value]) -> Value {
    let array = arr(a, 0);
    let k = parse_number(arg(a, 1));
    match (array, k) {
        (Err(x), _) => x,
        // anyIsError → return array (das Zahlenarray)
        (Ok(list), Err(_)) => nums(list),
        (Ok(mut list), Ok(k)) => {
            sort_asc(&mut list);
            idx(&list, k)
        }
    }
}

pub fn standardize(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => n((v[0] - v[1]) / v[2]),
        Err(x) => x,
    }
}

fn var_core(range: &[f64]) -> f64 {
    let mean = match average(&range.iter().map(|x| n(*x)).collect::<Vec<_>>()) {
        Value::Num(m) => m,
        _ => f64::NAN,
    };
    range.iter().fold(0.0, |s, x| s + jsnum::math_pow(x - mean, 2.0))
}

pub fn var_p(a: &[Value]) -> Value {
    let range = numbers(&flatten(a));
    let r = var_core(&range) / range.len() as f64;
    if r.is_nan() { e(NUM) } else { n(r) }
}

pub fn var_s(a: &[Value]) -> Value {
    let range = numbers(&flatten(a));
    n(var_core(&range) / (range.len() as f64 - 1.0))
}

fn vara_core(a: &[Value]) -> (f64, f64) {
    let range = flatten(a);
    let mean = averagea_f(&defined(&range)).unwrap_or(f64::NAN);
    let (mut sigma, mut count) = (0.0, 0.0);
    for el in &range {
        let x = match el {
            Value::Num(x) => *x,
            Value::Bool(true) => 1.0,
            _ => 0.0,
        };
        sigma += jsnum::math_pow(x - mean, 2.0);
        if !el.is_null() {
            count += 1.0;
        }
    }
    (sigma, count)
}

pub fn vara(a: &[Value]) -> Value {
    let (s, c) = vara_core(a);
    n(s / (c - 1.0))
}

pub fn varpa(a: &[Value]) -> Value {
    let (s, c) = vara_core(a);
    let r = s / c;
    if r.is_nan() { e(NUM) } else { n(r) }
}

fn sqrt_v(v: Value) -> Value {
    match v {
        Value::Num(x) => n(x.sqrt()),
        _ => n(f64::NAN),
    }
}

pub fn stdev_p(a: &[Value]) -> Value {
    match sqrt_v(var_p(a)) {
        Value::Num(x) if x.is_nan() => e(NUM),
        v => v,
    }
}
pub fn stdev_s(a: &[Value]) -> Value {
    sqrt_v(var_s(a))
}
pub fn stdeva(a: &[Value]) -> Value {
    sqrt_v(vara(a))
}
pub fn stdevpa(a: &[Value]) -> Value {
    match sqrt_v(varpa(a)) {
        Value::Num(x) if x.is_nan() => e(NUM),
        v => v,
    }
}

pub fn steyx(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(y), Ok(x)) => {
            let (xm, ym) = (jstat::mean(&x), jstat::mean(&y));
            let (mut lft, mut num, mut den) = (0.0, 0.0, 0.0);
            for i in 0..x.len() {
                let yi = y.get(i).copied().unwrap_or(f64::NAN);
                lft += jsnum::math_pow(yi - ym, 2.0);
                num += (x[i] - xm) * (yi - ym);
                den += jsnum::math_pow(x[i] - xm, 2.0);
            }
            n(((lft - num * num / den) / (x.len() as f64 - 2.0)).sqrt())
        }
        _ => e(VALUE),
    }
}

fn t_dist_tail(a: &[Value], two: bool) -> Value {
    if a.len() != 2 {
        return e(NA);
    }
    t_tail(arg(a, 0), arg(a, 1), two)
}

fn t_tail(x: Option<&Value>, d: Option<&Value>, two: bool) -> Value {
    if lt(x, 0.0) || lt(d, 1.0) {
        return e(NUM);
    }
    match (rawn(x), rawn(d)) {
        (Some(x), Some(d)) => {
            let r = 1.0 - jstat::studentt_cdf(x, d);
            n(if two { r * 2.0 } else { r })
        }
        _ => e(VALUE),
    }
}

pub fn t_dist(a: &[Value]) -> Value {
    let c = rawn(arg(a, 2));
    if c != Some(1.0) && c != Some(2.0) {
        return e(NUM);
    }
    t_tail(arg(a, 0), arg(a, 1), c == Some(2.0))
}
pub fn t_dist_2t(a: &[Value]) -> Value {
    t_dist_tail(a, true)
}
pub fn t_dist_rt(a: &[Value]) -> Value {
    t_dist_tail(a, false)
}

pub fn t_inv(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1]) {
        Ok(v) => n(jstat::studentt_inv(v[0], v[1])),
        Err(x) => x,
    }
}

pub fn t_inv_2t(a: &[Value]) -> Value {
    let (p, d) = (parse_number(arg(a, 0)), parse_number(arg(a, 1)));
    // Vergleiche mit Fehlerobjekten sind immer falsch
    let pf = p.as_ref().copied().unwrap_or(f64::NAN);
    let df = d.as_ref().copied().unwrap_or(f64::NAN);
    if pf <= 0.0 || pf > 1.0 || df < 1.0 {
        return e(NUM);
    }
    if p.is_err() || d.is_err() {
        return e(VALUE);
    }
    n(jstat::studentt_inv(pf / 2.0, df).abs())
}

pub fn t_test(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1)) {
        (Ok(x), Ok(y)) => {
            let (mx, my) = (jstat::mean(&x), jstat::mean(&y));
            let mut sx = x.iter().fold(0.0, |s, v| s + jsnum::math_pow(v - mx, 2.0));
            let mut sy = y.iter().fold(0.0, |s, v| s + jsnum::math_pow(v - my, 2.0));
            sx /= x.len() as f64 - 1.0;
            sy /= y.len() as f64 - 1.0;
            let t = (mx - my).abs() / (sx / x.len() as f64 + sy / y.len() as f64).sqrt();
            t_dist_tail(&[n(t), n((x.len() + y.len()) as f64 - 2.0)], true)
        }
        _ => e(VALUE),
    }
}

pub fn trend(a: &[Value]) -> Value {
    match (arr(a, 0), arr(a, 1), arr(a, 2)) {
        (Ok(y), Ok(x), Ok(nx)) => {
            let (m, b) = linest_f(&y, &x);
            nums(nx.iter().map(|v| m * v + b).collect())
        }
        _ => e(VALUE),
    }
}

pub fn trimmean(a: &[Value]) -> Value {
    let (Ok(mut r), Ok(p)) = (arr(a, 0), parse_number(arg(a, 1))) else { return e(VALUE) };
    let trim = match math::floor(&[n(r.len() as f64 * p), n(2.0)]) {
        Value::Num(x) => x / 2.0,
        _ => f64::NAN,
    };
    sort_asc(&mut r);
    // rest(array, trim) und initial(array, trim) mit `idx || 1`
    let t = if trim == 0.0 || trim.is_nan() { 1.0 } else { trim };
    let slice_start = |len: usize, s: f64| -> usize {
        let s = s.trunc();
        if s < 0.0 { (len as f64 + s).max(0.0) as usize } else { (s as usize).min(len) }
    };
    let st = slice_start(r.len(), t);
    let rest: Vec<f64> = r[st..].to_vec();
    let end = slice_start(rest.len(), rest.len() as f64 - t);
    let init = &rest[..end];
    n(jstat::mean(init))
}

pub fn weibull_dist(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => {
            let (x, al, be) = (v[0], v[1], v[2]);
            n(if truthy(arg(a, 3)) {
                1.0 - (-jsnum::math_pow(x / be, al)).exp()
            } else {
                jsnum::math_pow(x, al - 1.0) * (-jsnum::math_pow(x / be, al)).exp() * al / jsnum::math_pow(be, al)
            })
        }
        Err(x) => x,
    }
}

pub fn z_test(a: &[Value]) -> Value {
    let (Ok(r), Ok(x)) = (arr(a, 0), parse_number(arg(a, 1))) else { return e(VALUE) };
    let rv: Vec<Value> = r.iter().map(|v| n(*v)).collect();
    let sigma = if truthy(arg(a, 2)) {
        to_number(arg(a, 2))
    } else {
        match stdev_s(&[Value::Arr(rv.clone())]) {
            Value::Num(s) => s,
            _ => f64::NAN,
        }
    };
    let avg = match average(&[Value::Arr(rv)]) {
        Value::Num(m) => m,
        _ => f64::NAN,
    };
    let z = (avg - x) / (sigma / (r.len() as f64).sqrt());
    n(1.0 - jstat::normal_cdf(z, 0.0, 1.0))
}
