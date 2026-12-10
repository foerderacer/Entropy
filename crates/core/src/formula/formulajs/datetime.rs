//! Vorbild: @formulajs/formulajs 4.6.1, Abschnitt "date-time" (mit `parseDate`,
//! `serialToDate`, `dateToSerial`) und das Verhalten von JavaScript-`Date`.
//!
//! Ein `Date` wird als Millisekunden-Zeitwert nachgebildet (`JsDate`). Gerechnet wird in
//! „Wanduhrzeit“ ohne Zeitzone: Kalender und Uhrzeit ohne Sommerzeit-Spruenge, wie in Excel.
//! JETZT/HEUTE liefern die Ortszeit des Rechners (`crate::clock`).
// ABWEICHUNG: Das Original rechnet mit JavaScript-`Date` in der Ortszeit des Rechners. Dabei
// entstehen an Sommerzeit-Grenzen und bei ISO-Datumstexten Fehler (Berlin: DATEVALUE("2020-01-15")
// = 43845,0417 statt 43845; HOUR(45382,1) = 3 statt 2). Hier wie in Excel ohne diese Fehler.
// ABWEICHUNG: Texte werden mit einem vereinfachten Nachbau des V8-Datumsparsers gelesen
// (ISO-Formate, "M/D/YYYY", "YYYY/MM/DD", "M-D-YYYY", Monatsnamen, Uhrzeit mit AM/PM).

use super::date::{civil_from_days, days_from_civil};
use super::*;

const MS_DAY: f64 = 86400000.0;

/// JavaScript-`Date` (Zeitwert in ms, NaN = ungueltig).
#[derive(Clone, Copy, Debug)]
pub(crate) struct JsDate(pub f64);

fn to_int(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.trunc() }
}

/// MakeDay (Ergebnis in Tagen).
fn make_day(y: f64, m: f64, d: f64) -> f64 {
    if !y.is_finite() || !m.is_finite() || !d.is_finite() {
        return f64::NAN;
    }
    let (y, m, d) = (to_int(y), to_int(m), to_int(d));
    let ym = y + (m / 12.0).floor();
    if ym.abs() > 400000.0 {
        return f64::NAN;
    }
    let mn = m.rem_euclid(12.0);
    days_from_civil(ym as i64, mn as i64 + 1, 1) as f64 + d - 1.0
}

fn make_time(h: f64, mi: f64, s: f64, ms: f64) -> f64 {
    if !h.is_finite() || !mi.is_finite() || !s.is_finite() || !ms.is_finite() {
        return f64::NAN;
    }
    to_int(h) * 3600000.0 + to_int(mi) * 60000.0 + to_int(s) * 1000.0 + to_int(ms)
}

fn time_clip(t: f64) -> f64 {
    if !t.is_finite() || t.abs() > 8.64e15 { f64::NAN } else { to_int(t) + 0.0 }
}

