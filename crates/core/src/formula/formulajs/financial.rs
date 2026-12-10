//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "financial".

use super::datetime::{days_f, parse_date, JsDate};
use super::*;

use jsnum::math_pow as pow;

/// Argumente mit Standardwert bei falsy (`x = x || 0`), dann parseNumber.
fn falsy0(a: &[Value], i: usize) -> Value {
    or_falsy(arg(a, i), n(0.0))
}

fn undef(a: &[Value], i: usize, d: f64) -> Value {
    or_undef(arg(a, i), n(d))
}

fn get(a: &[Value], i: usize) -> Value {
    arg(a, i).cloned().unwrap_or(Value::Null)
}

/// Mehrere Werte mit parseNumber; bei einem Fehler #VALUE!.
fn parse_all(vals: &[Value]) -> Result<Vec<f64>, Value> {
    let idx: Vec<usize> = (0..vals.len()).collect();
    nums_or_value(vals, &idx)
}

pub(crate) fn pmt_f(rate: f64, nper: f64, pv: f64, fv: f64, ty: f64) -> f64 {
    let r = if rate == 0.0 {
        (pv + fv) / nper
    } else {
        let term = pow(1.0 + rate, nper);
        if ty == 1.0 {
            ((fv * rate) / (term - 1.0) + (pv * rate) / (1.0 - 1.0 / term)) / (1.0 + rate)
        } else {
            (fv * rate) / (term - 1.0) + (pv * rate) / (1.0 - 1.0 / term)
        }
    };
    -r
}

pub(crate) fn fv_f(rate: f64, nper: f64, payment: f64, value: f64, ty: f64) -> f64 {
    let r = if rate == 0.0 {
        value + payment * nper
    } else {
        let term = pow(1.0 + rate, nper);
        if ty == 1.0 {
            value * term + (payment * (1.0 + rate) * (term - 1.0)) / rate
        } else {
            value * term + (payment * (term - 1.0)) / rate
        }
    };
    -r
}

fn ipmt_f(rate: f64, per: f64, nper: f64, pv: f64, fv: f64, ty: f64) -> f64 {
    let payment = pmt_f(rate, nper, pv, fv, ty);
    let interest = if per == 1.0 {
        if ty == 1.0 { 0.0 } else { -pv }
    } else if ty == 1.0 {
        fv_f(rate, per - 2.0, payment, pv, 1.0) - payment
    } else {
        fv_f(rate, per - 1.0, payment, pv, 0.0)
    };
    interest * rate
}

fn cum_check(a: &[Value]) -> Result<(f64, f64, f64, f64, f64, f64), Value> {
    let v = nums_or_value(a, &[0, 1, 2])?;
    let (rate, nper, pv) = (v[0], v[1], v[2]);
    if rate <= 0.0 || nper <= 0.0 || pv <= 0.0 {
        return Err(e(NUM));
    }
    let (sp, ep) = (arg(a, 3), arg(a, 4));
    let one = n(1.0);
    if js_lt(sp, Some(&one)) || js_lt(ep, Some(&one)) || js_gt(sp, ep) {
        return Err(e(NUM));
    }
    let ty = match arg(a, 5) {
        Some(Value::Num(t)) if *t == 0.0 || *t == 1.0 => *t,
        _ => return Err(e(NUM)),
    };
    Ok((rate, nper, pv, to_number(sp), to_number(ep), ty))
}

pub fn cumipmt(a: &[Value]) -> Value {
    let (rate, nper, pv, mut sp, ep, ty) = match cum_check(a) {
        Ok(x) => x,
        Err(v) => return v,
    };
    let payment = pmt_f(rate, nper, pv, 0.0, ty);
    let mut interest = 0.0;
    if matches!(arg(a, 3), Some(Value::Num(x)) if *x == 1.0) {
        if ty == 0.0 {
            interest = -pv;
        }
        sp += 1.0;
    }
    let mut i = sp;
    while i <= ep {
        interest += if ty == 1.0 { fv_f(rate, i - 2.0, payment, pv, 1.0) - payment } else { fv_f(rate, i - 1.0, payment, pv, 0.0) };
        i += 1.0;
    }
    n(interest * rate)
}

