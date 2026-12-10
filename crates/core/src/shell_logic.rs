//! Vorbild: src/modules/areas.js, dock.js, tabs.js, file-sync.js, viewer.js, viewers/sheet-io.js
//! (nur die reinen Teile dieser Oberflaechen-Module, damit sie nativ getestet werden koennen).
//!
//! - Kennungen der Datei-Bereiche (areas.js reserveAreaId)
//! - Aufteilung "50-50" (areas.js view:set-split)
//! - Verlauf der Reiter (tabs.js recordHistory, history:back/forward)
//! - Namen fuer Kopien (file-sync.js saveCopyAs, viewer.js save)
//! - Hinweistext beim Speichern von Tabellen (sheet-io.js saveLossHint)
//! - Geometrie des Andock-Systems (dock.js: Zielzonen, Vorschau-Rechtecke, Spaltenbreiten)

use crate::dock_model::Edge;

// ---------------------------------------------------------------- areas.js

/// `parseInt(String(id).replace(/^a/, ''), 10)`; `None` entspricht NaN.
pub fn area_id_number(id: &str) -> Option<i64> {
    let s = id.strip_prefix('a').unwrap_or(id);
    let s = s.trim_start();
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    Some(if neg { -n } else { n })
}

/// JS `Number(s)` fuer Dezimalzahlen (leer bzw. nur Leerraum = 0, sonst NaN bei Fehlern).
fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    // Rust akzeptiert "inf"/"nan", JS nicht
    if t.chars().any(|c| c.is_ascii_alphabetic() && c != 'e' && c != 'E') {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// view:set-split: `const [left] = String(ratio).split('-').map(Number)`; nur endliche Werte.
pub fn split_left(ratio: &str) -> Option<f64> {
    let first = ratio.split('-').next().unwrap_or("");
    let n = js_number(first);
    if n.is_finite() {
        Some(n)
    } else {
        None
    }
}

/// Ansichtsmodus: alles ausser "editor"/"preview" wird "split".
pub fn normalize_view_mode(mode: &str) -> &'static str {
    match mode {
        "editor" => "editor",
        "preview" => "preview",
        _ => "split",
    }
}

/// view:cycle-mode: split -> editor -> preview -> split
pub fn next_view_mode(mode: &str) -> &'static str {
    // modes.indexOf(...) = -1 bei Unbekanntem -> (−1 + 1) % 3 = 0 -> "split"
    match mode {
        "split" => "editor",
        "editor" => "preview",
        _ => "split",
    }
}

// ---------------------------------------------------------------- tabs.js Verlauf

pub const HISTORY_MAX: usize = 50;

/// Verlauf der aktivierten Reiter (Zurueck/Vorwaerts).
#[derive(Debug, Clone, Default)]
pub struct TabHistory {
    items: Vec<u32>,
    /// -1 = leer
    index: i64,
}

impl TabHistory {
    pub fn new() -> Self {
        Self { items: Vec::new(), index: -1 }
    }
    /// recordHistory(tabId)
    pub fn record(&mut self, tab_id: u32) {
        if self.index >= 0 && self.items.get(self.index as usize) == Some(&tab_id) {
            return;
        }
        self.items.truncate((self.index + 1).max(0) as usize);
        self.items.push(tab_id);
        if self.items.len() > HISTORY_MAX {
            self.items.remove(0);
        }
        self.index = self.items.len() as i64 - 1;
    }
    /// history:back – liefert die Id des Ziels (falls vorhanden).
    pub fn back(&mut self) -> Option<u32> {
        if self.index <= 0 {
            return None;
        }
        self.index -= 1;
        self.items.get(self.index as usize).copied()
    }
    /// history:forward
    pub fn forward(&mut self) -> Option<u32> {
        if self.index >= self.items.len() as i64 - 1 {
            return None;
        }
        self.index += 1;
        self.items.get(self.index as usize).copied()
    }
    pub fn items(&self) -> &[u32] {
        &self.items
    }
    pub fn index(&self) -> i64 {
        self.index
    }
}

// ---------------------------------------------------------------- Kopien

