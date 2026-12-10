//! Vorbild: src/logic/bar-fit.js
//! Kopfzeile mit hoechstens zwei Zeilen (reine Logik, ohne DOM).
//!
//! Die Elemente einer Kopfzeile laufen wie in einem umbrechenden Flex-Container von
//! links nach rechts. Passt alles in max_rows Zeilen, bleibt alles sichtbar. Sonst
//! bleiben so viele Elemente sichtbar, dass dahinter noch der Knopf "mehr" (Pfeil)
//! in die letzte Zeile passt; der Rest kommt hinter den Pfeil.

/// Anzahl der Zeilen, wenn die Elemente (Breiten in px) in eine Zeile der Breite max_width umbrechen.
pub fn count_rows(widths: &[f64], gap: f64, max_width: f64) -> usize {
    let Some((&first, rest)) = widths.split_first() else {
        return 0;
    };
    let mut rows = 1;
    let mut x = first;
    for &w in rest {
        if x + gap + w > max_width {
            rows += 1;
            x = w;
        } else {
            x += gap + w;
        }
    }
    rows
}

/// Parameter von `fit_count` (JS-Objekt mit Standardwerten gap 6, max_rows 2, more_width 24, fixed 1).
#[derive(Debug, Clone, Copy)]
pub struct FitOptions<'a> {
    /// Breiten in Reihenfolge
    pub widths: &'a [f64],
    pub gap: f64,
    pub max_width: f64,
    pub max_rows: usize,
    /// Breite des Pfeil-Knopfes
    pub more_width: f64,
    /// die ersten `fixed` Elemente (z. B. der Titel) bleiben immer
    pub fixed: usize,
}

impl<'a> FitOptions<'a> {
    pub fn new(widths: &'a [f64], max_width: f64) -> Self {
        FitOptions { widths, gap: 6.0, max_width, max_rows: 2, more_width: 24.0, fixed: 1 }
    }
}

/// Wie viele der Elemente bleiben sichtbar?
pub fn fit_count(o: &FitOptions) -> usize {
    let n = o.widths.len();
    if n <= o.fixed || o.max_width <= 0.0 {
        return n;
    }
    if count_rows(o.widths, o.gap, o.max_width) <= o.max_rows {
        return n;
    }
    for k in (o.fixed..n).rev() {
        let mut with_more = o.widths[..k].to_vec();
        with_more.push(o.more_width);
        if count_rows(&with_more, o.gap, o.max_width) <= o.max_rows {
            return k;
        }
    }
    o.fixed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_rows_alles_in_einer_zeile() {
        assert_eq!(count_rows(&[50.0, 50.0, 50.0], 10.0, 400.0), 1);
    }

    #[test]
    fn count_rows_bricht_um() {
        assert_eq!(count_rows(&[100.0, 100.0, 100.0], 10.0, 250.0), 2);
        assert_eq!(count_rows(&[100.0, 100.0, 100.0], 10.0, 200.0), 3);
    }

    #[test]
    fn count_rows_leer() {
        assert_eq!(count_rows(&[], 10.0, 200.0), 0);
    }

    #[test]
    fn alles_passt_in_zwei_zeilen_nichts_wird_versteckt() {
        let w = [100.0, 80.0, 80.0, 80.0];
        let o = FitOptions { gap: 6.0, ..FitOptions::new(&w, 250.0) };
        assert_eq!(fit_count(&o), 4);
    }

    #[test]
    fn zu_viel_der_rest_kommt_hinter_den_pfeil() {
        let w = [100.0, 80.0, 80.0, 80.0, 80.0, 80.0];
        let k = fit_count(&FitOptions { more_width: 24.0, ..FitOptions::new(&w, 200.0) });
        assert!(k < w.len());
        let mut v = w[..k].to_vec();
        v.push(24.0);
        assert!(count_rows(&v, 6.0, 200.0) <= 2);
    }

    #[test]
    fn der_pfeil_passt_immer_noch_in_die_zweite_zeile() {
        // Zeile 1: 100 + 6 + 80 = 186; Zeile 2: 80 + 6 + 24 = 110
        let w = [100.0, 80.0, 80.0, 80.0, 80.0];
        assert_eq!(fit_count(&FitOptions { more_width: 24.0, ..FitOptions::new(&w, 190.0) }), 3);
    }

    #[test]
    fn der_erste_eintrag_titel_bleibt_immer() {
        let w = [500.0, 80.0, 80.0];
        assert!(fit_count(&FitOptions { more_width: 24.0, ..FitOptions::new(&w, 100.0) }) >= 1);
    }

    #[test]
    fn breiter_wird_alles_wieder_sichtbar() {
        let w = [100.0, 80.0, 80.0, 80.0, 80.0, 80.0];
        let narrow = fit_count(&FitOptions::new(&w, 200.0));
        let wide = fit_count(&FitOptions::new(&w, 800.0));
        assert_eq!(wide, w.len());
        assert!(narrow < wide);
    }

    #[test]
    fn unbekannte_breite_0_alles_bleibt_sichtbar() {
        let w = [10.0, 10.0, 10.0];
        assert_eq!(fit_count(&FitOptions::new(&w, 0.0)), 3);
    }
}