pub fn cumprinc(a: &[Value]) -> Value {
    let (rate, nper, pv, mut sp, ep, ty) = match cum_check(a) {
        Ok(x) => x,
        Err(v) => return v,
    };
    let payment = pmt_f(rate, nper, pv, 0.0, ty);
    let mut principal = 0.0;
    if matches!(arg(a, 3), Some(Value::Num(x)) if *x == 1.0) {
        principal = if ty == 0.0 { payment + pv * rate } else { payment };
        sp += 1.0;
    }
    let mut i = sp;
    while i <= ep {
        principal += if ty > 0.0 {
            payment - (fv_f(rate, i - 2.0, payment, pv, 1.0) - payment) * rate
        } else {
            payment - fv_f(rate, i - 1.0, payment, pv, 0.0) * rate
        };
        i += 1.0;
    }
    n(principal)
}

pub fn db(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), get(a, 3), undef(a, 4, 12.0)];
    let v = match parse_all(&vals) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (cost, salvage, life, period, month) = (v[0], v[1], v[2], v[3], v[4]);
    if cost < 0.0 || salvage < 0.0 || life < 0.0 || period < 0.0 {
        return e(NUM);
    }
    if !(1..=12).any(|m| m as f64 == month) {
        return e(NUM);
    }
    if period > life {
        return e(NUM);
    }
    if salvage >= cost {
        return n(0.0);
    }
    let rate = jsnum::str_to_number(&jsnum::to_fixed(1.0 - pow(salvage / cost, 1.0 / life), 3));
    let initial = (cost * rate * month) / 12.0;
    let mut total = initial;
    let mut current = 0.0;
    let ceiling = if period == life { life - 1.0 } else { period };
    let mut i = 2.0;
    while i <= ceiling {
        current = (cost - total) * rate;
        total += current;
        i += 1.0;
    }
    if period == 1.0 {
        n(initial)
    } else if period == life {
        n((cost - total) * rate)
    } else {
        n(current)
    }
}

pub fn ddb(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), get(a, 3), undef(a, 4, 2.0)];
    let v = match parse_all(&vals) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (cost, salvage, life, period, factor) = (v[0], v[1], v[2], v[3], v[4]);
    if cost < 0.0 || salvage < 0.0 || life < 0.0 || period < 0.0 || factor <= 0.0 {
        return e(NUM);
    }
    if period > life {
        return e(NUM);
    }
    if salvage >= cost {
        return n(0.0);
    }
    let (mut total, mut current) = (0.0, 0.0);
    let mut i = 1.0;
    while i <= period {
        current = ((cost - total) * (factor / life)).min(cost - salvage - total);
        total += current;
        i += 1.0;
    }
    n(current)
}

fn pint(x: f64) -> f64 {
    jsnum::parse_int(&jsnum::num_to_string(x))
}

pub fn dollarde(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (d, f) = (v[0], v[1]);
    if f < 0.0 {
        return e(NUM);
    }
    if (0.0..1.0).contains(&f) {
        return e(DIV0);
    }
    let f = pint(f);
    let mut r = pint(d);
    r += ((d % 1.0) * pow(10.0, (f.ln() / std::f64::consts::LN_10).ceil())) / f;
    let power = pow(10.0, (f.ln() / std::f64::consts::LN_2).ceil() + 1.0);
    n(jsnum::math_round(r * power) / power)
}

pub fn dollarfr(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (d, f) = (v[0], v[1]);
    if f < 0.0 {
        return e(NUM);
    }
    if (0.0..1.0).contains(&f) {
        return e(DIV0);
    }
    let f = pint(f);
    let mut r = pint(d);
    r += (d % 1.0) * pow(10.0, -(f.ln() / std::f64::consts::LN_10).ceil()) * f;
    n(r)
}

pub fn effect(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[0] <= 0.0 || v[1] < 1.0 {
        return e(NUM);
    }
    let np = pint(v[1]);
    n(pow(1.0 + v[0] / np, np) - 1.0)
}

pub fn fv(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), falsy0(a, 3), falsy0(a, 4)];
    match parse_all(&vals) {
        Ok(v) => n(fv_f(v[0], v[1], v[2], v[3], v[4])),
        Err(x) => x,
    }
}

