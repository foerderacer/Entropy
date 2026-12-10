//! Vorbild: JavaScript-Semantik von Zahlen und Texten (ECMAScript), wie sie
//! `src/logic/formula.js`, `src/logic/sheet-model.js` und @formulajs/formulajs nutzen:
//! `String(n)`, `Number(s)`, `parseFloat`, `toFixed`, `toPrecision`, `Math.round`,
//! `Math.pow`, `toLocaleString('de-DE')` und `localeCompare`.

use std::cmp::Ordering;

/// `String(n)` fuer Zahlen (kuerzeste Darstellung wie in JavaScript).
pub fn num_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    let neg = x < 0.0;
    let (digits, n) = shortest_digits(x.abs());
    let k = digits.len() as i32;
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    if k <= n && n <= 21 {
        s.push_str(&digits);
        for _ in 0..(n - k) {
            s.push('0');
        }
    } else if 0 < n && n <= 21 {
        s.push_str(&digits[..n as usize]);
        s.push('.');
        s.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        s.push_str("0.");
        for _ in 0..(-n) {
            s.push('0');
        }
        s.push_str(&digits);
    } else {
        s.push_str(&digits[..1]);
        if k > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        s.push('e');
        let e = n - 1;
        s.push(if e >= 0 { '+' } else { '-' });
        s.push_str(&e.abs().to_string());
    }
    s
}

/// Kuerzeste Ziffernfolge und Exponent n (Wert = 0.digits * 10^n).
fn shortest_digits(ax: f64) -> (String, i32) {
    let s = format!("{:e}", ax);
    let (mant, exp) = s.split_once('e').unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0').to_string();
    let digits = if digits.is_empty() { "0".to_string() } else { digits };
    (digits, exp.parse::<i32>().unwrap() + 1)
}

/// Erhoeht eine Dezimalziffernfolge (nur Ziffern) um eins; liefert ggf. eine Stelle mehr.
fn inc_digits(d: &str) -> String {
    let mut v: Vec<u8> = d.bytes().collect();
    let mut i = v.len();
    loop {
        if i == 0 {
            v.insert(0, b'1');
            break;
        }
        i -= 1;
        if v[i] == b'9' {
            v[i] = b'0';
        } else {
            v[i] += 1;
            break;
        }
    }
    String::from_utf8(v).unwrap()
}

/// `n.toFixed(f)` (exakte Rundung, bei Gleichstand weg von null).
pub fn to_fixed(x: f64, f: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.abs() >= 1e21 || x.is_infinite() {
        return num_to_string(x);
    }
    let neg = x < 0.0;
    let ax = x.abs();
    let exact = format!("{:.*}", f + 40, ax);
    let (int_part, frac) = exact.split_once('.').unwrap();
    let keep = &frac[..f];
    let rest = &frac[f..];
    let mut digits = format!("{}{}", int_part, keep);
    let round_up = match rest.as_bytes()[0] {
        b'5'..=b'9' => true,
        _ => false,
    };
    if round_up {
        digits = inc_digits(&digits);
    }
    let il = digits.len() - f;
    let mut s = String::new();
    // -0.001.toFixed(2) ergibt "-0.00" (x < 0), -0 ergibt "0.00"
    if neg {
        s.push('-');
    }
    s.push_str(&digits[..il]);
    if f > 0 {
        s.push('.');
        s.push_str(&digits[il..]);
    }
    s
}

/// Rundet auf `p` signifikante Stellen wie `toPrecision` (exakt, Gleichstand nach oben)
/// und liefert den Zahlenwert (`+n.toPrecision(p)`).
pub fn round_precision(x: f64, p: usize) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let neg = x < 0.0;
    let ax = x.abs();
    let s = format!("{:.*e}", p - 1 + 40, ax);
    let (mant, exp) = s.split_once('e').unwrap();
    let mut e: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let mut keep = digits[..p].to_string();
    if digits.as_bytes()[p] >= b'5' {
        keep = inc_digits(&keep);
        if keep.len() > p {
            keep.truncate(p);
            e += 1;
        }
    }
    let v: f64 = format!("{}.{}e{}", &keep[..1], &keep[1..], e).parse().unwrap();
    if neg { -v } else { v }
}

