//! Vorbild: src/logic/zoom-store.js
//! Zoom pro Datei (Pfad), reine Logik. Der Zoom gehoert zum Reiter; damit er nach dem
//! Schliessen und nach einem Neustart wiederkommt, wird er je Pfad gemerkt.
//!
//! - 100 % loescht den Eintrag (100 ist der Normalfall).
//! - Dateien ohne Pfad (neue, ungespeicherte; `None` oder leer) haben immer 100 %.
//! - Die Liste ist begrenzt; die aeltesten Eintraege fallen zuerst heraus.
//!
//! ABWEICHUNG: Die JS-Fassung ist ein Objekt `{ pfad: prozent }`, dessen Schluessel in
//! Einfuegereihenfolge gelten. Hier ist die Karte ein `Vec<(String, i64)>` in derselben
//! Reihenfolge; die Umwandlung in/aus JSON-Objekt erfolgt in der Settings-Schicht.

use crate::zoom_model::clamp_zoom;

pub type ZoomMap = Vec<(String, i64)>;

pub const MAX_REMEMBERED: usize = 500;

fn path_key(path: Option<&str>) -> Option<&str> {
    path.filter(|p| !p.is_empty())
}

/// Gemerkter Zoom der Datei, sonst 100.
pub fn recall_zoom(map: &ZoomMap, path: Option<&str>) -> i64 {
    let Some(p) = path_key(path) else { return 100 };
    map.iter().find(|(k, _)| k == p).map_or(100, |(_, v)| clamp_zoom(*v as f64))
}

/// Liefert eine neue Karte mit dem Zoom der Datei; `max` begrenzt die Anzahl Eintraege.
/// Die Eingabe bleibt unveraendert.
pub fn remember_zoom_max(map: &ZoomMap, path: Option<&str>, percent: f64, max: usize) -> ZoomMap {
    let mut out = map.clone();
    let Some(p) = path_key(path) else { return out };
    let z = clamp_zoom(percent);
    out.retain(|(k, _)| k != p);
    if z != 100 {
        out.push((p.to_string(), z));
    }
    if out.len() > max {
        let excess = out.len() - max;
        out.drain(..excess);
    }
    out
}

/// Wie `remember_zoom_max` mit `MAX_REMEMBERED` (JS-Standardwert).
pub fn remember_zoom(map: &ZoomMap, path: Option<&str>, percent: f64) -> ZoomMap {
    remember_zoom_max(map, path, percent, MAX_REMEMBERED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(pairs: &[(&str, i64)]) -> ZoomMap {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn unbekannte_datei_und_datei_ohne_pfad_100_prozent() {
        assert_eq!(recall_zoom(&m(&[]), Some("/a/b.md")), 100);
        assert_eq!(recall_zoom(&m(&[("/a/b.md", 130)]), None), 100);
    }

    #[test]
    fn merkt_den_zoom_je_pfad() {
        let mut z = remember_zoom(&m(&[]), Some("/a/b.md"), 130.0);
        z = remember_zoom(&z, Some("/a/c.md"), 70.0);
        assert_eq!(recall_zoom(&z, Some("/a/b.md")), 130);
        assert_eq!(recall_zoom(&z, Some("/a/c.md")), 70);
    }

    #[test]
    fn hundert_prozent_loescht_den_wert() {
        let mut z = remember_zoom(&m(&[]), Some("/a/b.md"), 130.0);
        z = remember_zoom(&z, Some("/a/b.md"), 100.0);
        assert!(z.is_empty());
    }

    #[test]
    fn ohne_pfad_wird_nichts_gemerkt() {
        assert_eq!(remember_zoom(&m(&[("x", 120)]), None, 150.0), m(&[("x", 120)]));
    }

    #[test]
    fn werte_werden_auf_50_bis_200_begrenzt() {
        assert_eq!(recall_zoom(&remember_zoom(&m(&[]), Some("/p"), 400.0), Some("/p")), 200);
        assert_eq!(recall_zoom(&remember_zoom(&m(&[]), Some("/p"), 10.0), Some("/p")), 50);
    }

    #[test]
    fn veraendert_die_eingabe_nicht() {
        let z = m(&[("/a", 120)]);
        let _ = remember_zoom(&z, Some("/b"), 80.0);
        assert_eq!(z, m(&[("/a", 120)]));
    }

    #[test]
    fn begrenzt_die_liste_die_aeltesten_fallen_heraus() {
        let mut z = m(&[]);
        for i in 0..5 {
            z = remember_zoom_max(&z, Some(&format!("/f{i}")), 120.0, 3);
        }
        let keys: Vec<&str> = z.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["/f2", "/f3", "/f4"]);
    }

    #[test]
    fn erneutes_setzen_schiebt_den_eintrag_ans_ende() {
        let mut z = remember_zoom_max(&m(&[]), Some("/a"), 120.0, 3);
        z = remember_zoom_max(&z, Some("/b"), 120.0, 3);
        z = remember_zoom_max(&z, Some("/a"), 140.0, 3);
        let keys: Vec<&str> = z.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["/b", "/a"]);
    }
}
