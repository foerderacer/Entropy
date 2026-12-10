//! Vorbild: src/logic/sheet-style.js
//!
//! Zellstile des Tabellen-Editors: Farben aus dem Farbschema der Datei,
//! Rahmen pro Seite, Schrift. Reine Logik ohne DOM.
//!
//! Rahmen im Stil: `s.border = { t, b, l, r }` mit je `{ style, color }`.
//! style: thin | medium | thick | dashed | dotted | double (Excel-Namen, weitere werden angenaehert)

use serde::{Deserialize, Serialize};
use crate::sheet_model::{key, norm_range, set_cell, Border, BorderSide, BorderSpec, Cell, Range, Sheet, Style};

pub struct Font {
    pub name: &'static str,
    pub size: u32,
}

pub const DEFAULT_FONT: Font = Font { name: "Calibri", size: 11 };

pub const FONT_CHOICES: [&str; 15] = [
    "Arial", "Calibri", "Cambria", "Carlito", "Courier New", "DejaVu Sans", "Georgia", "Helvetica",
    "Liberation Sans", "Liberation Serif", "Noto Sans", "Roboto", "Times New Roman", "Ubuntu", "Verdana",
];

pub const SIZE_CHOICES: [u32; 15] = [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 22, 24, 28, 32, 36];

// Reihenfolge der Farbschema-Indizes in Excel: 0 = lt1, 1 = dk1, 2 = lt2, 3 = dk2, 4–9 = accent1–6
const THEME_ORDER: [&str; 12] = [
    "lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink",
];
const DEFAULT_THEME: [&str; 12] = [
    "FFFFFF", "000000", "E7E6E6", "44546A", "4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47", "0563C1", "954F72",
];

/// Standard-Farbschema (`DEFAULT_THEME`).
pub fn default_theme() -> Vec<String> {
    DEFAULT_THEME.iter().map(|s| s.to_string()).collect()
}

// Klassische Palette fuer `indexed`-Farben (0–63)
const INDEXED: [&str; 64] = [
    "000000", "FFFFFF", "FF0000", "00FF00", "0000FF", "FFFF00", "FF00FF", "00FFFF",
    "000000", "FFFFFF", "FF0000", "00FF00", "0000FF", "FFFF00", "FF00FF", "00FFFF",
    "800000", "008000", "000080", "808000", "800080", "008080", "C0C0C0", "808080",
    "9999FF", "993366", "FFFFCC", "CCFFFF", "660066", "FF8080", "0066CC", "CCCCFF",
    "000080", "FF00FF", "FFFF00", "00FFFF", "800080", "800000", "008080", "0000FF",
    "00CCFF", "CCFFFF", "CCFFCC", "FFFF99", "99CCFF", "FF99CC", "CC99FF", "FFCC99",
    "3366FF", "33CCCC", "99CC00", "FFCC00", "FF9900", "FF6600", "666699", "969696",
    "003366", "339966", "003300", "333300", "993300", "993366", "333399", "333333",
];