/// `n.toPrecision(p)` als Text.
pub fn to_precision(x: f64, p: usize) -> String {
    if !x.is_finite() {
        return num_to_string(x);
    }
    if x == 0.0 {
        return if p > 1 { format!("0.{}", "0".repeat(p - 1)) } else { "0".into() };
    }
    let neg = x < 0.0;
    let ax = x.abs();
    let s = format!("{:.*e}", p - 1 + 40, ax);
    let (mant, exp) = s.split_once('e').unwrap();
    let mut e: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let mut m = digits[..p].to_string();
    if digits.as_bytes()[p] >= b'5' {
        m = inc_digits(&m);
        if m.len() > p {
            m.truncate(p);
            e += 1;
        }
    }
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if e < -6 || e >= p as i32 {
        out.push_str(&m[..1]);
        if p > 1 {
            out.push('.');
            out.push_str(&m[1..]);
        }
        out.push('e');
        out.push(if e >= 0 { '+' } else { '-' });
        out.push_str(&e.abs().to_string());
        return out;
    }
    if e == p as i32 - 1 {
        out.push_str(&m);
    } else if e >= 0 {
        let k = (e + 1) as usize;
        out.push_str(&m[..k]);
        out.push('.');
        out.push_str(&m[k..]);
    } else {
        out.push_str("0.");
        out.push_str(&"0".repeat((-(e + 1)) as usize));
        out.push_str(&m);
    }
    out
}

/// `Math.round` (Gleichstand nach +unendlich).
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else if f == 0.0 && x < 0.0 { -0.0 } else { f }
}

/// `Math.pow` mit den Sonderfaellen von JavaScript.
pub fn math_pow(b: f64, e: f64) -> f64 {
    if e.is_nan() {
        return f64::NAN;
    }
    if (b == 1.0 || b == -1.0) && e.is_infinite() {
        return f64::NAN;
    }
    b.powf(e)
}

/// Leerraum im Sinne von `String.prototype.trim`.
pub fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn is_decimal_literal(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - start;
    let mut frac_digits = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let fs = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - fs;
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let es = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == es {
            return false;
        }
    }
    i == b.len()
}

