//! Vorbild: src/modules/viewers/sheet-editor.js (reine Teile ohne DOM)
//!
//! Geometrie (Praefix-Arrays, Trefferberechnung, sichtbare Bereiche),
//! Auswahl-Rechtecke, Tastennavigation, Suchen/Ersetzen-Hilfen und Texte des
//! Tabellen-Editors. Die Oberflaeche (`crates/ui/src/modules/viewers/sheet_editor.rs`)
//! ruft nur diese Funktionen; das Datenmodell selbst liegt in `sheet_model`.
//!
//! Zeilen/Spalten sind `i64`, weil das Original `-1` fuer "Kopf getroffen" nutzt.

/// Breite der Zeilenkoepfe in px
pub const HEAD_W: f64 = 46.0;
/// Hoehe der Spaltenkoepfe in px
pub const HEAD_H: f64 = 22.0;
/// Hoechstzahl der Rueckgaengig-Schritte
pub const UNDO_MAX: usize = 50;

/// Auswahl des Zahlenformats: (Wert, Beschriftung)
pub const FMT_OPTIONS: [(&str, &str); 5] = [
    ("general", "Standard"),
    ("number", "Zahl"),
    ("percent", "Prozent"),
    ("currency", "Waehrung"),
    ("date", "Datum"),
];

/// Rechteck (Auswahl); nicht unbedingt normalisiert (JS: `{ r1, c1, r2, c2 }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
}

impl Rect {
    pub fn new(r1: i64, c1: i64, r2: i64, c2: i64) -> Rect {
        Rect { r1, c1, r2, c2 }
    }
    pub fn cell(r: i64, c: i64) -> Rect {
        Rect { r1: r, c1: c, r2: r, c2: c }
    }
    /// normRange
    pub fn norm(&self) -> Rect {
        Rect {
            r1: self.r1.min(self.r2),
            r2: self.r1.max(self.r2),
            c1: self.c1.min(self.c2),
            c2: self.c1.max(self.c2),
        }
    }
    /// Anzahl der Zellen (normalisiert)
    pub fn cells(&self) -> i64 {
        let s = self.norm();
        (s.r2 - s.r1 + 1) * (s.c2 - s.c1 + 1)
    }
    pub fn contains(&self, r: i64, c: i64) -> bool {
        r >= self.r1 && r <= self.r2 && c >= self.c1 && c <= self.c2
    }
    /// Ueberschneiden sich zwei (normalisierte) Rechtecke?
    pub fn intersects(&self, o: &Rect) -> bool {
        !(o.r2 < self.r1 || o.r1 > self.r2 || o.c2 < self.c1 || o.c1 > self.c2)
    }
}

// ---------------------------------------------------------------- Geometrie

/// Praefix-Summen: `out[0] = 0`, `out[i + 1] = out[i] + size(i)` fuer `i < n`.
pub fn prefix(n: usize, size: impl Fn(usize) -> f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(n + 1);
    out.push(0.0);
    for i in 0..n {
        let last = out[i];
        out.push(last + size(i));
    }
    out
}