fn is_hex6(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Entspricht `new RegExp('<a:NAME>\\s*<a:(?:srgbClr val|sysClr[^>]*lastClr)="([0-9A-Fa-f]{6})"').exec(xml)`.
fn find_theme_color(xml: &str, name: &str) -> Option<String> {
    let open = format!("<a:{}>", name);
    let mut from = 0;
    while let Some(rel) = xml[from..].find(&open) {
        let start = from + rel;
        from = start + 1;
        let rest = xml[start + open.len()..].trim_start();
        let rest = match rest.strip_prefix("<a:") {
            Some(r) => r,
            None => continue,
        };
        // srgbClr val="RRGGBB"
        if let Some(r) = rest.strip_prefix("srgbClr val=\"") {
            if r.len() >= 7 && is_hex6(&r[..6]) && r.as_bytes()[6] == b'"' {
                return Some(r[..6].to_uppercase());
            }
        }
        // sysClr[^>]*lastClr="RRGGBB"
        if let Some(r) = rest.strip_prefix("sysClr") {
            let seg = &r[..r.find('>').unwrap_or(r.len())];
            let mut at = 0;
            while let Some(p) = seg[at..].find("lastClr=\"") {
                let after = &seg[at + p + 9..];
                if after.len() >= 7 && is_hex6(&after[..6]) && after.as_bytes()[6] == b'"' {
                    return Some(after[..6].to_uppercase());
                }
                at += p + 1;
            }
        }
    }
    None
}

/// Liest die Farben aus theme1.xml; liefert ein Array in Excel-Index-Reihenfolge.
pub fn parse_theme_colors(xml: Option<&str>) -> Vec<String> {
    let xml = match xml {
        Some(x) if !x.is_empty() => x,
        _ => return default_theme(),
    };
    THEME_ORDER
        .iter()
        .enumerate()
        .map(|(i, name)| find_theme_color(xml, name).unwrap_or_else(|| DEFAULT_THEME[i].to_string()))
        .collect()
}

/// `parseInt(hex, 16)` mit anschliessender Bit-Zerlegung (kein gueltiger Anfang: 0).
fn hex_to_rgb(hex: &str) -> [f64; 3] {
    let digits: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    let n = u64::from_str_radix(&digits, 16).unwrap_or(0) as u32;
    [((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64]
}

fn rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    [r, g, b]
        .iter()
        .map(|v| format!("{:02X}", (v.clamp(0.0, 255.0) + 0.0).round() as u32))
        .collect()
}

/// Hellt (tint > 0) oder dunkelt (tint < 0) eine Farbe ab, wie Excel ueber die Helligkeit (HSL).
pub fn apply_tint(hex: &str, tint: f64) -> String {
    if tint == 0.0 || tint.is_nan() {
        return hex.to_uppercase();
    }
    let rgb = hex_to_rgb(hex);
    let (mut r, mut g, mut b) = (rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let mut h = 0.0;
    let mut s = 0.0;
    let mut l = (max + min) / 2.0;
    if max != min {
        let d = max - min;
        s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h /= 6.0;
    }
    l = if tint < 0.0 { l * (1.0 + tint) } else { l * (1.0 - tint) + tint };
    let hue = |p: f64, q: f64, mut t: f64| -> f64 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 1.0 / 2.0 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    };
    if s == 0.0 {
        r = l;
        g = l;
        b = l;
    } else {
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        r = hue(p, q, h + 1.0 / 3.0);
        g = hue(p, q, h);
        b = hue(p, q, h - 1.0 / 3.0);
    }
    rgb_to_hex(r * 255.0, g * 255.0, b * 255.0)
}

/// Excel-Farbe: `{ argb } | { theme, tint } | { indexed }` (JSON-Form wie bei exceljs).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExcelColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indexed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<f64>,
}

fn index_of(n: f64) -> Option<usize> {
    if n.fract() == 0.0 && n >= 0.0 {
        Some(n as usize)
    } else {
        None
    }
}

/// Wandelt eine Excel-Farbe in '#RRGGBB' um. `theme` = Ergebnis von `parse_theme_colors` (oder `default_theme()`).
pub fn resolve_color(c: Option<&ExcelColor>, theme: &[String]) -> Option<String> {
    let c = c?;
    let hex: Option<String> = if let Some(a) = c.argb.as_ref().filter(|a| a.chars().count() >= 6) {
        let n = a.chars().count();
        Some(a.chars().skip(n - 6).collect())
    } else if let Some(t) = c.theme {
        index_of(t).and_then(|i| theme.get(i)).cloned()
    } else if let Some(i) = c.indexed {
        index_of(i).and_then(|i| INDEXED.get(i)).map(|s| s.to_string())
    } else {
        None
    };
    let hex = hex?;
    Some(format!("#{}", apply_tint(&hex, c.tint.unwrap_or(0.0))))
}

// ---------- Rahmen ----------

// Rahmenmodell (`Border`, `BorderSide`, `BorderSpec`) steht in `sheet_model`.

fn border_is_empty(b: &Border) -> bool {
    b.t.is_none() && b.b.is_none() && b.l.is_none() && b.r.is_none()
}

fn border_side(b: &Border, s: Side) -> &Option<BorderSide> {
    match s {
        Side::T => &b.t,
        Side::B => &b.b,
        Side::L => &b.l,
        Side::R => &b.r,
    }
}

fn border_side_mut(b: &mut Border, s: Side) -> &mut Option<BorderSide> {
    match s {
        Side::T => &mut b.t,
        Side::B => &mut b.b,
        Side::L => &mut b.l,
        Side::R => &mut b.r,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    T,
    B,
    L,
    R,
}

/// Reihenfolge wie `SIDES = ['t', 'b', 'l', 'r']`.
pub const SIDES: [Side; 4] = [Side::T, Side::B, Side::L, Side::R];

/// Eine Seite eines Excel-Rahmens: `{ style, color }`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExcelBorderSide {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<ExcelColor>,
}

/// Excel-Rahmen: `{ top, bottom, left, right }`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExcelBorder {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<ExcelBorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<ExcelBorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<ExcelBorderSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<ExcelBorderSide>,
}