/// `Number(text)`.
pub fn str_to_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let lower = t.get(..2).map(|p| p.to_ascii_lowercase());
    let radix = match lower.as_deref() {
        Some("0x") => 16,
        Some("0o") => 8,
        Some("0b") => 2,
        _ => 0,
    };
    if radix != 0 {
        let rest = &t[2..];
        if rest.is_empty() || !rest.chars().all(|c| c.is_digit(radix)) {
            return f64::NAN;
        }
        let mut v = 0f64;
        for c in rest.chars() {
            v = v * radix as f64 + c.to_digit(radix).unwrap() as f64;
        }
        return v;
    }
    if is_decimal_literal(t) {
        t.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `parseFloat(text)`: laengstes gueltiges Praefix.
pub fn parse_float(s: &str) -> f64 {
    let t = s.trim_start_matches(is_js_space);
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let ds = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - ds;
    if i < b.len() && b[i] == b'.' {
        let save = i;
        i += 1;
        let fs = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - fs;
        if i - fs == 0 && digits == 0 {
            i = save;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let save = i;
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let es = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == es {
            i = save;
        }
    }
    let lit = t[..i].trim_end_matches('.');
    let lit = if lit.ends_with(['+', '-']) || lit.is_empty() { "0" } else { lit };
    lit.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt(text, 10)` als Zahl (NaN bei fehlenden Ziffern).
pub fn parse_int(s: &str) -> f64 {
    let t = s.trim_start_matches(is_js_space);
    let (neg, rest) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else {
        (false, t.strip_prefix('+').unwrap_or(t))
    };
    let d: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if d.is_empty() {
        return f64::NAN;
    }
    let v: f64 = d.parse().unwrap_or(f64::NAN);
    if neg { -v } else { v }
}

/// `n.toLocaleString('de-DE', { minimumFractionDigits: min, maximumFractionDigits: max })`.
pub fn de_num(n: f64, min: usize, max: usize) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "∞".into() } else { "-∞".into() };
    }
    let neg = n.is_sign_negative();
    let fixed = to_fixed(n.abs(), max);
    let (int_part, frac) = match fixed.split_once('.') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (fixed.clone(), String::new()),
    };
    let mut frac = frac;
    while frac.len() > min && frac.ends_with('0') {
        frac.pop();
    }
    let mut grouped = String::new();
    let len = int_part.len();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&grouped);
    if !frac.is_empty() {
        s.push(',');
        s.push_str(&frac);
    }
    s
}

// ---------- Sortierung nach Sprache (Annaeherung an ICU/localeCompare) ----------

/// Grundbuchstabe ohne Akzent (fuer die primaere Sortierstufe).
fn base_char(c: char) -> char {
    let lc = c.to_lowercase().next().unwrap_or(c);
    match lc {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ś' | 'š' | 'ş' => 's',
        'ź' | 'ž' | 'ż' => 'z',
        'ł' => 'l',
        'ř' => 'r',
        'ť' => 't',
        other => other,
    }
}

/// Primaere Gewichtsklasse: Leer-/Satzzeichen < Ziffern < Buchstaben.
fn class_of(c: char) -> u8 {
    if c.is_alphabetic() {
        2
    } else if c.is_numeric() {
        1
    } else {
        0
    }
}

fn expand(s: &str) -> Vec<char> {
    let mut v = Vec::new();
    for c in s.chars() {
        if c == 'ß' {
            v.push('s');
            v.push('s');
        } else {
            v.push(c);
        }
    }
    v
}

fn primary_cmp(a: &[char], b: &[char], numeric: bool) -> Ordering {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let (ca, cb) = (a[i], b[j]);
        if numeric && ca.is_ascii_digit() && cb.is_ascii_digit() {
            let si = i;
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let na = a[si..i].iter().collect::<String>();
            let nb = b[sj..j].iter().collect::<String>();
            let na = na.trim_start_matches('0');
            let nb = nb.trim_start_matches('0');
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if o != Ordering::Equal {
                return o;
            }
            continue;
        }
        let (ka, kb) = (class_of(ca), class_of(cb));
        if ka != kb {
            return ka.cmp(&kb);
        }
        let (ba, bb) = (base_char(ca), base_char(cb));
        if ba != bb {
            return ba.cmp(&bb);
        }
        i += 1;
        j += 1;
    }
    (a.len() - i).cmp(&(b.len() - j))
}

/// `a.localeCompare(b)` (ohne Optionen): primaer Grundbuchstabe, dann Akzent, dann
/// Kleinschreibung vor Grossschreibung.
// ABWEICHUNG: Annaeherung an die ICU-Sortierung (keine vollstaendige Kollationstabelle).
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let (ea, eb) = (expand(a), expand(b));
    let o = primary_cmp(&ea, &eb, false);
    if o != Ordering::Equal {
        return o;
    }
    // Sekundaer: Akzente
    let acc = |v: &[char]| v.iter().map(|c| { let l = c.to_lowercase().next().unwrap_or(*c); (base_char(*c) != l) as u8 }).collect::<Vec<_>>();
    let o = acc(&ea).cmp(&acc(&eb));
    if o != Ordering::Equal {
        return o;
    }
    // Tertiaer: klein vor gross
    let case = |v: &[char]| v.iter().map(|c| c.is_uppercase() as u8).collect::<Vec<_>>();
    let o = case(&ea).cmp(&case(&eb));
    if o != Ordering::Equal {
        return o;
    }
    a.cmp(b)
}

/// `a.localeCompare(b, 'de', { numeric: true, sensitivity: 'base' })`.
pub fn locale_compare_de_numeric_base(a: &str, b: &str) -> Ordering {
    primary_cmp(&expand(a), &expand(b), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_als_text() {
        assert_eq!(num_to_string(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(num_to_string(1e21), "1e+21");
        assert_eq!(num_to_string(1.5e-7), "1.5e-7");
        assert_eq!(num_to_string(0.000001), "0.000001");
        assert_eq!(num_to_string(123456789.0), "123456789");
        assert_eq!(num_to_string(-2.5), "-2.5");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(-0.001, 2), "-0.00");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(99.5, 0), "100");
        assert_eq!(round_precision(0.1 + 0.2, 12), 0.3);
        assert_eq!(to_precision(123.456, 4), "123.5");
        assert_eq!(to_precision(0.000123, 2), "0.00012");
        assert_eq!(to_precision(1234567.0, 2), "1.2e+6");
        assert_eq!(de_num(1234.5, 2, 2), "1.234,50");
        assert_eq!(de_num(-1234567.891, 0, 0), "-1.234.568");
        assert_eq!(str_to_number(" 0x1A "), 26.0);
        assert!(str_to_number("1,5").is_nan());
        assert_eq!(str_to_number(""), 0.0);
        assert_eq!(parse_float("3.5abc"), 3.5);
        assert_eq!(parse_float("5."), 5.0);
        assert!(parse_float("abc").is_nan());
        assert_eq!(math_round(-2.5), -2.0);
        assert_eq!(math_round(2.5), 3.0);
    }

    #[test]
    fn sortierung() {
        assert_eq!(locale_compare("a", "B"), Ordering::Less);
        assert_eq!(locale_compare("ä", "b"), Ordering::Less);
        assert_eq!(locale_compare("a", "a"), Ordering::Equal);
        assert_eq!(locale_compare_de_numeric_base("x2", "x10"), Ordering::Less);
        assert_eq!(locale_compare_de_numeric_base("Ä", "a"), Ordering::Equal);
    }
}