impl JsDate {
    /// `new Date(y, m, d, h, mi, s)` (Jahre 0–99 → 1900–1999)
    pub(crate) fn new_local(y: f64, m: f64, d: f64, h: f64, mi: f64, s: f64) -> JsDate {
        let mut yr = y;
        if !y.is_nan() {
            let yi = to_int(y);
            if (0.0..=99.0).contains(&yi) {
                yr = 1900.0 + yi;
            }
        }
        JsDate(time_clip(make_day(yr, m, d) * MS_DAY + make_time(h, mi, s, 0.0)))
    }
    pub(crate) fn ymd(y: f64, m: f64, d: f64) -> JsDate {
        Self::new_local(y, m, d, 0.0, 0.0, 0.0)
    }
    /// Jetzt als Ortszeit (Uhr und Zeitzone des Rechners ueber `crate::clock`, ab 1.0.5).
    pub(crate) fn now() -> JsDate {
        JsDate(crate::clock::local_now_ms())
    }
    pub(crate) fn invalid(&self) -> bool {
        self.0.is_nan()
    }
    fn day_num(&self) -> f64 {
        (self.0 / MS_DAY).floor()
    }
    fn civil(&self) -> (f64, f64, f64) {
        if self.invalid() {
            return (f64::NAN, f64::NAN, f64::NAN);
        }
        let (y, m, d) = civil_from_days(self.day_num() as i64);
        (y as f64, (m - 1) as f64, d as f64)
    }
    fn time_in_day(&self) -> f64 {
        self.0 - self.day_num() * MS_DAY
    }
    pub(crate) fn year(&self) -> f64 {
        self.civil().0
    }
    pub(crate) fn month(&self) -> f64 {
        self.civil().1
    }
    pub(crate) fn date(&self) -> f64 {
        self.civil().2
    }
    pub(crate) fn hours(&self) -> f64 {
        (self.time_in_day() / 3600000.0).floor()
    }
    pub(crate) fn minutes(&self) -> f64 {
        ((self.time_in_day() / 60000.0).floor()) % 60.0
    }
    pub(crate) fn seconds(&self) -> f64 {
        ((self.time_in_day() / 1000.0).floor()) % 60.0
    }
    pub(crate) fn day(&self) -> f64 {
        if self.invalid() { f64::NAN } else { (self.day_num() + 4.0).rem_euclid(7.0) }
    }
    fn set_ymd(&mut self, y: f64, m: f64, d: f64) {
        let t = if self.invalid() { 0.0 } else { self.time_in_day() };
        self.0 = time_clip(make_day(y, m, d) * MS_DAY + t);
    }
    pub(crate) fn set_full_year(&mut self, y: f64) {
        let (m, d) = if self.invalid() { (0.0, 1.0) } else { (self.month(), self.date()) };
        let t = if self.invalid() { 0.0 } else { self.time_in_day() };
        self.0 = time_clip(make_day(y, m, d) * MS_DAY + t);
    }
    pub(crate) fn set_month(&mut self, m: f64) {
        if self.invalid() {
            return;
        }
        let (y, d) = (self.year(), self.date());
        self.set_ymd(y, m, d);
    }
    pub(crate) fn set_date(&mut self, d: f64) {
        if self.invalid() {
            return;
        }
        let (y, m) = (self.year(), self.month());
        self.set_ymd(y, m, d);
    }
    /// `setHours(0, 0, 0, 0)`
    pub(crate) fn start_of_day(&self) -> JsDate {
        if self.invalid() {
            return *self;
        }
        JsDate(self.day_num() * MS_DAY)
    }
}

/// Ergebnis-Datum wie im Original ueber `dateToSerial` der Engine (Sekundengenau).
pub(crate) fn dv(d: JsDate) -> Value {
    if d.invalid() {
        return n(f64::NAN);
    }
    n(crate::formula::date_to_serial(d.year() as i64, d.month() as i64, d.date() as i64, d.hours() as i64, d.minutes() as i64, d.seconds() as i64))
}

/// `ensureDate(d)`: `new Date(d)` (Zahl = Millisekunden seit 1970, Text = `Date.parse`).
pub(crate) fn ensure_date(v: Option<&Value>) -> JsDate {
    JsDate(match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => *b as i32 as f64,
        Some(Value::Num(x)) => time_clip(*x),
        Some(other) => js_date_parse(&jstr(Some(other))),
    })
}

/// `serialToDate`
pub(crate) fn serial_to_date(serial: f64) -> JsDate {
    let mut serial = serial;
    if serial < 60.0 {
        serial += 1.0;
    }
    let utc_days = (serial - 25569.0).floor();
    let info = JsDate(time_clip(utc_days * 86400.0 * 1000.0));
    let frac = serial - serial.floor() + 0.0000001;
    let mut total = (86400.0 * frac).floor();
    let seconds = total % 60.0;
    total -= seconds;
    let hours = (total / 3600.0).floor();
    let minutes = (total / 60.0).floor() % 60.0;
    let (mut days, mut month) = (info.date(), info.month());
    if (60.0..61.0).contains(&serial) {
        days = 29.0;
        month = 1.0;
    }
    JsDate::new_local(info.year(), month, days, hours, minutes, seconds)
}

/// `dateToSerial` von formulajs.
fn fj_date_to_serial(d: JsDate) -> f64 {
    let d1900 = JsDate::ymd(1900.0, 0.0, 1.0);
    let add_on = if d.0 > -22038912e5 { 2.0 } else { 1.0 };
    ((d.0 - d1900.0) / MS_DAY).ceil() + add_on
}