/// Index im Praefix-Array, dessen Abschnitt `pos` enthaelt (JS: `SheetEditor.find`).
pub fn find(arr: &[f64], pos: f64, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let (mut lo, mut hi) = (0usize, n - 1);
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if arr[mid] <= pos {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Anzahl der Zeilen/Spalten, die das Raster anlegt (JS: Anfang von `layout()`).
/// `used` = usedBounds, `active`/`sel_end` = aktive Zelle bzw. `sel.r2`/`sel.c2`.
pub fn grid_extent(used_rows: i64, used_cols: i64, active: (i64, i64), sel_end: (i64, i64)) -> (usize, usize) {
    let need_r = (used_rows + 100).max(active.0 + 50).max(sel_end.0 + 50).max(200);
    let need_c = (used_cols + 10).max(active.1 + 10).max(sel_end.1 + 5).max(26);
    (need_r as usize, need_c as usize)
}

/// Sichtbarer Bereich einer Achse (JS: `visibleRange`). `arr` = Praefix-Array,
/// `n` = Anzahl, `frozen` = fixierte Anzahl. Nicht scrollend: die fixierten.
/// Ergebnis `(start, ende)` inklusiv; leer, wenn `start > ende`.
pub fn visible_range(arr: &[f64], n: usize, frozen: usize, scrolls: bool, off: f64, size: f64) -> (i64, i64) {
    if !scrolls {
        return (0, frozen.min(n) as i64 - 1);
    }
    let base = arr[frozen.min(arr.len() - 1)];
    let start = (frozen as i64).max(find(arr, base + off, n) as i64);
    let end = find(arr, base + off + size, n) as i64;
    (start, (n as i64 - 1).min(end + 1))
}

/// Trefferberechnung (JS: `hit(x, y)`) fuer eine Achse.
/// `pos` = Position relativ zum Raster, `head` = HEAD_W/HEAD_H, `fixed` = Breite/Hoehe
/// des fixierten Teils, `scroll` = scrollLeft/Top, `frozen` = Anzahl fixierter.
/// -1 = Kopf getroffen. `hidden(i)` = Groesse 0 (nur Zeilen; fuer Spalten `|_| false`).
#[allow(clippy::too_many_arguments)]
pub fn hit_axis(
    pos: f64,
    head: f64,
    fixed: f64,
    scroll: f64,
    arr: &[f64],
    n: usize,
    frozen: i64,
    hidden: impl Fn(i64) -> bool,
) -> i64 {
    if pos < head {
        return -1;
    }
    let a = if pos - head < fixed { pos - head } else { pos - head + scroll };
    let mut i = find(arr, a, n) as i64;
    while i > 0 && hidden(i) {
        i -= 1;
    }
    if pos - head >= fixed && i < frozen {
        i = frozen;
    }
    i
}

/// Neue Groesse beim Ziehen einer Spalten-/Zeilengrenze (JS: `startResize`):
/// `Math.round(Math.max(min, orig + d) / z)` mit min 20 (Spalte) bzw. 12 (Zeile).
pub fn resize_value(is_col: bool, orig: f64, d: f64, z: f64) -> f64 {
    js_round((if is_col { 20.0f64 } else { 12.0 }).max(orig + d) / z)
}

/// Spaltenbreite/Zeilenhoehe auf dem Bildschirm: `Math.round(size * z)`.
pub fn zoomed(size: f64, z: f64) -> f64 {
    js_round(size * z)
}

/// Zoom des Bereichs auf 50-200 % begrenzt (JS: `setZoomPercent`).
pub fn clamp_zoom(pct: f64) -> f64 {
    pct.max(50.0).min(200.0)
}

/// `Math.round` wie in JS (x.5 rundet nach oben).
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

// ---------------------------------------------------------------- Auswahl

/// Vergroessert eine Auswahl, bis sie alle beruehrten Verbindungen ganz enthaelt
/// (JS: `expandSelForMerges`). Ergebnis normalisiert.
pub fn expand_sel_for_merges(sel: Rect, merges: &[Rect]) -> Rect {
    let mut s = sel.norm();
    let mut changed = true;
    while changed {
        changed = false;
        for m in merges {
            if m.r2 < s.r1 || m.r1 > s.r2 || m.c2 < s.c1 || m.c1 > s.c2 {
                continue;
            }
            let n = Rect { r1: s.r1.min(m.r1), r2: s.r2.max(m.r2), c1: s.c1.min(m.c1), c2: s.c2.max(m.c2) };
            if n != s {
                s = n;
                changed = true;
            }
        }
    }
    s
}

/// Ausgangszelle fuer Pfeiltasten (JS: `move`, Variable `base`).
/// Beim Erweitern ist es das bewegliche Ende der Auswahl, sonst die aktive Zelle.
pub fn move_base(sel: Rect, anchor: (i64, i64), active: (i64, i64), extend: bool) -> (i64, i64) {
    if !extend {
        return active;
    }
    let r = if sel.r2 == anchor.0 && sel.r1 != anchor.0 { sel.r1 } else { sel.r2 };
    let c = if sel.c2 == anchor.1 && sel.c1 != anchor.1 { sel.c1 } else { sel.c2 };
    (r, c)
}

/// Ziel einer Pfeiltaste (JS: `move`) ohne das abschliessende `select`.
/// `merge` = Verbindung an der Ausgangszelle (nur ohne Erweitern), `n_rows` = Rasterzeilen,
/// `row_hidden(r)` = Zeile hat Hoehe 0.
pub fn move_target(
    base: (i64, i64),
    dr: i64,
    dc: i64,
    merge: Option<Rect>,
    n_rows: i64,
    row_hidden: impl Fn(i64) -> bool,
) -> (i64, i64) {
    let (mut r, mut c) = base;
    if let Some(m) = merge {
        if dr > 0 {
            r = m.r2;
        }
        if dc > 0 {
            c = m.c2;
        }
        if dr < 0 {
            r = m.r1;
        }
        if dc < 0 {
            c = m.c1;
        }
    }
    r += dr;
    c += dc;
    while r > 0 && r < n_rows && row_hidden(r) {
        r += if dr != 0 { dr } else { 1 };
    }
    (r.max(0), c.max(0))
}

/// Strg+Pfeil: springt an den Rand des Datenblocks (JS: `jump`).
/// `used` = usedBounds (Zeilen, Spalten), `filled(r, c)` = Zelle hat Wert oder Formel.
pub fn jump_target(
    active: (i64, i64),
    dr: i64,
    dc: i64,
    used: (i64, i64),
    filled: impl Fn(i64, i64) -> bool,
) -> (i64, i64) {
    let (mut r, mut c) = active;
    let max_r = (used.0 - 1).max(0);
    let max_c = (used.1 - 1).max(0);
    let inside = |rr: i64, cc: i64| rr >= 0 && cc >= 0 && rr <= max_r && cc <= max_c;
    if inside(r + dr, c + dc) && filled(r, c) && filled(r + dr, c + dc) {
        while inside(r + dr, c + dc) && filled(r + dr, c + dc) {
            r += dr;
            c += dc;
        }
    } else {
        r += dr;
        c += dc;
        while inside(r, c) && !filled(r, c) {
            r += dr;
            c += dc;
        }
        if !inside(r, c) {
            r = r.max(0).min(max_r);
            c = c.max(0).min(max_c);
        }
    }
    (r.max(0), c.max(0))
}

/// Auswahl fuer Zwischenablage/Sortieren: auf den genutzten Bereich begrenzt (JS: `limitedSel`).
pub fn limited_sel(sel: Rect, used: (i64, i64)) -> Rect {
    let s = sel.norm();
    Rect { r1: s.r1, c1: s.c1, r2: s.r2.min((used.0 - 1).max(s.r1)), c2: s.c2.min((used.1 - 1).max(s.c1)) }
}

/// Auswahl fuer Formatierung: bis 5000 Zellen unveraendert, sonst wie `limited_sel`
/// (JS: `limitedSelForStyle`).
pub fn limited_sel_for_style(sel: Rect, used: (i64, i64)) -> Rect {
    let s = sel.norm();
    if (s.r2 - s.r1 + 1) * (s.c2 - s.c1 + 1) <= 5000 {
        return s;
    }
    limited_sel(sel, used)
}

/// Ganze Zeilen/Spalten: nur vorhandene Zellen anfassen (JS: `forEachSelCell`, `sparse`).
pub fn sel_is_sparse(sel: Rect) -> bool {
    sel.cells() > 5000
}

/// Bereich zum Sortieren: Auswahl, sonst der Datenblock ohne Kopfzeile (JS: `sortRangeFor`).
/// `filter` = (Kopfzeile, c1, c2) des Filters.
pub fn sort_range_for(
    limited: Rect,
    used: (i64, i64),
    filter: Option<(i64, i64, i64)>,
    frozen_rows: i64,
    looks_like_header: bool,
) -> Rect {
    if limited.r2 > limited.r1 {
        return limited;
    }
    let header_row = match filter {
        Some((row, _, _)) => row,
        None if frozen_rows > 0 => frozen_rows - 1,
        None if looks_like_header => 0,
        None => -1,
    };
    Rect {
        r1: header_row + 1,
        c1: filter.map(|f| f.1).unwrap_or(0),
        r2: used.0 - 1,
        c2: filter.map(|f| f.2).unwrap_or(used.1 - 1),
    }
}

/// Art eines Werts in Zeile 1 fuer `looksLikeHeader`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Empty,
    Text,
    Other,
}

/// Erste Zeile sieht wie eine Kopfzeile aus: alle belegten Zellen sind Text und die
/// Zelle darunter (Spalte der aktiven Zelle) ist kein Text (JS: `looksLikeHeader`).
pub fn looks_like_header(first_row: &[Kind], below: Kind) -> bool {
    let total = first_row.iter().filter(|k| **k != Kind::Empty).count();
    let text = first_row.iter().filter(|k| **k == Kind::Text).count();
    total > 0 && text == total && below != Kind::Text
}

/// Filterbereich beim Einschalten (JS: `toggleFilter`): (Kopfzeile, c1, c2).
pub fn new_filter_range(limited: Rect, used_cols: i64) -> (i64, i64, i64) {
    let multi = limited.c2 > limited.c1;
    (
        limited.r1,
        if multi { limited.c1 } else { 0 },
        if multi { limited.c2 } else { (used_cols - 1).max(0) },
    )
}

// ---------------------------------------------------------------- Tastatur

/// Pfeiltaste → (dr, dc)
pub fn arrow_delta(key: &str) -> Option<(i64, i64)> {
    match key {
        "ArrowUp" => Some((-1, 0)),
        "ArrowDown" => Some((1, 0)),
        "ArrowLeft" => Some((0, -1)),
        "ArrowRight" => Some((0, 1)),
        _ => None,
    }
}

/// Strg-Kuerzel des Rasters (JS: `map` in `onKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtrlAction {
    Undo,
    Redo,
    Bold,
    Italic,
    FillDown,
    SelectAll,
    Find,
    Replace,
    Save,
    Home,
}