pub fn fvschedule(a: &[Value]) -> Value {
    match (parse_number(arg(a, 0)), parse_number_array(&flatten1(arg(a, 1)))) {
        (Ok(p), Ok(s)) => n(s.iter().fold(p, |f, x| f * (1.0 + x))),
        _ => e(VALUE),
    }
}

pub fn ipmt(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), get(a, 3), falsy0(a, 4), falsy0(a, 5)];
    match parse_all(&vals) {
        Ok(v) => n(ipmt_f(v[0], v[1], v[2], v[3], v[4], v[5])),
        Err(x) => x,
    }
}

pub fn irr(a: &[Value]) -> Value {
    let guess = match arg(a, 1) {
        Some(Value::Num(g)) => Ok(*g),
        None => Ok(0.1),
        g => parse_number(g),
    };
    let defined: Vec<Value> = flatten1(arg(a, 0)).into_iter().filter(|v| !v.is_null()).collect();
    let (Ok(cf), Ok(guess)) = (parse_number_array(&defined), guess) else { return e(VALUE) };
    let positive = cf.iter().any(|x| *x > 0.0);
    let negative = cf.iter().any(|x| *x < 0.0);
    if !positive || !negative {
        return e(NUM);
    }
    let npv = |rate: f64| -> f64 {
        let rate = if rate <= -1.0 { -0.999999999 } else { rate };
        let mut result = cf[0];
        let r = 1.0 + rate;
        let mut factor = 1.0;
        for x in &cf[1..] {
            factor *= r;
            result += x / factor;
        }
        result
    };
    let mut cache: Vec<(u64, f64)> = Vec::new();
    let mut cached = |rate: f64| -> f64 {
        let rr = jsnum::math_round(rate * 1e10) / 1e10;
        let k = (rr + 0.0).to_bits();
        if let Some((_, v)) = cache.iter().find(|(kk, _)| *kk == k) {
            return *v;
        }
        let v = npv(rr);
        cache.push((k, v));
        v
    };
    let eps = 1e-10;
    let max_it = 1000;
    let mut rate = guess;
    let mut prev = rate;
    let mut it = 0;
    while it < max_it {
        let cur = cached(rate);
        if cur.abs() < eps {
            return n(rate);
        }
        if it > 0 && (rate - prev).abs() < eps * 10.0 {
            break;
        }
        let delta = 0.0001f64.max((rate * 0.0001).abs());
        let deriv = (cached(rate + delta) - cur) / delta;
        if deriv.abs() < eps {
            break;
        }
        prev = rate;
        let step = cur / deriv;
        let max_step = 0.1f64.max(rate.abs() * 0.5);
        if step.abs() > max_step {
            rate -= step.signum() * max_step;
        } else {
            rate -= step;
        }
        if rate <= -1.0 {
            rate = -0.99999999;
        }
        if rate > 1000.0 {
            rate = 1000.0;
        }
        it += 1;
    }
    let at = cached(rate);
    if at.abs() < eps {
        return n(rate);
    }
    let (mut lo, mut hi);
    if at > 0.0 {
        lo = rate;
        hi = rate + 0.1;
        while cached(hi) > 0.0 && hi < 1000.0 {
            hi = hi * 2.0 + 0.1;
        }
        if hi >= 1000.0 {
            return n(rate);
        }
    } else {
        hi = rate;
        lo = (-0.99999999f64).max(rate - 0.1);
        while cached(lo) < 0.0 && lo > -0.99999999 {
            lo = (-0.99999999f64).max(lo - 0.1);
        }
        if lo <= -0.99999999 {
            return n(rate);
        }
    }
    let mut c = f64::NAN;
    for _ in 0..max_it {
        c = (lo + hi) / 2.0;
        let nc = cached(c);
        if nc.abs() < eps || (hi - lo).abs() < eps {
            return n(c);
        }
        if nc * cached(lo) < 0.0 {
            hi = c;
        } else {
            lo = c;
        }
    }
    n(c)
}

pub fn ispmt(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2, 3]) {
        Ok(v) => n(v[3] * v[0] * (v[1] / v[2] - 1.0)),
        Err(x) => x,
    }
}

fn npv_f(rate: f64, vals: &[f64]) -> f64 {
    let mut v = 0.0;
    for (j, x) in vals.iter().enumerate() {
        v += x / pow(1.0 + rate, (j + 1) as f64);
    }
    v
}