/// `parseDate`
pub(crate) fn parse_date(v: Option<&Value>) -> Result<JsDate, Value> {
    let from_num = |d: f64| -> Result<JsDate, Value> {
        if d < 0.0 || d >= 2958466.0 {
            return Err(e(NUM));
        }
        Ok(serial_to_date(d))
    };
    match v {
        None | Some(Value::Err(_)) => Err(e(VALUE)),
        Some(Value::Num(x)) if x.is_nan() => Err(e(VALUE)),
        Some(Value::Num(x)) => from_num(*x),
        Some(Value::Null) | Some(Value::Bool(_)) => from_num(f64::NAN),
        Some(Value::Str(s)) => {
            if !jsnum::str_to_number(s).is_nan() {
                return from_num(jsnum::parse_float(s));
            }
            let d = if ymd_suffix(s) { js_date_parse(&format!("{}T00:00:00.000", s)) } else { js_date_parse(s) };
            if d.is_nan() { Err(e(VALUE)) } else { Ok(JsDate(d)) }
        }
        Some(a @ Value::Arr(_)) => {
            let s = jstr(Some(a));
            if !jsnum::str_to_number(&s).is_nan() { from_num(jsnum::parse_float(&s)) } else { Err(e(VALUE)) }
        }
    }
}

/// `/(\d{4})-(\d\d?)-(\d\d?)$/.test(s)`
fn ymd_suffix(s: &str) -> bool {
    regex::Regex::new(r"(\d{4})-(\d\d?)-(\d\d?)$").unwrap().is_match(s)
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// `Date.parse(s)` (vereinfachter Nachbau, Ortszeit = UTC). NaN bei ungueltigem Text.
pub(crate) fn js_date_parse(s: &str) -> f64 {
    let s = s.trim();
    // ISO-Format
    let iso = regex::Regex::new(r"^([+-]\d{6}|\d{4})(?:-(\d{2})(?:-(\d{2}))?)?(?:[T ](\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,9}))?)?)?(Z|[+-]\d{2}:\d{2})?$").unwrap();
    if let Some(c) = iso.captures(s) {
        let g = |i: usize, d: f64| c.get(i).map(|m| m.as_str().parse::<f64>().unwrap_or(f64::NAN)).unwrap_or(d);
        let (y, mo, d) = (g(1, 0.0), g(2, 1.0), g(3, 1.0));
        let (h, mi, se) = (g(4, 0.0), g(5, 0.0), g(6, 0.0));
        let ms = c.get(7).map(|m| format!("0.{}", m.as_str()).parse::<f64>().unwrap_or(0.0) * 1000.0).unwrap_or(0.0).floor();
        if !(1.0..=12.0).contains(&mo) || d < 1.0 || d > days_in_month(y, mo - 1.0) || h > 24.0 || mi > 59.0 || se > 59.0 || (h == 24.0 && (mi > 0.0 || se > 0.0 || ms > 0.0)) {
            return f64::NAN;
        }
        let mut t = make_day(y, mo - 1.0, d) * MS_DAY + make_time(h, mi, se, ms);
        if let Some(z) = c.get(8) {
            let z = z.as_str();
            if z != "Z" {
                let sign = if z.starts_with('-') { -1.0 } else { 1.0 };
                let hh: f64 = z[1..3].parse().unwrap_or(0.0);
                let mm: f64 = z[4..6].parse().unwrap_or(0.0);
                t -= sign * (hh * 3600000.0 + mm * 60000.0);
            }
        }
        return time_clip(t);
    }
    legacy_parse(s)
}

fn days_in_month(y: f64, m0: f64) -> f64 {
    make_day(y, m0 + 1.0, 1.0) - make_day(y, m0, 1.0)
}

fn legacy_parse(s: &str) -> f64 {
    let lower = s.to_lowercase();
    let tok_re = regex::Regex::new(r"(\d+):(\d+)(?::(\d+)(?:\.(\d+))?)?|\d+|[a-z]+|[^\sa-z\d]").unwrap();
    let mut nums: Vec<(f64, usize)> = Vec::new();
    let mut month: Option<f64> = None;
    let mut time: Option<(f64, f64, f64)> = None;
    let mut ampm: Option<bool> = None;
    let mut prev_sep = ' ';
    let mut tz_off: Option<f64> = None;
    for m in tok_re.captures_iter(&lower) {
        let t = m.get(0).unwrap().as_str();
        if m.get(1).is_some() {
            if time.is_some() {
                return f64::NAN;
            }
            let p = |i: usize| m.get(i).map(|x| x.as_str().parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0);
            time = Some((p(1), p(2), p(3)));
        } else if t.chars().all(|c| c.is_ascii_digit()) {
            if prev_sep == '+' || prev_sep == '-' && time.is_some() {
                // Zeitzonenversatz "+0100"
                let v: f64 = t.parse().unwrap_or(0.0);
                let (hh, mm) = if t.len() > 2 { ((v / 100.0).floor(), v % 100.0) } else { (v, 0.0) };
                let off = hh * 60.0 + mm;
                tz_off = Some(if prev_sep == '-' { -off } else { off });
            } else {
                nums.push((t.parse().unwrap_or(f64::NAN), t.len()));
            }
        } else if t.chars().all(|c| c.is_ascii_alphabetic()) {
            if t == "am" || t == "pm" {
                ampm = Some(t == "pm");
            } else if t == "t" || t == "z" || t == "gmt" || t == "utc" || t == "ut" {
                if t != "t" {
                    tz_off = Some(tz_off.unwrap_or(0.0));
                }
            } else if t.len() >= 3 && MONTHS.iter().any(|mm| t.starts_with(mm)) {
                if month.is_some() {
                    return f64::NAN;
                }
                month = Some(MONTHS.iter().position(|mm| t.starts_with(mm)).unwrap() as f64);
            } else if t.len() >= 3 && WEEKDAYS.iter().any(|w| t.starts_with(w)) {
                // Wochentag wird ignoriert
            } else {
                return f64::NAN;
            }
            prev_sep = ' ';
            continue;
        } else {
            let c = t.chars().next().unwrap();
            if !matches!(c, '/' | '-' | ',' | '.' | '+' | '(' | ')') {
                return f64::NAN;
            }
            if c == '.' && month.is_none() && nums.len() >= 1 && time.is_none() {
                return f64::NAN; // "15.01.2020" ist ungueltig
            }
            prev_sep = c;
            continue;
        }
        prev_sep = ' ';
    }
    let fix_year = |y: f64, len: usize| if len <= 2 { if y < 50.0 { y + 2000.0 } else { y + 1900.0 } } else { y };
    let (y, mo, d) = match (month, nums.as_slice()) {
        (Some(mo), [(a, la), (b, lb)]) => {
            if *la >= 3 || *a > 31.0 { (fix_year(*a, *la), mo, *b) } else { (fix_year(*b, *lb), mo, *a) }
        }
        (Some(mo), [(a, la)]) => {
            if *la >= 3 || *a > 31.0 { (*a, mo, 1.0) } else { return f64::NAN }
        }
        (None, [(a, la), (b, _), (c, lc)]) => {
            if *la >= 3 || *a > 31.0 { (*a, *b - 1.0, *c) } else { (fix_year(*c, *lc), *a - 1.0, *b) }
        }
        (None, [(a, la)]) if *la == 4 && time.is_none() => (*a, 0.0, 1.0),
        _ => return f64::NAN,
    };
    if !(0.0..12.0).contains(&mo) || d < 1.0 || d > days_in_month(y, mo) {
        return f64::NAN;
    }
    let (mut h, mi, se) = time.unwrap_or((0.0, 0.0, 0.0));
    if let Some(pm) = ampm {
        if h > 12.0 {
            return f64::NAN;
        }
        if h == 12.0 {
            h = 0.0;
        }
        if pm {
            h += 12.0;
        }
    }
    if h > 24.0 || mi > 59.0 || se > 59.0 {
        return f64::NAN;
    }
    let mut t = make_day(y, mo, d) * MS_DAY + make_time(h, mi, se, 0.0);
    if let Some(off) = tz_off {
        t -= off * 60000.0;
    }
    time_clip(t)
}

/// Index in ein JS-Array ueber `String(x)`.
fn js_index(v: Option<&Value>) -> Option<usize> {
    let s = jstr(v);
    if s == "0" || (!s.is_empty() && !s.starts_with('0') && s.chars().all(|c| c.is_ascii_digit()) && s.len() < 10) {
        s.parse().ok()
    } else {
        None
    }
}

const WEEK_STARTS: [Option<f64>; 18] = [None, Some(0.0), Some(1.0), None, None, None, None, None, None, None, None, Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0), Some(6.0), Some(0.0)];
const WEEK_TYPES: [&[f64]; 18] = [
    &[],
    &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
    &[7.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
    &[6.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
    &[],
    &[],
    &[],
    &[],
    &[],
    &[],
    &[],
    &[7.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
    &[6.0, 7.0, 1.0, 2.0, 3.0, 4.0, 5.0],
    &[5.0, 6.0, 7.0, 1.0, 2.0, 3.0, 4.0],
    &[4.0, 5.0, 6.0, 7.0, 1.0, 2.0, 3.0],
    &[3.0, 4.0, 5.0, 6.0, 7.0, 1.0, 2.0],
    &[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 1.0],
    &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
];
const WEEKEND_TYPES: [Option<&[f64]>; 18] = [
    Some(&[]),
    Some(&[6.0, 0.0]),
    Some(&[0.0, 1.0]),
    Some(&[1.0, 2.0]),
    Some(&[2.0, 3.0]),
    Some(&[3.0, 4.0]),
    Some(&[4.0, 5.0]),
    Some(&[5.0, 6.0]),
    None,
    None,
    None,
    Some(&[0.0, 0.0]),
    Some(&[1.0, 1.0]),
    Some(&[2.0, 2.0]),
    Some(&[3.0, 3.0]),
    Some(&[4.0, 4.0]),
    Some(&[5.0, 5.0]),
    Some(&[6.0, 6.0]),
];

fn weekend_type(v: Option<&Value>) -> Option<&'static [f64]> {
    js_index(v).and_then(|i| WEEKEND_TYPES.get(i).copied().flatten())
}

macro_rules! date_or_ret {
    ($v:expr) => {
        match parse_date($v) {
            Ok(d) => d,
            Err(x) => return x,
        }
    };
}

pub fn date(a: &[Value]) -> Value {
    let v = match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => v,
        Err(x) => return x,
    };
    let d = JsDate::ymd(v[0], v[1] - 1.0, v[2]);
    if d.year() < 0.0 {
        return e(NUM);
    }
    dv(d)
}

pub(crate) fn days_f(end: JsDate, start: JsDate) -> f64 {
    fj_date_to_serial(end.start_of_day()) - fj_date_to_serial(start.start_of_day())
}

pub fn datedif(a: &[Value]) -> Value {
    let unit = match arg(a, 2) {
        Some(Value::Str(s)) => s.to_uppercase(),
        _ => return e(VALUE), // toUpperCase auf Nicht-Text → TypeError
    };
    let (Ok(mut sd), Ok(ed)) = (parse_date(arg(a, 0)), parse_date(arg(a, 1))) else { return e(VALUE) };
    let (sy, sm, sdd) = (sd.year(), sd.month(), sd.date());
    let (ey, em, edd) = (ed.year(), ed.month(), ed.date());
    match unit.as_str() {
        "Y" => match yearfrac_f(sd, ed, &n(0.0)) {
            Some(x) => n(x.floor()),
            None => n(f64::NAN),
        },
        "D" => n(days_f(ed, sd)),
        "M" | "YM" => {
            let mut r = em - sm + 12.0 * (ey - sy);
            if edd < sdd {
                r -= 1.0;
            }
            if unit == "YM" {
                r %= 12.0;
            }
            n(r)
        }
        "MD" => {
            if sdd <= edd {
                n(edd - sdd)
            } else {
                if em == 0.0 {
                    sd.set_full_year(ey - 1.0);
                    sd.set_month(12.0);
                } else {
                    sd.set_full_year(ey);
                    sd.set_month(em - 1.0);
                }
                n(days_f(ed, sd))
            }
        }
        "YD" => {
            if em > sm || (em == sm && edd < sdd) {
                sd.set_full_year(ey);
            } else {
                sd.set_full_year(ey - 1.0);
            }
            n(days_f(ed, sd))
        }
        _ => Value::Null,
    }
}

pub fn datevalue(a: &[Value]) -> Value {
    let Some(Value::Str(s)) = arg(a, 0) else { return e(VALUE) };
    let t = js_date_parse(s);
    if t.is_nan() {
        return e(VALUE);
    }
    dv(JsDate(t))
}

pub fn day(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).date())
}