/// Strg+Taste (`lk` = key.toLowerCase()) → Aktion. AltGr (Strg+Alt) ist keine
/// Tastenkombination und wird vorher ausgeschlossen.
pub fn ctrl_action(lk: &str, shift: bool) -> Option<CtrlAction> {
    Some(match lk {
        "z" => {
            if shift {
                CtrlAction::Redo
            } else {
                CtrlAction::Undo
            }
        }
        "y" => CtrlAction::Redo,
        "b" => CtrlAction::Bold,
        "i" => CtrlAction::Italic,
        "d" => CtrlAction::FillDown,
        "a" => CtrlAction::SelectAll,
        "f" => CtrlAction::Find,
        "h" => CtrlAction::Replace,
        "s" => CtrlAction::Save,
        "home" => CtrlAction::Home,
        _ => return None,
    })
}

/// Startet ein Tastendruck die Eingabe in die Zelle? (ohne preventDefault, damit
/// Tottasten, AltGr-Zeichen und Eingabemethoden im Eingabefeld ankommen).
/// JS: `k.length === 1 || k === 'Dead' || k === 'Process' || k === 'Unidentified'`
/// (Laenge in UTF-16-Einheiten).
pub fn starts_typing(key: &str) -> bool {
    key.encode_utf16().count() == 1 || key == "Dead" || key == "Process" || key == "Unidentified"
}

