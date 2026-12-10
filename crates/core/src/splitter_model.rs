//! Vorbild: src/modules/splitter.js (reine Teile: Grenzen des Trenners).
//! Tests: test/splitter.test.js

pub const MIN: f64 = 15.0;
pub const MAX: f64 = 85.0;

/// `Math.max(MIN, Math.min(MAX, pct))` (NaN bleibt NaN wie in JS).
pub fn clamp_split(pct: f64) -> f64 {
    if pct.is_nan() {
        return f64::NAN;
    }
    MIN.max(MAX.min(pct))
}

/// JS `Math.round` (halbe Werte nach oben).
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unter_15_wird_15() {
        assert_eq!(clamp_split(5.0), 15.0);
        assert_eq!(clamp_split(0.0), 15.0);
        assert_eq!(clamp_split(-10.0), 15.0);
    }
    #[test]
    fn ueber_85_wird_85() {
        assert_eq!(clamp_split(90.0), 85.0);
        assert_eq!(clamp_split(100.0), 85.0);
    }
    #[test]
    fn bereich_unveraendert() {
        assert_eq!(clamp_split(50.0), 50.0);
        assert_eq!(clamp_split(15.0), 15.0);
        assert_eq!(clamp_split(85.0), 85.0);
        assert_eq!(clamp_split(33.0), 33.0);
    }
    #[test]
    fn runden_wie_js() {
        assert_eq!(js_round(42.5), 43.0);
        assert_eq!(js_round(42.49), 42.0);
    }
}