pub fn days(a: &[Value]) -> Value {
    let end = date_or_ret!(arg(a, 0));
    let start = date_or_ret!(arg(a, 1));
    n(days_f(end, start))
}

pub fn days360(a: &[Value]) -> Value {
    let m = or_falsy(arg(a, 2), Value::Str("false".into()));
    let method = parse_bool(Some(&m));
    let sd = date_or_ret!(arg(a, 0));
    let ed = date_or_ret!(arg(a, 1));
    let method = match method {
        Ok(b) => b,
        Err(x) => return x,
    };
    let sm = sd.month();
    let mut em = ed.month();
    let (sdd, edd);
    if method {
        sdd = if sd.date() == 31.0 { 30.0 } else { sd.date() };
        edd = if ed.date() == 31.0 { 30.0 } else { ed.date() };
    } else {
        let smd = JsDate::ymd(sd.year(), sm + 1.0, 0.0).date();
        let emd = JsDate::ymd(ed.year(), em + 1.0, 0.0).date();
        sdd = if sd.date() == smd { 30.0 } else { sd.date() };
        if ed.date() == emd {
            if sdd < 30.0 {
                em += 1.0;
                edd = 1.0;
            } else {
                edd = 30.0;
            }
        } else {
            edd = ed.date();
        }
    }
    n(360.0 * (ed.year() - sd.year()) + 30.0 * (em - sm) + (edd - sdd))
}