impl ExcelBorder {
    fn side(&self, s: Side) -> &Option<ExcelBorderSide> {
        match s {
            Side::T => &self.top,
            Side::B => &self.bottom,
            Side::L => &self.left,
            Side::R => &self.right,
        }
    }
    fn side_mut(&mut self, s: Side) -> &mut Option<ExcelBorderSide> {
        match s {
            Side::T => &mut self.top,
            Side::B => &mut self.bottom,
            Side::L => &mut self.left,
            Side::R => &mut self.right,
        }
    }
}

/// Excel-Rahmen → Modell. `None`, wenn keine Seite einen Stil hat.
pub fn border_from_excel(border: Option<&ExcelBorder>, theme: &[String]) -> Option<Border> {
    let border = border?;
    let mut out = Border::default();
    for s in SIDES {
        if let Some(ExcelBorderSide { style: Some(style), color }) = border.side(s) {
            if !style.is_empty() {
                *border_side_mut(&mut out, s) = Some(BorderSide {
                    style: style.clone(),
                    color: Some(resolve_color(color.as_ref(), theme).unwrap_or_else(|| "#000000".to_string())),
                });
            }
        }
    }
    if border_is_empty(&out) {
        None
    } else {
        Some(out)
    }
}

/// Modell → Excel-Rahmen.
pub fn border_to_excel(border: Option<&Border>) -> ExcelBorder {
    let mut out = ExcelBorder::default();
    if let Some(border) = border {
        for s in SIDES {
            if let Some(b) = border_side(border, s) {
                let color = b.color.as_deref().filter(|c| !c.is_empty()).unwrap_or("#000000");
                let rest: String = color.chars().skip(1).collect();
                *out.side_mut(s) = Some(ExcelBorderSide {
                    style: Some(b.style.clone()),
                    color: Some(ExcelColor { argb: Some(format!("FF{}", rest.to_uppercase())), ..Default::default() }),
                });
            }
        }
    }
    out
}

/// Alter Stand (`border: true`) → vier duenne Rahmen. Seiten → Rahmen, sonst `None`.
pub fn normalize_border(border: Option<&BorderSpec>) -> Option<Border> {
    match border {
        Some(BorderSpec::Legacy(true)) => {
            let thin = BorderSide { style: "thin".into(), color: Some("#000000".into()) };
            Some(Border { t: Some(thin.clone()), b: Some(thin.clone()), l: Some(thin.clone()), r: Some(thin) })
        }
        Some(BorderSpec::Sides(b)) => Some(b.clone()),
        _ => None,
    }
}

/// CSS fuer eine Rahmenseite: (Breite in px, CSS-Stil, Farbe).
pub fn css_border(side: &BorderSide) -> (u32, &'static str, String) {
    let st = side.style.as_str();
    let width = if st == "thick" || st == "double" {
        3
    } else if st.starts_with("medium") {
        2
    } else {
        1
    };
    let lower = st.to_lowercase();
    let css = if st == "double" {
        "double"
    } else if lower.contains("dash") {
        "dashed"
    } else if lower.contains("dot") || st == "hair" {
        "dotted"
    } else {
        "solid"
    };
    let color = side.color.as_deref().filter(|c| !c.is_empty()).unwrap_or("#000000").to_string();
    (width, css, color)
}

/// Schriftgroesse in px fuer pt und Zoom (JS: `fontPx(pt, zoom = 1)`).
pub fn font_px(pt: f64, zoom: f64) -> f64 {
    (pt * 4.0 / 3.0 * zoom * 10.0).round() / 10.0
}

/// CSS-Schriftfamilie mit Ersatzschriften (Calibri → Carlito usw.).
pub fn css_font_family(name: Option<&str>) -> String {
    let clean = match name {
        Some(n) if !n.is_empty() => n,
        _ => DEFAULT_FONT.name,
    }
    .replace('"', "");
    let fallback = match clean.as_str() {
        "Calibri" => "\"Carlito\", sans-serif",
        "Cambria" => "\"Caladea\", serif",
        "Arial" => "\"Liberation Sans\", \"Helvetica\", sans-serif",
        "Times New Roman" => "\"Liberation Serif\", serif",
        "Courier New" => "\"Liberation Mono\", monospace",
        _ => "sans-serif",
    };
    format!("\"{}\", {}", clean, fallback)
}

/// Modus fuer `apply_borders`: all | outer | top | bottom | left | right | none
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderMode {
    All,
    Outer,
    Top,
    Bottom,
    Left,
    Right,
    None,
}

/// Standardlinie `{ style: 'thin', color: '#000000' }`.
pub fn default_line() -> BorderSide {
    BorderSide { style: "thin".into(), color: Some("#000000".into()) }
}