pub fn mirr(a: &[Value]) -> Value {
    let (Ok(vals), Ok(fr), Ok(rr)) = (parse_number_array(&flatten1(arg(a, 0))), parse_number(arg(a, 1)), parse_number(arg(a, 2))) else { return e(VALUE) };
    let nn = vals.len() as f64;
    let payments: Vec<f64> = vals.iter().copied().filter(|x| *x < 0.0).collect();
    let incomes: Vec<f64> = vals.iter().copied().filter(|x| !(*x < 0.0)).collect();
    // NPV(rate, []) → parseNumberArray([rate]) ok
    let num = -npv_f(rr, &incomes) * pow(1.0 + rr, nn - 1.0);
    let den = npv_f(fr, &payments) * (1.0 + fr);
    n(pow(num / den, 1.0 / (nn - 1.0)) - 1.0)
}

pub fn nominal(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[0] <= 0.0 || v[1] < 1.0 {
        return e(NUM);
    }
    let np = pint(v[1]);
    n((pow(v[0] + 1.0, 1.0 / np) - 1.0) * np)
}

pub fn nper(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), undef(a, 3, 0.0), undef(a, 4, 0.0)];
    let v = match parse_all(&vals) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (rate, pmt, pv, fv, ty) = (v[0], v[1], v[2], v[3], v[4]);
    if rate == 0.0 {
        n(-(pv + fv) / pmt)
    } else {
        let num = pmt * (1.0 + rate * ty) - fv * rate;
        let den = pv * rate + pmt * (1.0 + rate * ty);
        n((num / den).ln() / (1.0 + rate).ln())
    }
}

pub fn npv(a: &[Value]) -> Value {
    match parse_number_array(&flatten(a)) {
        Ok(args) => n(npv_f(args[0], &args[1..])),
        Err(x) => x,
    }
}

pub fn pduration(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[0] <= 0.0 {
        return e(NUM);
    }
    n((v[2].ln() - v[1].ln()) / (1.0 + v[0]).ln())
}

pub fn pmt(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), falsy0(a, 3), falsy0(a, 4)];
    match parse_all(&vals) {
        Ok(v) => n(pmt_f(v[0], v[1], v[2], v[3], v[4])),
        Err(x) => x,
    }
}

pub fn ppmt(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), get(a, 3), falsy0(a, 4), falsy0(a, 5)];
    // per wird erst in IPMT gelesen
    let v = match nums_or_value(&vals, &[0, 2, 3, 4, 5]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (rate, nper, pv, fv, ty) = (v[0], v[1], v[2], v[3], v[4]);
    let per = match parse_number(Some(&vals[1])) {
        Ok(p) => p,
        Err(_) => return e(VALUE), // Zahl - Fehlerobjekt
    };
    n(pmt_f(rate, nper, pv, fv, ty) - ipmt_f(rate, per, nper, pv, fv, ty))
}

pub fn pv(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), falsy0(a, 3), falsy0(a, 4)];
    match parse_all(&vals) {
        Ok(v) => {
            let (rate, per, pmt, fv, ty) = (v[0], v[1], v[2], v[3], v[4]);
            n(if rate == 0.0 {
                -pmt * per - fv
            } else {
                (((1.0 - pow(1.0 + rate, per)) / rate) * pmt * (1.0 + rate * ty) - fv) / pow(1.0 + rate, per)
            })
        }
        Err(x) => x,
    }
}

pub fn rate(a: &[Value]) -> Value {
    let vals = [get(a, 0), get(a, 1), get(a, 2), undef(a, 3, 0.0), undef(a, 4, 0.0), undef(a, 5, 0.1)];
    let v = match parse_all(&vals) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (nper, pmt, pv, fv) = (v[0], v[1], v[2], v[3]);
    let ty = if v[4] != 0.0 && !v[4].is_nan() { 1.0 } else { 0.0 };
    let eps = 1e-10;
    let mut rate = v[5];
    for _ in 0..100 {
        if rate <= -1.0 {
            return e(NUM);
        }
        let y = if rate.abs() < eps {
            pv * (1.0 + nper * rate) + pmt * (1.0 + rate * ty) * nper + fv
        } else {
            let f = pow(1.0 + rate, nper);
            pv * f + pmt * (1.0 / rate + ty) * (f - 1.0) + fv
        };
        if y.abs() < eps {
            return n(rate);
        }
        let dy = if rate.abs() < eps {
            pv * nper + pmt * ty * nper
        } else {
            let f = pow(1.0 + rate, nper);
            let df = nper * pow(1.0 + rate, nper - 1.0);
            pv * df + pmt * (1.0 / rate + ty) * df + pmt * (-1.0 / (rate * rate)) * (f - 1.0)
        };
        rate -= y / dy;
    }
    n(rate)
}