pub fn edate(a: &[Value]) -> Value {
    let mut d = date_or_ret!(arg(a, 0));
    if is_nan(arg(a, 1)) {
        return e(VALUE);
    }
    let mut stored = d.date();
    d.set_date(1.0);
    let months = parse_int_v(arg(a, 1));
    d.set_month(d.month() + months);
    let tm = d.month();
    if stored > 28.0 {
        let mut dim = if tm >= 0.0 && tm < 12.0 { [31.0, 28.0, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0][tm as usize] } else { f64::NAN };
        let ty = d.year();
        if tm == 1.0 && ((ty % 4.0 == 0.0 && ty % 100.0 != 0.0) || ty % 400.0 == 0.0) {
            dim = 29.0;
        }
        stored = if dim.is_nan() || stored.is_nan() { f64::NAN } else { stored.min(dim) };
    }
    if stored.is_nan() {
        d.0 = f64::NAN;
    } else {
        d.set_date(stored);
    }
    dv(d)
}

pub fn eomonth(a: &[Value]) -> Value {
    let d = date_or_ret!(arg(a, 0));
    if is_nan(arg(a, 1)) {
        return e(VALUE);
    }
    let months = parse_int_v(arg(a, 1));
    dv(JsDate::ymd(d.year(), d.month() + months + 1.0, 0.0))
}