// ---------------------------------------------------------------- Texte

/// `plural(n, one, many)` aus dem Kontextmenue: 1 → `one`, sonst "n many".
pub fn plural(n: i64, one: &str, many: &str) -> String {
    if n == 1 {
        one.to_string()
    } else {
        format!("{n} {many}")
    }
}

/// Bereinigter Blattname beim Umbenennen: trim, ohne `\ / ? * [ ] :`, hoechstens
/// 31 UTF-16-Einheiten.
pub fn clean_sheet_name(input: &str) -> String {
    let t: String = js_trim(input).chars().filter(|ch| !matches!(ch, '\\' | '/' | '?' | '*' | '[' | ']' | ':')).collect();
    let units: Vec<u16> = t.encode_utf16().take(31).collect();
    String::from_utf16_lossy(&units)
}

/// String.prototype.trim (Leerraum und Zeilenenden, inkl. BOM).
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}

/// Statuszeile der Auswahl (JS: Ende von `updateBars`). `fmt` = formatValue ohne Zahlenformat.
pub fn status_text(count: usize, sum: f64, nums: usize, fmt: impl Fn(f64) -> String) -> String {
    if count == 0 {
        return String::new();
    }
    let mut s = format!("Anzahl: {count}");
    if nums > 0 {
        s.push_str(&format!("   Summe: {}   Mittelwert: {}", fmt(sum), fmt(sum / nums as f64)));
    }
    s
}

/// Statuszeile nur fuer Auswahlen mit 2 bis 200 000 Zellen.
pub fn status_counts_cells(sel: Rect) -> bool {
    let n = sel.cells();
    n > 1 && n <= 200_000
}

/// CSS `justify-content` fuer eine Ausrichtung.
pub fn justify_for(align: &str) -> &'static str {
    match align {
        "right" => "flex-end",
        "center" => "center",
        _ => "flex-start",
    }
}