/// Laenge (in Bytes) einer Endung `.X` am Ende (X ohne `.`, `/`, `\`), sonst None.
fn ext_suffix_len(path: &str) -> Option<usize> {
    let i = path.rfind('.')?;
    let rest = &path[i + 1..];
    if rest.is_empty() || rest.contains('/') || rest.contains('\\') {
        return None;
    }
    Some(path.len() - i)
}

/// file-sync.js saveCopyAs: `original.replace(/(\.[^./\\]+)?$/, ' (Kopie)$1')`
pub fn copy_path(original: &str) -> String {
    match ext_suffix_len(original) {
        Some(n) => {
            let (base, ext) = original.split_at(original.len() - n);
            format!("{base} (Kopie){ext}")
        }
        None => format!("{original} (Kopie)"),
    }
}

/// viewer.js save: `inst.path.replace(/(\.[^./\\]+)$/, ' (Kopie)$1')` (ohne Endung: unveraendert)
pub fn copy_path_with_ext(path: &str) -> String {
    match ext_suffix_len(path) {
        Some(n) => {
            let (base, ext) = path.split_at(path.len() - n);
            format!("{base} (Kopie){ext}")
        }
        None => path.to_string(),
    }
}

/// sheet-io.js saveLossHint(type)
pub fn save_loss_hint(kind: &str) -> &'static str {
    match kind {
        "csv" => "CSV speichert nur Werte des ersten Blatts. Formeln, Formatierung und weitere Blaetter gehen verloren.",
        "xlsx" => "Diagramme, Bilder und Kommentare bleiben erhalten, verrutschen aber, wenn Zeilen oder Spalten eingefuegt oder geloescht werden.",
        _ => "Formatierung (Schrift, Farben, Rahmen), Diagramme und Bilder gehen beim Speichern in diesem Format verloren.",
    }
}

// ---------------------------------------------------------------- dock.js Geometrie

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}
impl Rect {
    pub fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self { left, top, width, height }
    }
    pub fn right(&self) -> f64 {
        self.left + self.width
    }
    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.left && x <= self.right() && y >= self.top && y <= self.bottom()
    }
}

/// `Math.max(lo, Math.min(hi, v))`
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    lo.max(hi.min(v))
}

/// `Number(x) || fallback` (0 und NaN ergeben fallback)
fn or_fallback(v: Option<f64>, fallback: f64) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => fallback,
    }
}

/// Breite der Randspalte: `clamp(Number(setting) || 260, 160, 700)`
pub fn col_width(setting: Option<f64>) -> f64 {
    clamp(or_fallback(setting, 260.0), 160.0, 700.0)
}

/// Aufteilung der Randspalte: `clamp(Number(stackSplit) || 0.6, 0.15, 0.85)`
pub fn stack_split(setting: Option<f64>) -> f64 {
    clamp(or_fallback(setting, 0.6), 0.15, 0.85)
}

/// Rand eines Bereichs (aeussere Viertel) aus den relativen Koordinaten.
pub fn area_edge(fx: f64, fy: f64) -> Option<Edge> {
    if fx < 0.25 {
        Some(Edge::Left)
    } else if fx > 0.75 {
        Some(Edge::Right)
    } else if fy < 0.25 {
        Some(Edge::Top)
    } else if fy > 0.75 {
        Some(Edge::Bottom)
    } else {
        None
    }
}

/// Notebooks/Content: linker (< 35 %) oder rechter (> 65 %) Rand.
pub fn unit_edge(fx: f64) -> Option<Edge> {
    if fx < 0.35 {
        Some(Edge::Left)
    } else if fx > 0.65 {
        Some(Edge::Right)
    } else {
        None
    }
}

/// Schmale Randstreifen (Breite m) am Baum: links, rechts, unten (oben ist die Reiterleiste).
pub fn root_edge(x: f64, y: f64, tree: &Rect, m: f64) -> Option<Edge> {
    if x - tree.left < m {
        Some(Edge::Left)
    } else if tree.right() - x < m {
        Some(Edge::Right)
    } else if tree.bottom() - y < m {
        Some(Edge::Bottom)
    } else {
        None
    }
}

/// Vorschau fuer Notebooks/Content: 30 % der Breite am Rand.
pub fn unit_overlay(body: &Rect, edge: Edge) -> Rect {
    let w = body.width * 0.3;
    if edge == Edge::Left {
        Rect::new(body.left, body.top, w, body.height)
    } else {
        Rect::new(body.right() - w, body.top, w, body.height)
    }
}

