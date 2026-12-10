//! Vorbild: src/logic/zoom-model.js
//! Zoom pro Datei-Bereich (reine Logik). Werte in Prozent.

pub const MIN_ZOOM: i64 = 50;
pub const MAX_ZOOM: i64 = 200;
pub const ZOOM_STEP: i64 = 10;

/// JS `Math.round(Number(value))`, begrenzt auf 50..=200. NaN ergibt 100.
/// (Die JS-Umwandlung `Number(...)` von Zeichenketten ist Sache des Aufrufers.)
pub fn clamp_zoom(value: f64) -> i64 {
    let n = (value + 0.5).floor();
    if !n.is_finite() {
        return 100;
    }
    (n as i64).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// `dir` > 0: hinein, sonst hinaus.
pub fn step_zoom(current: f64, dir: f64) -> i64 {
    let step = if dir > 0.0 { ZOOM_STEP } else { -ZOOM_STEP };
    clamp_zoom(clamp_zoom(current) as f64 + step as f64)
}

/// Mausrad: nach oben (negatives deltaY) zoomt hinein.
pub fn wheel_direction(delta_y: f64) -> i64 {
    if delta_y < 0.0 { 1 } else { -1 }
}

/// Schriftgroesse in px fuer Editor und Vorschau bei 100 % = 15 px.
pub fn zoom_font_px(percent: f64) -> f64 {
    clamp_zoom(percent) as f64 * 0.15
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grenzen_50_bis_200() {
        assert_eq!(MIN_ZOOM, 50);
        assert_eq!(MAX_ZOOM, 200);
        assert_eq!(clamp_zoom(10.0), 50);
        assert_eq!(clamp_zoom(999.0), 200);
        // JS: clampZoom('abc') -> NaN -> 100
        assert_eq!(clamp_zoom(f64::NAN), 100);
    }

    #[test]
    fn schritte_von_10() {
        assert_eq!(step_zoom(100.0, 1.0), 110);
        assert_eq!(step_zoom(100.0, -1.0), 90);
        assert_eq!(step_zoom(200.0, 1.0), 200);
        assert_eq!(step_zoom(50.0, -1.0), 50);
    }

    #[test]
    fn mausrad_nach_oben_zoomt_hinein() {
        assert_eq!(wheel_direction(-100.0), 1);
        assert_eq!(wheel_direction(100.0), -1);
    }

    #[test]
    fn schriftgroesse_100_prozent_ist_15_px() {
        assert!((zoom_font_px(100.0) - 15.0).abs() < 1e-9);
        assert!((zoom_font_px(200.0) - 30.0).abs() < 1e-9);
    }
}