/// CSS `align-items` fuer eine vertikale Ausrichtung (Standard unten).
pub fn align_items_for(valign: Option<&str>) -> &'static str {
    match valign {
        Some("top") => "flex-start",
        Some("middle") => "center",
        _ => "flex-end",
    }
}

// ---------------------------------------------------------------- Suchen und Ersetzen

/// Reihenfolge fuer "Weiter": alle belegten Zellen zeilenweise, beginnend nach
/// der aktiven Zelle, danach von vorn (JS: `findNext`).
pub fn search_order(mut keys: Vec<(i64, i64)>, active: (i64, i64)) -> Vec<(i64, i64)> {
    keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let after = keys.iter().position(|&(r, c)| r > active.0 || (r == active.0 && c > active.1));
    match after {
        None => keys,
        Some(i) => {
            let mut out = keys[i..].to_vec();
            out.extend_from_slice(&keys[..i]);
            out
        }
    }
}

/// Vergleich zweier Zeichen ohne Gross-/Kleinschreibung (wie das `i`-Flag eines RegExp).
fn ci_eq(a: char, b: char) -> bool {
    a == b || {
        let mut ua = a.to_uppercase();
        let mut ub = b.to_uppercase();
        let (x, y) = (ua.next(), ub.next());
        ua.next().is_none() && ub.next().is_none() && x == y
    }
}