pub fn rri(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[0] == 0.0 || v[1] == 0.0 {
        return e(NUM);
    }
    n(pow(v[2] / v[1], 1.0 / v[0]) - 1.0)
}

pub fn sln(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    if v[2] == 0.0 {
        return e(NUM);
    }
    n((v[0] - v[1]) / v[2])
}

pub fn syd(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2, 3]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let (cost, salvage, life, per) = (v[0], v[1], v[2], v[3]);
    if life == 0.0 {
        return e(NUM);
    }
    if per < 1.0 || per > life {
        return e(NUM);
    }
    let per = pint(per);
    n(((cost - salvage) * (life - per + 1.0) * 2.0) / (life * (life + 1.0)))
}

/// `parseDateArray(flatten(x))`: #VALUE! bricht ab, andere Fehler bleiben als ungueltiges Datum stehen.
fn date_array(v: Option<&Value>) -> Result<Vec<JsDate>, Value> {
    let mut out = Vec::new();
    for x in flatten1(v).iter().rev() {
        match parse_date(Some(x)) {
            Ok(d) => out.push(d),
            Err(Value::Err(err)) if err.code == VALUE => return Err(e(VALUE)),
            Err(_) => out.push(JsDate(f64::NAN)),
        }
    }
    out.reverse();
    Ok(out)
}

fn day_diff(d: &[JsDate], i: usize) -> f64 {
    match (d.get(i), d.first()) {
        (Some(x), Some(f)) => days_f(*x, *f),
        _ => f64::NAN, // DAYS(undefined, ...) → Fehler → NaN
    }
}

pub fn xirr(a: &[Value]) -> Value {
    let (Ok(vals), Ok(dates), Ok(guess)) = (parse_number_array(&flatten1(arg(a, 0))), date_array(arg(a, 1)), parse_number(arg(a, 2))) else { return e(VALUE) };
    let irr_result = |rate: f64| {
        let r = rate + 1.0;
        let mut res = vals[0];
        for i in 1..vals.len() {
            res += vals[i] / pow(r, day_diff(&dates, i) / 365.0);
        }
        res
    };
    let irr_deriv = |rate: f64| {
        let r = rate + 1.0;
        let mut res = 0.0;
        for i in 1..vals.len() {
            let frac = day_diff(&dates, i) / 365.0;
            res -= (frac * vals[i]) / pow(r, frac + 1.0);
        }
        res
    };
    let positive = vals.iter().any(|x| *x > 0.0);
    let negative = vals.iter().any(|x| *x < 0.0);
    if !positive || !negative {
        return e(NUM);
    }
    let mut rate = if guess != 0.0 && !guess.is_nan() { guess } else { 0.1 };
    let eps = 1e-10;
    // ABWEICHUNG: Schleife auf 100000 Schritte begrenzt (im Original ohne Grenze)
    for _ in 0..100000 {
        let rv = irr_result(rate);
        let nr = rate - rv / irr_deriv(rate);
        let er = (nr - rate).abs();
        rate = nr;
        if !(er > eps && rv.abs() > eps) {
            break;
        }
    }
    n(rate)
}

pub fn xnpv(a: &[Value]) -> Value {
    let (Ok(rate), Ok(vals), Ok(dates)) = (parse_number(arg(a, 0)), parse_number_array(&flatten1(arg(a, 1))), date_array(arg(a, 2))) else { return e(VALUE) };
    let mut r = 0.0;
    for (i, v) in vals.iter().enumerate() {
        r += v / pow(1.0 + rate, day_diff(&dates, i) / 365.0);
    }
    n(r)
}