pub fn hour(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).hours())
}

fn isoweeknum_f(d: JsDate) -> f64 {
    let mut d = d.start_of_day();
    let wd = d.day();
    d.set_date(d.date() + 4.0 - if wd == 0.0 { 7.0 } else { wd });
    let ys = JsDate::ymd(d.year(), 0.0, 1.0);
    (((d.0 - ys.0) / 86400000.0 + 1.0) / 7.0).ceil()
}

pub fn isoweeknum(a: &[Value]) -> Value {
    n(isoweeknum_f(date_or_ret!(arg(a, 0))))
}

pub fn minute(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).minutes())
}

pub fn month(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).month() + 1.0)
}

/// Feiertagsliste (`holidays`) → Daten.
fn holidays(v: Option<&Value>) -> Result<Vec<JsDate>, Value> {
    let list: Vec<Value> = match v {
        None => vec![],
        Some(Value::Arr(x)) => x.clone(),
        Some(x) => vec![x.clone()],
    };
    list.iter().map(|h| parse_date(Some(h))).collect()
}

fn same_day(a: &JsDate, b: &JsDate) -> bool {
    a.date() == b.date() && a.month() == b.month() && a.year() == b.year()
}

fn networkdays_intl_v(start: Option<&Value>, end: Option<&Value>, weekend: Option<&Value>, hol: Option<&Value>) -> Value {
    let start = date_or_ret!(start);
    let end = date_or_ret!(end);
    let mut mask: Option<Vec<f64>> = None;
    let wk: Option<&[f64]> = match weekend {
        None => WEEKEND_TYPES[1],
        Some(Value::Str(s)) if regex::Regex::new(r"^[0|1]{7}$").unwrap().is_match(s) => {
            let idx = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0];
            mask = Some(s.chars().enumerate().filter(|(_, c)| *c == '1').map(|(i, _)| idx[i]).collect());
            Some(&[])
        }
        w => weekend_type(w),
    };
    let Some(wk) = wk else { return e(VALUE) };
    let hol = match holidays(hol) {
        Ok(h) => h,
        Err(x) => return x,
    };
    let days = jsnum::math_round((end.0 - start.0) / MS_DAY) + 1.0;
    let mut total = days;
    let mut day = start;
    let mut i = 0.0;
    while i < days {
        let d = day.day();
        let mut dec = match &mask {
            Some(m) => m.contains(&d),
            None => Some(&d) == wk.first() || Some(&d) == wk.get(1),
        };
        if hol.iter().any(|h| same_day(h, &day)) {
            dec = true;
        }
        if dec {
            total -= 1.0;
        }
        day.set_date(day.date() + 1.0);
        i += 1.0;
    }
    n(total)
}