/// Vorschau am Rand des ganzen Baums (30 %).
pub fn root_overlay(t: &Rect, edge: Edge) -> Rect {
    let w = t.width * 0.3;
    let h = t.height * 0.3;
    match edge {
        Edge::Left => Rect::new(t.left, t.top, w, t.height),
        Edge::Right => Rect::new(t.right() - w, t.top, w, t.height),
        Edge::Top => Rect::new(t.left, t.top, t.width, h),
        Edge::Bottom => Rect::new(t.left, t.bottom() - h, t.width, h),
    }
}

/// Vorschau am Rand eines Bereichs (Haelfte).
pub fn edge_overlay(r: &Rect, edge: Edge) -> Rect {
    let w = r.width / 2.0;
    let h = r.height / 2.0;
    match edge {
        Edge::Left => Rect::new(r.left, r.top, w, r.height),
        Edge::Right => Rect::new(r.left + w, r.top, w, r.height),
        Edge::Top => Rect::new(r.left, r.top, r.width, h),
        Edge::Bottom => Rect::new(r.left, r.top + h, r.width, h),
    }
}

/// Einfuege-Index in der Reiterleiste: erster Reiter, dessen Mitte rechts von x liegt.
pub fn tab_index_at(tabs: &[Rect], x: f64) -> usize {
    for (i, r) in tabs.iter().enumerate() {
        if x < r.left + r.width / 2.0 {
            return i;
        }
    }
    tabs.len()
}

/// Senkrechte Linie (3 px) an der Einfuegestelle in der Reiterleiste.
pub fn tab_line_overlay(tabs: &[Rect], index: usize, bar: &Rect) -> Rect {
    let mut x = bar.left + 4.0;
    if !tabs.is_empty() {
        let r = tabs[index.min(tabs.len() - 1)];
        x = if index >= tabs.len() { r.right() } else { r.left };
    }
    Rect::new(x - 1.0, bar.top, 3.0, bar.height)
}

