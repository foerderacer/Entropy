//! Vorbild: src/logic/scroll-anchors.js
//! Zeilenanker der Vorschau (reine Logik): zu einer Zeile im Editor das passende
//! Element der Vorschau finden. Anker = { start, end, el? } nach start sortiert.
//!
//! Die Funktionen sind generisch ueber den Anker-Typ: jeder Typ, der `start()` und `end()`
//! liefert (z. B. `Anchor { el, start, end }` im UI), kann verwendet werden.

pub trait Anchor {
    fn start(&self) -> f64;
    fn end(&self) -> f64;
}

/// Sortiert nach `start` (stabil). Entspricht JS `sortAnchors`, das in place sortiert.
pub fn sort_anchors<T: Anchor>(anchors: &mut [T]) {
    anchors.sort_by(|a, b| a.start().partial_cmp(&b.start()).unwrap_or(std::cmp::Ordering::Equal));
}

/// Zu `line` den Anker finden: das innerste enthaltende Element, sonst den naechsten Anfang.
/// Die Liste muss nach `start` sortiert sein (Binaersuche).
pub fn find_anchor<T: Anchor>(anchors: &[T], line: f64) -> Option<&T> {
    if anchors.is_empty() {
        return None;
    }
    let mut lo: isize = 0;
    let mut hi: isize = anchors.len() as isize - 1;
    let mut idx: isize = -1;
    while lo <= hi {
        let mid = (lo + hi) >> 1;
        if anchors[mid as usize].start() <= line {
            idx = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    if idx < 0 {
        return Some(&anchors[0]);
    }
    // Enthaltendes Element: das zuletzt beginnende (innerste) vor der Zeile
    let mut i = idx;
    while i >= 0 && i > idx - 60 {
        let a = &anchors[i as usize];
        if line < a.end() {
            return Some(a);
        }
        i -= 1;
    }
    let a = &anchors[idx as usize];
    if let Some(b) = anchors.get(idx as usize + 1) {
        if (b.start() - line).abs() < (a.start() - line).abs() {
            return Some(b);
        }
    }
    Some(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct A {
        start: f64,
        end: f64,
        n: &'static str,
    }

    impl Anchor for A {
        fn start(&self) -> f64 {
            self.start
        }
        fn end(&self) -> f64 {
            self.end
        }
    }

    fn a(start: f64, end: f64) -> A {
        A { start, end, n: "" }
    }

    fn named(start: f64, end: f64, n: &'static str) -> A {
        A { start, end, n }
    }

    #[test]
    fn leere_liste() {
        assert!(find_anchor::<A>(&[], 3.0).is_none());
    }

    #[test]
    fn findet_das_enthaltende_element() {
        let list = [a(0.0, 2.0), a(2.0, 6.0), a(6.0, 9.0)];
        assert_eq!(find_anchor(&list, 3.0), Some(&list[1]));
        assert_eq!(find_anchor(&list, 0.0), Some(&list[0]));
        assert_eq!(find_anchor(&list, 8.0), Some(&list[2]));
    }

    #[test]
    fn bevorzugt_das_innerste_element() {
        let list = [named(0.0, 10.0, "aussen"), named(2.0, 4.0, "mitte"), named(4.0, 6.0, "innen")];
        assert_eq!(find_anchor(&list, 5.0).map(|x| x.n), Some("innen"));
        assert_eq!(find_anchor(&list, 7.0).map(|x| x.n), Some("aussen"));
    }

    #[test]
    fn luecke_naechster_anfang() {
        let list = [a(0.0, 2.0), a(10.0, 12.0)];
        assert_eq!(find_anchor(&list, 3.0), Some(&list[0]));
        assert_eq!(find_anchor(&list, 9.0), Some(&list[1]));
    }

    #[test]
    fn zeile_vor_dem_ersten_anker() {
        let list = [a(5.0, 8.0)];
        assert_eq!(find_anchor(&list, 1.0), Some(&list[0]));
    }

    #[test]
    fn sort_anchors_ist_stabil() {
        let mut list = [named(1.0, 5.0, "a"), named(1.0, 3.0, "b"), named(0.0, 1.0, "c")];
        sort_anchors(&mut list);
        let names: Vec<&str> = list.iter().map(|x| x.n).collect();
        assert_eq!(names, vec!["c", "a", "b"]);
    }
}