pub fn networkdays(a: &[Value]) -> Value {
    networkdays_intl_v(arg(a, 0), arg(a, 1), Some(&n(1.0)), arg(a, 2))
}
pub fn networkdays_intl(a: &[Value]) -> Value {
    networkdays_intl_v(arg(a, 0), arg(a, 1), arg(a, 2), arg(a, 3))
}

pub fn now(_a: &[Value]) -> Value {
    dv(JsDate::now())
}

pub fn second(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).seconds())
}

pub fn time(a: &[Value]) -> Value {
    match nums_or_value(a, &[0, 1, 2]) {
        Ok(v) => {
            if v[0] < 0.0 || v[1] < 0.0 || v[2] < 0.0 {
                return e(NUM);
            }
            n((3600.0 * v[0] + 60.0 * v[1] + v[2]) / 86400.0)
        }
        Err(x) => x,
    }
}

pub fn timevalue(a: &[Value]) -> Value {
    let d = date_or_ret!(arg(a, 0));
    n((3600.0 * d.hours() + 60.0 * d.minutes() + d.seconds()) / 86400.0)
}

pub fn today(_a: &[Value]) -> Value {
    dv(JsDate::now().start_of_day())
}

pub fn weekday(a: &[Value]) -> Value {
    let d = date_or_ret!(arg(a, 0));
    let rt = or_undef(arg(a, 1), n(1.0));
    let Some(types) = js_index(Some(&rt)).and_then(|i| WEEK_TYPES.get(i)) else { return e(VALUE) };
    let wd = d.day();
    if wd.is_nan() {
        return Value::Null;
    }
    types.get(wd as usize).map(|x| n(*x)).unwrap_or(Value::Null)
}

pub fn weeknum(a: &[Value]) -> Value {
    let d = date_or_ret!(arg(a, 0));
    let rt = or_undef(arg(a, 1), n(1.0));
    if matches!(rt, Value::Num(x) if x == 21.0) {
        return n(isoweeknum_f(d));
    }
    let ws = js_index(Some(&rt)).and_then(|i| WEEK_STARTS.get(i).copied().flatten()).unwrap_or(f64::NAN);
    let jan = JsDate::ymd(d.year(), 0.0, 1.0);
    let inc = if jan.day() < ws { 1.0 } else { 0.0 };
    let jan_ms = jan.0 - (jan.day() - ws).abs() * 24.0 * 60.0 * 60.0 * 1000.0;
    n(((d.0 - jan_ms) / (1000.0 * 60.0 * 60.0 * 24.0) / 7.0 + 1.0).floor() + inc)
}

fn workday_intl_v(start: Option<&Value>, days: Option<&Value>, weekend: Option<&Value>, hol: Option<&Value>) -> Value {
    let mut sd = date_or_ret!(start);
    let days = match parse_number(days) {
        Ok(d) => d,
        Err(x) => return x,
    };
    let wk = match weekend {
        None => WEEKEND_TYPES[1],
        w => weekend_type(w),
    };
    let Some(wk) = wk else { return e(VALUE) };
    let hol = match holidays(hol) {
        Ok(h) => h,
        Err(x) => return x,
    };
    let sign = if days > 0.0 { 1.0 } else if days < 0.0 { -1.0 } else { days };
    let mut d = 0.0;
    while d < days * sign {
        sd.set_date(sd.date() + sign);
        if sd.invalid() {
            break;
        }
        let day = sd.day();
        if Some(&day) == wk.first() || Some(&day) == wk.get(1) {
            continue;
        }
        if hol.iter().any(|h| same_day(h, &sd)) {
            d -= 1.0;
        }
        d += 1.0;
    }
    if sd.year() < 1900.0 {
        return e(VALUE);
    }
    dv(sd)
}

pub fn workday(a: &[Value]) -> Value {
    workday_intl_v(arg(a, 0), arg(a, 1), Some(&n(1.0)), arg(a, 2))
}
pub fn workday_intl(a: &[Value]) -> Value {
    workday_intl_v(arg(a, 0), arg(a, 1), arg(a, 2), arg(a, 3))
}

pub fn year(a: &[Value]) -> Value {
    n(date_or_ret!(arg(a, 0)).year())
}

fn is_leap_year(y: f64) -> bool {
    JsDate::ymd(y, 1.0, 29.0).month() == 1.0
}