/// Beschriftung beim Ziehen von Reitern.
pub fn tab_drag_label(count: usize, first_name: &str) -> String {
    if count > 1 {
        format!("{count} Reiter")
    } else {
        first_name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_ids() {
        assert_eq!(area_id_number("a12"), Some(12));
        assert_eq!(area_id_number("7"), Some(7));
        assert_eq!(area_id_number("a3x"), Some(3));
        assert_eq!(area_id_number("ab"), None);
        assert_eq!(area_id_number(""), None);
    }

    #[test]
    fn split_ratio() {
        assert_eq!(split_left("50-50"), Some(50.0));
        assert_eq!(split_left("30-70"), Some(30.0));
        assert_eq!(split_left("60"), Some(60.0));
        assert_eq!(split_left("x-1"), None);
        assert_eq!(split_left("-50"), Some(0.0)); // Number('') = 0
    }

    #[test]
    fn view_modes() {
        assert_eq!(normalize_view_mode("editor"), "editor");
        assert_eq!(normalize_view_mode("quatsch"), "split");
        assert_eq!(next_view_mode("split"), "editor");
        assert_eq!(next_view_mode("editor"), "preview");
        assert_eq!(next_view_mode("preview"), "split");
        assert_eq!(next_view_mode("x"), "split");
    }

    #[test]
    fn history() {
        let mut h = TabHistory::new();
        assert_eq!(h.back(), None);
        h.record(1);
        h.record(1);
        h.record(2);
        h.record(3);
        assert_eq!(h.items(), &[1, 2, 3]);
        assert_eq!(h.back(), Some(2));
        assert_eq!(h.back(), Some(1));
        assert_eq!(h.back(), None);
        assert_eq!(h.forward(), Some(2));
        // Neuer Eintrag mitten im Verlauf schneidet die Zukunft ab
        h.record(9);
        assert_eq!(h.items(), &[1, 2, 9]);
        assert_eq!(h.forward(), None);
        for i in 100..200 {
            h.record(i);
        }
        assert_eq!(h.items().len(), HISTORY_MAX);
        assert_eq!(h.index(), HISTORY_MAX as i64 - 1);
    }

    #[test]
    fn copies() {
        assert_eq!(copy_path("/a/b.md"), "/a/b (Kopie).md");
        assert_eq!(copy_path("/a/b"), "/a/b (Kopie)");
        assert_eq!(copy_path("/a.d/b"), "/a.d/b (Kopie)");
        assert_eq!(copy_path("C:\\x\\b.tar.gz"), "C:\\x\\b.tar (Kopie).gz");
        assert_eq!(copy_path_with_ext("/a/t.xlsx"), "/a/t (Kopie).xlsx");
        assert_eq!(copy_path_with_ext("/a/t"), "/a/t");
        assert_eq!(copy_path_with_ext("/a.b/t"), "/a.b/t");
    }

    #[test]
    fn hints() {
        assert!(save_loss_hint("csv").starts_with("CSV speichert"));
        assert!(save_loss_hint("xlsx").starts_with("Diagramme"));
        assert!(save_loss_hint("ods").starts_with("Formatierung"));
    }

    #[test]
    fn widths() {
        assert_eq!(col_width(None), 260.0);
        assert_eq!(col_width(Some(0.0)), 260.0);
        assert_eq!(col_width(Some(100.0)), 160.0);
        assert_eq!(col_width(Some(900.0)), 700.0);
        assert_eq!(col_width(Some(300.0)), 300.0);
        assert_eq!(stack_split(None), 0.6);
        assert_eq!(stack_split(Some(0.9)), 0.85);
        assert_eq!(stack_split(Some(0.05)), 0.15);
    }

    #[test]
    fn edges() {
        assert_eq!(area_edge(0.1, 0.5), Some(Edge::Left));
        assert_eq!(area_edge(0.9, 0.1), Some(Edge::Right));
        assert_eq!(area_edge(0.5, 0.1), Some(Edge::Top));
        assert_eq!(area_edge(0.5, 0.9), Some(Edge::Bottom));
        assert_eq!(area_edge(0.5, 0.5), None);
        assert_eq!(unit_edge(0.2), Some(Edge::Left));
        assert_eq!(unit_edge(0.7), Some(Edge::Right));
        assert_eq!(unit_edge(0.5), None);
        let t = Rect::new(100.0, 50.0, 400.0, 300.0);
        assert_eq!(root_edge(110.0, 200.0, &t, 22.0), Some(Edge::Left));
        assert_eq!(root_edge(490.0, 200.0, &t, 22.0), Some(Edge::Right));
        assert_eq!(root_edge(300.0, 340.0, &t, 22.0), Some(Edge::Bottom));
        assert_eq!(root_edge(300.0, 55.0, &t, 22.0), None);
    }

    #[test]
    fn overlays() {
        let r = Rect::new(0.0, 0.0, 200.0, 100.0);
        assert_eq!(edge_overlay(&r, Edge::Right), Rect::new(100.0, 0.0, 100.0, 100.0));
        assert_eq!(edge_overlay(&r, Edge::Bottom), Rect::new(0.0, 50.0, 200.0, 50.0));
        assert_eq!(root_overlay(&r, Edge::Right), Rect::new(140.0, 0.0, 60.0, 100.0));
        assert_eq!(root_overlay(&r, Edge::Top), Rect::new(0.0, 0.0, 200.0, 30.0));
        assert_eq!(unit_overlay(&r, Edge::Left), Rect::new(0.0, 0.0, 60.0, 100.0));
        let tabs = [Rect::new(10.0, 0.0, 40.0, 20.0), Rect::new(50.0, 0.0, 40.0, 20.0)];
        assert_eq!(tab_index_at(&tabs, 20.0), 0);
        assert_eq!(tab_index_at(&tabs, 40.0), 1);
        assert_eq!(tab_index_at(&tabs, 80.0), 2);
        let bar = Rect::new(0.0, 0.0, 300.0, 20.0);
        assert_eq!(tab_line_overlay(&tabs, 1, &bar).left, 49.0);
        assert_eq!(tab_line_overlay(&tabs, 2, &bar).left, 89.0);
        assert_eq!(tab_line_overlay(&[], 0, &bar).left, 3.0);
        assert_eq!(tab_drag_label(3, "x"), "3 Reiter");
        assert_eq!(tab_drag_label(1, "a.md"), "a.md");
    }
}