/// Positionen (Byte-Offsets) aller nicht ueberlappenden Treffer von `q` in `text`
/// ohne Gross-/Kleinschreibung (JS: `new RegExp(escape(q), 'gi')`).
pub fn find_all_ci(text: &str, q: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let qc: Vec<char> = q.chars().collect();
    if qc.is_empty() {
        return out;
    }
    let tc: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i + qc.len() <= tc.len() {
        if (0..qc.len()).all(|k| ci_eq(tc[i + k].1, qc[k])) {
            let start = tc[i].0;
            let end = if i + qc.len() < tc.len() { tc[i + qc.len()].0 } else { text.len() };
            out.push((start, end));
            i += qc.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Ersetzt alle Treffer (ohne Gross-/Kleinschreibung) wie `text.replace(re, rep)`
/// mit globalem RegExp; `$$`, `$&`, `` $` `` und `$'` im Ersatztext werden wie in JS
/// ausgewertet. `None`, wenn nichts gefunden wurde (JS: `re.test(text)` falsch).
pub fn replace_all_ci(text: &str, q: &str, rep: &str) -> Option<String> {
    if q.is_empty() {
        // new RegExp('', 'gi') trifft jede Position (leere Suche: replaceIn wird im Original
        // nur aus replaceOne erreicht, findNext bricht dort vorher nicht ab)
        let mut out = String::new();
        let positions: Vec<usize> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        let mut last = 0;
        for p in positions {
            out.push_str(&text[last..p]);
            out.push_str(&expand_replacement(rep, "", &text[..p], &text[p..]));
            last = p;
        }
        return Some(out);
    }
    let hits = find_all_ci(text, q);
    if hits.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut last = 0;
    for (s, e) in hits {
        out.push_str(&text[last..s]);
        out.push_str(&expand_replacement(rep, &text[s..e], &text[..s], &text[e..]));
        last = e;
    }
    out.push_str(&text[last..]);
    Some(out)
}

/// Ersatzmuster von String.prototype.replace (ohne Gruppen: `$1` bleibt stehen).
fn expand_replacement(rep: &str, matched: &str, before: &str, after: &str) -> String {
    let mut out = String::new();
    let mut it = rep.chars().peekable();
    while let Some(ch) = it.next() {
        if ch != '$' {
            out.push(ch);
            continue;
        }
        match it.peek().copied() {
            Some('$') => {
                it.next();
                out.push('$');
            }
            Some('&') => {
                it.next();
                out.push_str(matched);
            }
            Some('`') => {
                it.next();
                out.push_str(before);
            }
            Some('\'') => {
                it.next();
                out.push_str(after);
            }
            _ => out.push('$'),
        }
    }
    out
}

// ---------------------------------------------------------------- Sortierung (Filterliste)

/// Basis-Buchstabe fuer den Vergleich auf erster Stufe (Umlaute wie ihr Grundbuchstabe).
fn fold_char(c: char) -> String {
    let lower: String = c.to_lowercase().collect();
    match lower.as_str() {
        "ä" | "á" | "à" | "â" | "ã" | "å" => "a".into(),
        "ö" | "ó" | "ò" | "ô" | "õ" | "ø" => "o".into(),
        "ü" | "ú" | "ù" | "û" => "u".into(),
        "é" | "è" | "ê" | "ë" => "e".into(),
        "í" | "ì" | "î" | "ï" => "i".into(),
        "ç" => "c".into(),
        "ñ" => "n".into(),
        "ß" => "ss".into(),
        _ => lower,
    }
}

#[derive(PartialEq, PartialOrd)]
enum Piece {
    Num(f64),
    Text(String),
}

fn pieces(s: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            if !text.is_empty() {
                out.push(Piece::Text(std::mem::take(&mut text)));
            }
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push(Piece::Num(digits.parse().unwrap_or(0.0)));
                digits.clear();
            }
            text.push_str(&fold_char(ch));
        }
    }
    if !digits.is_empty() {
        out.push(Piece::Num(digits.parse().unwrap_or(0.0)));
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    out
}

/// `a.localeCompare(b, 'de', { numeric: true })` (Filterliste).
/// ABWEICHUNG: Naeherung der ICU-Sortierung: erste Stufe ohne Akzente/Gross-
/// Kleinschreibung mit Zahlen als Zahlen, danach Akzente, danach Kleinbuchstaben vor
/// Grossbuchstaben.
pub fn locale_compare_de_numeric(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let pa = pieces(a);
    let pb = pieces(b);
    for (x, y) in pa.iter().zip(pb.iter()) {
        let o = match (x, y) {
            (Piece::Num(m), Piece::Num(n)) => m.partial_cmp(n).unwrap_or(Ordering::Equal),
            (Piece::Num(_), Piece::Text(_)) => Ordering::Less,
            (Piece::Text(_), Piece::Num(_)) => Ordering::Greater,
            (Piece::Text(s), Piece::Text(t)) => s.cmp(t),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    let o = pa.len().cmp(&pb.len());
    if o != Ordering::Equal {
        return o;
    }
    // zweite Stufe: Akzente
    let la: String = a.to_lowercase();
    let lb: String = b.to_lowercase();
    let o = la.cmp(&lb);
    if o != Ordering::Equal {
        return o;
    }
    // dritte Stufe: Kleinbuchstaben zuerst
    for (x, y) in a.chars().zip(b.chars()) {
        if x != y {
            return if x.is_lowercase() { Ordering::Less } else { Ordering::Greater };
        }
    }
    a.len().cmp(&b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_im_praefix() {
        let arr = prefix(5, |_| 10.0);
        assert_eq!(arr, vec![0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(find(&arr, 0.0, 5), 0);
        assert_eq!(find(&arr, 9.9, 5), 0);
        assert_eq!(find(&arr, 10.0, 5), 1);
        assert_eq!(find(&arr, 49.0, 5), 4);
        assert_eq!(find(&arr, 500.0, 5), 4);
    }

    #[test]
    fn raster_groesse() {
        assert_eq!(grid_extent(0, 0, (0, 0), (0, 0)), (200, 26));
        assert_eq!(grid_extent(300, 30, (0, 0), (0, 0)), (400, 40));
        assert_eq!(grid_extent(0, 0, (500, 40), (0, 0)), (550, 50));
    }

    #[test]
    fn sichtbar() {
        let arr = prefix(100, |_| 20.0);
        assert_eq!(visible_range(&arr, 100, 2, false, 0.0, 0.0), (0, 1));
        assert_eq!(visible_range(&arr, 100, 0, false, 0.0, 0.0), (0, -1));
        // fixiert 2 Zeilen, 0 gescrollt, 100px sichtbar
        assert_eq!(visible_range(&arr, 100, 2, true, 0.0, 100.0), (2, 8));
        assert_eq!(visible_range(&arr, 100, 0, true, 2000.0, 100.0), (99, 99));
    }

    #[test]
    fn treffer_achse() {
        let arr = prefix(50, |_| 20.0);
        assert_eq!(hit_axis(10.0, HEAD_H, 0.0, 0.0, &arr, 50, 0, |_| false), -1);
        assert_eq!(hit_axis(HEAD_H + 25.0, HEAD_H, 0.0, 0.0, &arr, 50, 0, |_| false), 1);
        assert_eq!(hit_axis(HEAD_H + 25.0, HEAD_H, 0.0, 100.0, &arr, 50, 0, |_| false), 6);
        // fixiert: im fixierten Teil ohne Scrollen
        assert_eq!(hit_axis(HEAD_H + 5.0, HEAD_H, 40.0, 100.0, &arr, 50, 2, |_| false), 0);
        // versteckte Zeile -> vorherige
        assert_eq!(hit_axis(HEAD_H + 25.0, HEAD_H, 0.0, 0.0, &arr, 50, 0, |r| r == 1), 0);
    }

    #[test]
    fn auswahl_mit_verbindungen() {
        let m = [Rect::new(1, 1, 2, 3), Rect::new(2, 3, 4, 4)];
        assert_eq!(expand_sel_for_merges(Rect::cell(1, 1), &m), Rect::new(1, 1, 4, 4));
        assert_eq!(expand_sel_for_merges(Rect::new(5, 5, 0, 0), &[]), Rect::new(0, 0, 5, 5));
    }

    #[test]
    fn bewegen() {
        let sel = Rect::new(2, 2, 5, 4);
        assert_eq!(move_base(sel, (2, 2), (2, 2), true), (5, 4));
        let sel2 = Rect::new(5, 4, 2, 2);
        assert_eq!(move_base(sel2, (5, 4), (5, 4), true), (2, 2));
        assert_eq!(move_base(sel, (2, 2), (7, 7), false), (7, 7));
        assert_eq!(move_target((0, 0), -1, 0, None, 200, |_| false), (0, 0));
        assert_eq!(move_target((1, 1), 1, 0, Some(Rect::new(1, 1, 3, 2)), 200, |_| false), (4, 1));
        assert_eq!(move_target((1, 1), 1, 0, None, 200, |r| r == 2 || r == 3), (4, 1));
    }

    #[test]
    fn springen() {
        // Daten in A1:A5
        let filled = |r: i64, c: i64| c == 0 && r <= 4;
        assert_eq!(jump_target((0, 0), 1, 0, (5, 1), filled), (4, 0));
        assert_eq!(jump_target((4, 0), 1, 0, (5, 1), filled), (4, 0));
        // von leer zu nicht leer
        let filled2 = |r: i64, c: i64| c == 0 && r == 3;
        assert_eq!(jump_target((0, 0), 1, 0, (4, 1), filled2), (3, 0));
        assert_eq!(jump_target((0, 0), 0, 1, (4, 1), filled2), (0, 0));
    }

    #[test]
    fn begrenzte_auswahl() {
        let s = Rect::new(0, 0, 199, 25);
        assert_eq!(limited_sel(s, (10, 3)), Rect::new(0, 0, 9, 2));
        assert_eq!(limited_sel(Rect::new(5, 5, 5, 5), (0, 0)), Rect::new(5, 5, 5, 5));
        assert_eq!(limited_sel_for_style(Rect::new(0, 0, 99, 49), (10, 3)), Rect::new(0, 0, 99, 49));
        assert_eq!(limited_sel_for_style(Rect::new(0, 0, 999, 49), (10, 3)), Rect::new(0, 0, 9, 2));
        assert!(sel_is_sparse(Rect::new(0, 0, 999, 9)));
    }

    #[test]
    fn sortierbereich() {
        let one = Rect::cell(3, 1);
        assert_eq!(sort_range_for(Rect::new(1, 0, 4, 2), (9, 3), None, 0, false), Rect::new(1, 0, 4, 2));
        assert_eq!(sort_range_for(one, (9, 3), None, 0, false), Rect::new(0, 0, 8, 2));
        assert_eq!(sort_range_for(one, (9, 3), None, 0, true), Rect::new(1, 0, 8, 2));
        assert_eq!(sort_range_for(one, (9, 3), None, 2, true), Rect::new(2, 0, 8, 2));
        assert_eq!(sort_range_for(one, (9, 3), Some((4, 1, 2)), 2, true), Rect::new(5, 1, 8, 2));
    }

    #[test]
    fn kopfzeile() {
        assert!(looks_like_header(&[Kind::Text, Kind::Empty, Kind::Text], Kind::Other));
        assert!(!looks_like_header(&[Kind::Text, Kind::Other], Kind::Other));
        assert!(!looks_like_header(&[Kind::Text], Kind::Text));
        assert!(!looks_like_header(&[Kind::Empty], Kind::Empty));
    }

    #[test]
    fn filter_bereich() {
        assert_eq!(new_filter_range(Rect::new(0, 1, 0, 3), 9), (0, 1, 3));
        assert_eq!(new_filter_range(Rect::new(2, 1, 2, 1), 9), (2, 0, 8));
        assert_eq!(new_filter_range(Rect::new(2, 1, 2, 1), 0), (2, 0, 0));
    }

    #[test]
    fn tasten() {
        assert_eq!(arrow_delta("ArrowLeft"), Some((0, -1)));
        assert_eq!(arrow_delta("a"), None);
        assert_eq!(ctrl_action("z", true), Some(CtrlAction::Redo));
        assert_eq!(ctrl_action("z", false), Some(CtrlAction::Undo));
        assert_eq!(ctrl_action("home", false), Some(CtrlAction::Home));
        assert_eq!(ctrl_action("q", false), None);
        assert!(starts_typing("a"));
        assert!(starts_typing("€"));
        assert!(starts_typing("Dead"));
        assert!(starts_typing("Process"));
        assert!(!starts_typing("F5"));
        assert!(!starts_typing("😀")); // zwei UTF-16-Einheiten wie in JS
    }

    #[test]
    fn texte() {
        assert_eq!(plural(1, "Zeile", "Zeilen"), "Zeile");
        assert_eq!(plural(3, "Zeile", "Zeilen"), "3 Zeilen");
        assert_eq!(clean_sheet_name("  a/b[c]:d?*\\  "), "abcd");
        assert_eq!(clean_sheet_name(&"x".repeat(40)).len(), 31);
        let f = |v: f64| v.to_string().replace('.', ",");
        assert_eq!(status_text(0, 0.0, 0, f), "");
        assert_eq!(status_text(2, 0.0, 0, f), "Anzahl: 2");
        assert_eq!(status_text(3, 3.0, 2, f), "Anzahl: 3   Summe: 3   Mittelwert: 1,5");
        assert!(!status_counts_cells(Rect::cell(0, 0)));
        assert!(status_counts_cells(Rect::new(0, 0, 1, 0)));
        assert_eq!(justify_for("right"), "flex-end");
        assert_eq!(align_items_for(None), "flex-end");
        assert_eq!(align_items_for(Some("middle")), "center");
        assert_eq!(resize_value(true, 10.0, -50.0, 1.0), 20.0);
        assert_eq!(resize_value(false, 22.0, 5.0, 2.0), 14.0);
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
    }

    #[test]
    fn suchreihenfolge() {
        let keys = vec![(2, 0), (0, 1), (1, 5), (0, 0)];
        assert_eq!(search_order(keys.clone(), (0, 1)), vec![(1, 5), (2, 0), (0, 0), (0, 1)]);
        assert_eq!(search_order(keys, (5, 5)), vec![(0, 0), (0, 1), (1, 5), (2, 0)]);
    }

    #[test]
    fn ersetzen() {
        assert_eq!(replace_all_ci("Haus haus HAUS", "haus", "Hof"), Some("Hof Hof Hof".into()));
        assert_eq!(replace_all_ci("abc", "x", "y"), None);
        assert_eq!(replace_all_ci("a.b", ".", "-"), Some("a-b".into()));
        assert_eq!(replace_all_ci("Größe", "GRÖ", "x"), Some("xße".into()));
        assert_eq!(replace_all_ci("ab", "a", "[$&]"), Some("[a]b".into()));
        assert_eq!(replace_all_ci("ab", "a", "$$1"), Some("$1b".into()));
        assert_eq!(replace_all_ci("ab", "a", "$1"), Some("$1b".into()));
        assert_eq!(replace_all_ci("aaa", "aa", "b"), Some("ba".into()));
    }

    #[test]
    fn sortierung_de() {
        use std::cmp::Ordering::*;
        assert_eq!(locale_compare_de_numeric("a2", "a10"), Less);
        assert_eq!(locale_compare_de_numeric("Äpfel", "Birnen"), Less);
        assert_eq!(locale_compare_de_numeric("apfel", "Apfel"), Less);
        assert_eq!(locale_compare_de_numeric("", "a"), Less);
        assert_eq!(locale_compare_de_numeric("10", "9"), Greater);
        let mut v = vec!["b", "10", "", "A", "2"];
        v.sort_by(|a, b| locale_compare_de_numeric(a, b));
        assert_eq!(v, vec!["", "2", "10", "A", "b"]);
    }
}
