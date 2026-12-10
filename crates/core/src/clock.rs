//! Kein Vorbild im Original (Zusatz ab 1.0.5): Uhr und Zeitzone des Rechners fuer die
//! Funktionen JETZT und HEUTE der Formel-Engine.
//!
//! `entropy-core` hat keinen Zugriff auf Uhr und Zeitzone (es laeuft im Browser als WASM und im Backend nativ). Der Gastgeber
//! meldet deshalb beim Start zwei Funktionen an: die aktuelle Zeit (ms seit 1970, UTC) und den
//! Versatz der Ortszeit zu UTC (ms) fuer einen Zeitpunkt. Ohne Anmeldung gilt UTC.

use std::cell::Cell;
use std::sync::RwLock;

/// Aktuelle Zeit in ms seit 1970 (UTC).
pub type NowFn = fn() -> f64;
/// Versatz Ortszeit − UTC in ms fuer einen UTC-Zeitpunkt (ms seit 1970).
pub type OffsetFn = fn(f64) -> f64;

fn system_now() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(f64::NAN);
    #[cfg(target_arch = "wasm32")]
    f64::NAN
}

fn utc(_t: f64) -> f64 {
    0.0
}

static HOST: RwLock<(NowFn, OffsetFn)> = RwLock::new((system_now, utc));

thread_local! {
    /// Nur fuer Tests: Zeitzone dieses Threads.
    static OFFSET_OVERRIDE: Cell<Option<OffsetFn>> = const { Cell::new(None) };
}

/// Uhr und Zeitzone anmelden (UI: JavaScript-`Date`, Backend: Betriebssystem).
pub fn set_host(now: NowFn, offset: OffsetFn) {
    if let Ok(mut h) = HOST.write() {
        *h = (now, offset);
    }
}

/// Zeitzone nur fuer den aktuellen Thread setzen (Tests); `None` hebt das auf.
pub fn set_thread_offset(offset: Option<OffsetFn>) {
    OFFSET_OVERRIDE.with(|o| o.set(offset));
}

/// Aktuelle Zeit (ms seit 1970, UTC).
pub fn now_ms() -> f64 {
    HOST.read().map(|h| (h.0)()).unwrap_or(f64::NAN)
}

/// Versatz Ortszeit − UTC (ms) fuer den UTC-Zeitpunkt `t`.
pub fn offset_ms(t: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    if let Some(f) = OFFSET_OVERRIDE.with(|o| o.get()) {
        return f(t);
    }
    HOST.read().map(|h| (h.1)(t)).unwrap_or(0.0)
}

/// UTC → Ortszeit (wie `LocalTime(t)` in ECMAScript).
pub fn to_local(t: f64) -> f64 {
    t + offset_ms(t)
}

/// Jetzt in Ortszeit (ms seit 1970 als Wanduhrzeit).
pub fn local_now_ms() -> f64 {
    to_local(now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mitteleuropa: +1 h, Sommerzeit (letzter Sonntag Maerz 1:00 UTC bis letzter Sonntag Oktober 1:00 UTC) +2 h.
    pub(crate) fn berlin(t: f64) -> f64 {
        let days = (t / 86400000.0).floor() as i64;
        let (y, _, _) = crate::formula::formulajs::date::civil_from_days(days);
        let last_sunday = |m: i64| {
            let d31 = crate::formula::formulajs::date::days_from_civil(y, m, 31);
            d31 - (d31 + 4).rem_euclid(7)
        };
        let start = last_sunday(3) as f64 * 86400000.0 + 3600000.0;
        let end = last_sunday(10) as f64 * 86400000.0 + 3600000.0;
        if t >= start && t < end { 7200000.0 } else { 3600000.0 }
    }

    #[test]
    fn ortszeit_mit_sommerzeit() {
        set_thread_offset(Some(berlin));
        let t = 1_700_000_000_000.0; // November: +1 h
        assert_eq!(to_local(t) - t, 3600000.0);
        let s = 1_690_000_000_000.0; // Juli: +2 h
        assert_eq!(to_local(s) - s, 7200000.0);
        set_thread_offset(None);
        assert_eq!(offset_ms(t), 0.0);
    }
}
