//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "financial": ACCRINT, COUPDAYS, DISC,
//! PRICEDISC, TBILLEQ, TBILLPRICE, TBILLYIELD (mit `ensureDate`, `validDate`,
//! `validateFrequency`, `validateBasis`, `lastCoupDateBeforeSettlement`).
//! Zusatz ab 1.0.5 (vorher `#NAME?`).
//!
//! Wie im Original: ACCRINT liest Zahlen als Millisekunden seit 1970 (`new Date(zahl)`),
//! nicht als Excel-Datum; Datumstexte funktionieren wie erwartet.

use super::datetime::{days_f, days360, dv, ensure_date, parse_date, yearfrac_f, JsDate};
use super::*;

/// `validateFrequency` / `validateBasis`: Zahl aus der Liste, sonst Fehler.
fn validate(v: Option<&Value>, allowed: &[f64]) -> Result<f64, Value> {
    match parse_number(v) {
        Ok(x) if allowed.contains(&x) => Ok(x),
        _ => Err(e(NUM)),
    }
}

fn valid(d: &JsDate) -> bool {
    !d.invalid()
}

fn d360(s: JsDate, m: JsDate, method: bool) -> f64 {
    to_number(Some(&days360(&[dv(s), dv(m), Value::Bool(method)])))
}

pub fn accrint(a: &[Value]) -> Value {
    let issue = ensure_date(arg(a, 0));
    let first = ensure_date(arg(a, 1));
    let settlement = ensure_date(arg(a, 2));
    let frequency = validate(arg(a, 5), &[1.0, 2.0, 4.0]);
    let basis = validate(arg(a, 6), &[0.0, 1.0, 2.0, 3.0, 4.0]);
    let (Ok(_), Ok(basis)) = (frequency, basis) else { return e(NUM) };
    if !valid(&issue) || !valid(&first) || !valid(&settlement) {
        return e(VALUE);
    }
    let zero = n(0.0);
    let (rate, par) = (arg(a, 3), arg(a, 4));
    if js_le(rate, Some(&zero)) || js_le(par, Some(&zero)) {
        return e(NUM);
    }
    if settlement.0 <= issue.0 {
        return e(NUM);
    }
    let par = or_falsy(par, n(0.0));
    let yf = yearfrac_f(issue, settlement, &n(basis)).map(n).unwrap_or(Value::Null);
    n(to_number(Some(&par)) * to_number(rate) * to_number(Some(&yf)))
}

pub fn coupdays(a: &[Value]) -> Value {
    let basis = validate(arg(a, 3), &[0.0, 1.0, 2.0, 3.0, 4.0]);
    let frequency = validate(arg(a, 2), &[1.0, 2.0, 4.0]);
    let (Ok(settlement), Ok(maturity)) = (parse_date(arg(a, 0)), parse_date(arg(a, 1))) else { return e(VALUE) };
    let (Ok(basis), Ok(frequency)) = (basis, frequency) else { return e(NUM) };
    if settlement.0 >= maturity.0 {
        return e(NUM);
    }
    if basis == 1.0 {
        // lastCoupDateBeforeSettlement
        let mut date = maturity;
        date.set_full_year(settlement.year());
        if date.0 < settlement.0 {
            date.set_full_year(date.year() + 1.0);
        }
        while date.0 > settlement.0 {
            date.set_month(date.month() + -12.0 / frequency);
        }
        let mut next = date;
        next.set_month(next.month() + 12.0 / frequency);
        return n(days_f(next, date));
    }
    match basis {
        b if b == 0.0 || b == 2.0 || b == 4.0 => n(360.0 / frequency),
        b if b == 3.0 => n(365.0 / frequency),
        _ => e(NUM),
    }
}

/// Gemeinsamer Teil von DISC und PRICEDISC: (Basiswert, Tage).
fn basis_days(settlement: JsDate, maturity: JsDate, basis: f64) -> Option<(f64, f64)> {
    Some(match basis {
        b if b == 0.0 => (360.0, d360(settlement, maturity, false)),
        b if b == 1.0 => (365.0, days_f(maturity, settlement)),
        b if b == 2.0 => (360.0, days_f(maturity, settlement)),
        b if b == 3.0 => (365.0, days_f(maturity, settlement)),
        b if b == 4.0 => (360.0, d360(settlement, maturity, true)),
        _ => return None,
    })
}

fn disc_args(a: &[Value]) -> Result<(JsDate, JsDate, f64, f64, f64), Value> {
    let s = parse_date(arg(a, 0));
    let m = parse_date(arg(a, 1));
    let x = parse_number(arg(a, 2));
    let r = parse_number(arg(a, 3));
    let b = parse_number(arg(a, 4));
    match (s, m, x, r, b) {
        // basis || 0
        (Ok(s), Ok(m), Ok(x), Ok(r), Ok(b)) => Ok((s, m, x, r, if b == 0.0 || b.is_nan() { 0.0 } else { b })),
        _ => Err(e(VALUE)),
    }
}

pub fn disc(a: &[Value]) -> Value {
    let (s, m, pr, redemption, basis) = match disc_args(a) {
        Ok(x) => x,
        Err(err) => return err,
    };
    if pr <= 0.0 || redemption <= 0.0 {
        return e(NUM);
    }
    if s.0 >= m.0 {
        return e(VALUE);
    }
    let Some((bv, diff)) = basis_days(s, m, basis) else { return e(NUM) };
    n((((redemption - pr) / redemption) * bv) / diff)
}

pub fn pricedisc(a: &[Value]) -> Value {
    let (s, m, discount, redemption, basis) = match disc_args(a) {
        Ok(x) => x,
        Err(err) => return err,
    };
    if discount <= 0.0 || redemption <= 0.0 {
        return e(NUM);
    }
    if s.0 >= m.0 {
        return e(VALUE);
    }
    let Some((bv, diff)) = basis_days(s, m, basis) else { return e(NUM) };
    n(redemption - (discount * redemption * diff) / bv)
}

fn tbill_args(a: &[Value]) -> Result<(JsDate, JsDate, f64), Value> {
    let (s, m, x) = (parse_date(arg(a, 0)), parse_date(arg(a, 1)), parse_number(arg(a, 2)));
    let (Ok(s), Ok(m), Ok(x)) = (s, m, x) else { return Err(e(VALUE)) };
    if x <= 0.0 || s.0 > m.0 || m.0 - s.0 > 365.0 * 24.0 * 60.0 * 60.0 * 1000.0 {
        return Err(e(NUM));
    }
    Ok((s, m, x))
}

pub fn tbilleq(a: &[Value]) -> Value {
    match tbill_args(a) {
        Ok((s, m, d)) => n((365.0 * d) / (360.0 - d * d360(s, m, false))),
        Err(err) => err,
    }
}

pub fn tbillprice(a: &[Value]) -> Value {
    match tbill_args(a) {
        Ok((s, m, d)) => n(100.0 * (1.0 - (d * d360(s, m, false)) / 360.0)),
        Err(err) => err,
    }
}

pub fn tbillyield(a: &[Value]) -> Value {
    match tbill_args(a) {
        Ok((s, m, pr)) => n(((100.0 - pr) * 360.0) / (pr * d360(s, m, false))),
        Err(err) => err,
    }
}
