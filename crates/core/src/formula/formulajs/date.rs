//! Vorbild: Datumsfunktionen von @formulajs/formulajs 4.6.1 (lib/esm/index.mjs, Abschnitt "date-time")
//! sowie die Datumsrechnung von JavaScript (`Date.UTC`).
//!
//! Datumsobjekte werden als Millisekunden seit 1970 in Wanduhrzeit (ohne Zeitzone) behandelt,
//! siehe `datetime.rs`.

/// Tage seit 1970-01-01 fuer ein proleptisch-gregorianisches Datum (Monat 1–12).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Wie `Date.UTC(y, m0, d)` in Tagen: Monat (0-basiert) und Tag duerfen ueberlaufen.
pub fn days_from_civil_norm(y: i64, m0: i64, d: i64) -> i64 {
    let y2 = y + m0.div_euclid(12);
    let m = m0.rem_euclid(12) + 1;
    days_from_civil(y2, m, 1) + d - 1
}

/// Tage seit 1970-01-01 → (Jahr, Monat 1–12, Tag).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