/// Setzt Rahmen auf einen Bereich. `line` = `None` nimmt `default_line()`.
pub fn apply_borders(sheet: &mut Sheet, range: &Range, mode: BorderMode, line: Option<&BorderSide>) {
    let line = line.cloned().unwrap_or_else(default_line);
    let r = norm_range(range);
    for i in r.r1..=r.r2 {
        for j in r.c1..=r.c2 {
            let cell = sheet.cells.get(&key(i, j)).cloned();
            let mut border = normalize_border(cell.as_ref().and_then(|c| c.s.as_ref()).and_then(|s| s.border.as_ref()))
                .unwrap_or_default();
            let mut set = |side: Side, on: bool| {
                if on {
                    *border_side_mut(&mut border, side) = Some(line.clone());
                }
            };
            match mode {
                BorderMode::All => SIDES.iter().for_each(|s| set(*s, true)),
                BorderMode::Outer => {
                    set(Side::T, i == r.r1);
                    set(Side::B, i == r.r2);
                    set(Side::L, j == r.c1);
                    set(Side::R, j == r.c2);
                }
                BorderMode::Top => set(Side::T, i == r.r1),
                BorderMode::Bottom => set(Side::B, i == r.r2),
                BorderMode::Left => set(Side::L, j == r.c1),
                BorderMode::Right => set(Side::R, j == r.c2),
                BorderMode::None => {
                    for s in SIDES {
                        *border_side_mut(&mut border, s) = None;
                    }
                }
            }
            let mut s: Style = cell.as_ref().and_then(|c| c.s.clone()).unwrap_or_default();
            s.border = if border_is_empty(&border) { None } else { Some(BorderSpec::Sides(border)) };
            let mut new_cell: Cell = cell.unwrap_or_default();
            new_cell.s = Some(s);
            set_cell(sheet, i, j, new_cell);
        }
    }
    // "Kein Rahmen" entfernt auch die angrenzenden Seiten der Nachbarzellen
    if mode == BorderMode::None {
        let clear_side = |sheet: &mut Sheet, i: i64, j: i64, side: Side| {
            let cell = match sheet.cells.get(&key(i, j)) {
                Some(c) => c.clone(),
                None => return,
            };
            let b = match normalize_border(cell.s.as_ref().and_then(|s| s.border.as_ref())) {
                Some(b) if border_side(&b, side).is_some() => b,
                _ => return,
            };
            let mut nb = b;
            *border_side_mut(&mut nb, side) = None;
            let mut s = cell.s.clone().unwrap_or_default();
            s.border = if border_is_empty(&nb) { None } else { Some(BorderSpec::Sides(nb)) };
            let mut c2 = cell;
            c2.s = Some(s);
            set_cell(sheet, i, j, c2);
        };
        for j in r.c1..=r.c2 {
            clear_side(sheet, r.r1 - 1, j, Side::B);
            clear_side(sheet, r.r2 + 1, j, Side::T);
        }
        for i in r.r1..=r.r2 {
            clear_side(sheet, i, r.c1 - 1, Side::R);
            clear_side(sheet, i, r.c2 + 1, Side::L);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet_model::create_sheet;

    const THEME_XML: &str = "<a:clrScheme name=\"Sheets\"><a:dk1><a:srgbClr val=\"000000\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1>\
<a:dk2><a:srgbClr val=\"1F1F1F\"/></a:dk2><a:lt2><a:srgbClr val=\"EEEEEE\"/></a:lt2><a:accent1><a:srgbClr val=\"4285F4\"/></a:accent1></a:clrScheme>";

    fn argb(s: &str) -> ExcelColor {
        ExcelColor { argb: Some(s.into()), ..Default::default() }
    }
    fn theme_c(i: f64) -> ExcelColor {
        ExcelColor { theme: Some(i), ..Default::default() }
    }
    fn side_keys(b: &Border) -> Vec<&'static str> {
        let mut v = Vec::new();
        for (n, s) in [("t", Side::T), ("b", Side::B), ("l", Side::L), ("r", Side::R)] {
            if border_side(b, s).is_some() {
                v.push(n);
            }
        }
        v.sort();
        v
    }
    fn cell_border(s: &Sheet, i: i64, j: i64) -> Border {
        match s.cells.get(&key(i, j)).unwrap().s.as_ref().unwrap().border.as_ref() {
            Some(BorderSpec::Sides(b)) => b.clone(),
            _ => Border::default(),
        }
    }

    // ---- Farben ----

    #[test]
    fn liest_das_farbschema_in_excel_reihenfolge() {
        let t = parse_theme_colors(Some(THEME_XML));
        assert_eq!(t[0], "FFFFFF");
        assert_eq!(t[1], "000000");
        assert_eq!(t[3], "1F1F1F");
        assert_eq!(t[4], "4285F4");
        assert_eq!(t[5], "ED7D31"); // fehlt im XML → Standard
    }

    #[test]
    fn loest_argb_theme_indexed_und_tint_auf() {
        let t = parse_theme_colors(Some(THEME_XML));
        assert_eq!(resolve_color(Some(&argb("FFFF0000")), &t).as_deref(), Some("#FF0000"));
        assert_eq!(resolve_color(Some(&theme_c(1.0)), &t).as_deref(), Some("#000000"));
        assert_eq!(
            resolve_color(Some(&ExcelColor { indexed: Some(2.0), ..Default::default() }), &t).as_deref(),
            Some("#FF0000")
        );
        assert_eq!(resolve_color(None, &t), None);
        assert_eq!(apply_tint("000000", 0.5), "808080");
        assert_eq!(apply_tint("FFFFFF", -0.5), "808080");
    }

    #[test]
    fn farbschema_sys_clr_und_standard() {
        let xml = "<a:dk1> <a:sysClr val=\"windowText\" lastClr=\"0a0B0c\"/></a:dk1>";
        assert_eq!(parse_theme_colors(Some(xml))[1], "0A0B0C");
        assert_eq!(parse_theme_colors(None), default_theme());
    }

    // ---- Rahmen ----

    #[test]
    fn liest_seiten_einzeln_und_schreibt_sie_zurueck() {
        let ex = ExcelBorder {
            top: Some(ExcelBorderSide { style: Some("thin".into()), color: Some(argb("FF000000")) }),
            left: Some(ExcelBorderSide { style: Some("medium".into()), color: None }),
            ..Default::default()
        };
        let theme = default_theme();
        let b = border_from_excel(Some(&ex), &theme).unwrap();
        assert_eq!(side_keys(&b), vec!["l", "t"]);
        assert_eq!(b.l.as_ref().unwrap().style, "medium");
        let x = border_to_excel(Some(&b));
        assert_eq!(x.top.unwrap().style.as_deref(), Some("thin"));
        assert!(x.right.is_none());
        assert_eq!(border_from_excel(Some(&ExcelBorder::default()), &theme), None);
    }

    #[test]
    fn wandelt_den_alten_wahrheitswert_in_vier_seiten_um() {
        assert_eq!(side_keys(&normalize_border(Some(&BorderSpec::Legacy(true))).unwrap()).len(), 4);
    }

    #[test]
    fn setzt_aussenrahmen_nur_an_den_kanten() {
        let mut s = create_sheet("S");
        apply_borders(&mut s, &Range { r1: 0, c1: 0, r2: 2, c2: 2 }, BorderMode::Outer, None);
        assert_eq!(side_keys(&cell_border(&s, 0, 0)), vec!["l", "t"]);
        assert!(s.cells.get(&key(1, 1)).is_none());
        assert_eq!(side_keys(&cell_border(&s, 2, 2)), vec!["b", "r"]);
    }

    #[test]
    fn entfernt_rahmen_auch_an_nachbarzellen() {
        let mut s = create_sheet("S");
        apply_borders(&mut s, &Range { r1: 0, c1: 0, r2: 1, c2: 0 }, BorderMode::All, None);
        apply_borders(&mut s, &Range { r1: 1, c1: 0, r2: 1, c2: 0 }, BorderMode::None, None);
        assert!(s.cells.get(&key(1, 0)).is_none());
        let b = cell_border(&s, 0, 0);
        assert!(b.b.is_none());
        assert!(b.t.is_some());
    }

    #[test]
    fn uebersetzt_linienarten_in_css() {
        assert_eq!(css_border(&BorderSide { style: "thin".into(), color: Some("#000000".into()) }), (1, "solid", "#000000".to_string()));
        assert_eq!(css_border(&BorderSide { style: "mediumDashed".into(), color: None }), (2, "dashed", "#000000".to_string()));
        assert_eq!(css_border(&BorderSide { style: "double".into(), color: None }).1, "double");
    }

    // ---- Schrift ----

    #[test]
    fn rechnet_pt_mit_zoom_in_px_um() {
        assert_eq!(font_px(12.0, 1.0), 16.0);
        assert_eq!(font_px(11.0, 1.6), 23.5);
    }

    #[test]
    fn setzt_ersatzschriften() {
        assert!(css_font_family(Some("Calibri")).contains("Carlito"));
        assert_eq!(css_font_family(Some("\"Google Sans Text\"")), "\"Google Sans Text\", sans-serif");
    }
}