fn days_between(s: JsDate, e: JsDate) -> f64 {
    ((e.0 - s.0) / 1000.0 / 60.0 / 60.0 / 24.0).ceil()
}

/// YEARFRAC mit bereits gelesenen Daten; None = `undefined` (unbekannte Basis).
pub(crate) fn yearfrac_f(sdt: JsDate, edt: JsDate, basis: &Value) -> Option<f64> {
    let mut sd = sdt.date();
    let sm = sdt.month() + 1.0;
    let sy = sdt.year();
    let mut ed = edt.date();
    let em = edt.month() + 1.0;
    let ey = edt.year();
    let Value::Num(b) = basis else { return None };
    match *b {
        x if x == 0.0 => {
            if sd == 31.0 && ed == 31.0 {
                sd = 30.0;
                ed = 30.0;
            } else if sd == 31.0 {
                sd = 30.0;
            } else if sd == 30.0 && ed == 31.0 {
                ed = 30.0;
            }
            Some((ed + em * 30.0 + ey * 360.0 - (sd + sm * 30.0 + sy * 360.0)) / 360.0)
        }
        x if x == 1.0 => {
            let feb29_between = |d1: JsDate, d2: JsDate| -> bool {
                let y1 = d1.year();
                let m1 = JsDate::ymd(y1, 2.0, 1.0);
                if is_leap_year(y1) && d1.0 < m1.0 && d2.0 >= m1.0 {
                    return true;
                }
                let y2 = d2.year();
                let m2 = JsDate::ymd(y2, 2.0, 1.0);
                is_leap_year(y2) && d2.0 >= m2.0 && d1.0 < m2.0
            };
            let mut ylength = 365.0;
            if sy == ey || (sy + 1.0 == ey && (sm > em || (sm == em && sd >= ed))) {
                if (sy == ey && is_leap_year(sy)) || feb29_between(sdt, edt) || (em == 1.0 && ed == 29.0) {
                    ylength = 366.0;
                }
                return Some(days_between(sdt, edt) / ylength);
            }
            let years = ey - sy + 1.0;
            let days = (JsDate::ymd(ey + 1.0, 0.0, 1.0).0 - JsDate::ymd(sy, 0.0, 1.0).0) / 1000.0 / 60.0 / 60.0 / 24.0;
            Some(days_between(sdt, edt) / (days / years))
        }
        x if x == 2.0 => Some(days_between(sdt, edt) / 360.0),
        x if x == 3.0 => Some(days_between(sdt, edt) / 365.0),
        x if x == 4.0 => Some((ed + em * 30.0 + ey * 360.0 - (sd + sm * 30.0 + sy * 360.0)) / 360.0),
        _ => None,
    }
}

pub fn yearfrac(a: &[Value]) -> Value {
    let sd = date_or_ret!(arg(a, 0));
    let ed = date_or_ret!(arg(a, 1));
    let basis = or_falsy(arg(a, 2), n(0.0));
    match yearfrac_f(sd, ed, &basis) {
        Some(x) => n(x),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_parse() {
        let iso = |s: &str| {
            let t = js_date_parse(s);
            if t.is_nan() { None } else { Some((JsDate(t).year(), JsDate(t).month() + 1.0, JsDate(t).date(), JsDate(t).hours(), JsDate(t).minutes())) }
        };
        assert_eq!(iso("12:30"), None);
        assert_eq!(iso("2020-01-15"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("1/15/2020 13:45"), Some((2020.0, 1.0, 15.0, 13.0, 45.0)));
        assert_eq!(iso("January 15, 2020"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("15 January 2020"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("Jan 15 2020 10:00 PM"), Some((2020.0, 1.0, 15.0, 22.0, 0.0)));
        assert_eq!(iso("2020/01/15"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("15.01.2020"), None);
        assert_eq!(iso("2020-01-15 10:20"), Some((2020.0, 1.0, 15.0, 10.0, 20.0)));
        assert_eq!(iso("x"), None);
        assert_eq!(iso("2020"), Some((2020.0, 1.0, 1.0, 0.0, 0.0)));
        assert_eq!(iso("1-15-2020"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("Wed Jan 15 2020"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("15-Jan-2020"), Some((2020.0, 1.0, 15.0, 0.0, 0.0)));
        assert_eq!(iso("2020-1-5T00:00:00.000"), Some((2020.0, 1.0, 5.0, 0.0, 0.0)));
    }
}
