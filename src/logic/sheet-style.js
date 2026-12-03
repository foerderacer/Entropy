// Zellstile des Tabellen-Editors: Farben aus dem Farbschema der Datei,
// Rahmen pro Seite, Schrift. Reine Logik ohne DOM.
//
// Rahmen im Stil: s.border = { t, b, l, r } mit je { style, color }.
// style: thin | medium | thick | dashed | dotted | double (Excel-Namen, weitere werden angenaehert)

import { key, normRange, setCell } from './sheet-model.js';

export const DEFAULT_FONT = { name: 'Calibri', size: 11 };

export const FONT_CHOICES = [
  'Arial', 'Calibri', 'Cambria', 'Carlito', 'Courier New', 'DejaVu Sans', 'Georgia', 'Helvetica',
  'Liberation Sans', 'Liberation Serif', 'Noto Sans', 'Roboto', 'Times New Roman', 'Ubuntu', 'Verdana',
];

export const SIZE_CHOICES = [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 22, 24, 28, 32, 36];

// Reihenfolge der Farbschema-Indizes in Excel: 0 = lt1, 1 = dk1, 2 = lt2, 3 = dk2, 4–9 = accent1–6
const THEME_ORDER = ['lt1', 'dk1', 'lt2', 'dk2', 'accent1', 'accent2', 'accent3', 'accent4', 'accent5', 'accent6', 'hlink', 'folHlink'];
const DEFAULT_THEME = ['FFFFFF', '000000', 'E7E6E6', '44546A', '4472C4', 'ED7D31', 'A5A5A5', 'FFC000', '5B9BD5', '70AD47', '0563C1', '954F72'];

// Klassische Palette fuer `indexed`-Farben (0–63)
const INDEXED = [
  '000000', 'FFFFFF', 'FF0000', '00FF00', '0000FF', 'FFFF00', 'FF00FF', '00FFFF',
  '000000', 'FFFFFF', 'FF0000', '00FF00', '0000FF', 'FFFF00', 'FF00FF', '00FFFF',
  '800000', '008000', '000080', '808000', '800080', '008080', 'C0C0C0', '808080',
  '9999FF', '993366', 'FFFFCC', 'CCFFFF', '660066', 'FF8080', '0066CC', 'CCCCFF',
  '000080', 'FF00FF', 'FFFF00', '00FFFF', '800080', '800000', '008080', '0000FF',
  '00CCFF', 'CCFFFF', 'CCFFCC', 'FFFF99', '99CCFF', 'FF99CC', 'CC99FF', 'FFCC99',
  '3366FF', '33CCCC', '99CC00', 'FFCC00', 'FF9900', 'FF6600', '666699', '969696',
  '003366', '339966', '003300', '333300', '993300', '993366', '333399', '333333',
];

/** Liest die Farben aus theme1.xml; liefert ein Array in Excel-Index-Reihenfolge. */
export function parseThemeColors(xml) {
  if (!xml) return [...DEFAULT_THEME];
  return THEME_ORDER.map((name, i) => {
    const m = new RegExp(`<a:${name}>\\s*<a:(?:srgbClr val|sysClr[^>]*lastClr)="([0-9A-Fa-f]{6})"`).exec(xml);
    return m ? m[1].toUpperCase() : DEFAULT_THEME[i];
  });
}

function hexToRgb(hex) {
  const n = parseInt(hex, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgbToHex(r, g, b) {
  return [r, g, b].map(v => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0')).join('').toUpperCase();
}

/** Hellt (tint > 0) oder dunkelt (tint < 0) eine Farbe ab, wie Excel ueber die Helligkeit (HSL). */
export function applyTint(hex, tint) {
  if (!tint) return hex.toUpperCase();
  let [r, g, b] = hexToRgb(hex).map(v => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  let h = 0, s = 0;
  let l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    h /= 6;
  }
  l = tint < 0 ? l * (1 + tint) : l * (1 - tint) + tint;
  const hue = (p, q, t) => {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  if (s === 0) { r = g = b = l; }
  else {
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    r = hue(p, q, h + 1 / 3); g = hue(p, q, h); b = hue(p, q, h - 1 / 3);
  }
  return rgbToHex(r * 255, g * 255, b * 255);
}

/** Wandelt eine Excel-Farbe ({ argb } | { theme, tint } | { indexed }) in '#RRGGBB' um. */
export function resolveColor(c, theme = DEFAULT_THEME) {
  if (!c) return null;
  let hex = null;
  if (typeof c.argb === 'string' && c.argb.length >= 6) hex = c.argb.slice(-6);
  else if (typeof c.theme === 'number') hex = theme[c.theme] ?? null;
  else if (typeof c.indexed === 'number') hex = INDEXED[c.indexed] ?? null;
  if (!hex) return null;
  return '#' + applyTint(hex, c.tint || 0);
}

// ---------- Rahmen ----------

const SIDES = ['t', 'b', 'l', 'r'];
const EXCEL_SIDE = { t: 'top', b: 'bottom', l: 'left', r: 'right' };

/** Excel-Rahmen ({ top: { style, color } ... }) → Modell ({ t, b, l, r }). */
export function borderFromExcel(border, theme) {
  if (!border) return null;
  const out = {};
  for (const s of SIDES) {
    const b = border[EXCEL_SIDE[s]];
    if (b && b.style) out[s] = { style: b.style, color: resolveColor(b.color, theme) || '#000000' };
  }
  return Object.keys(out).length ? out : null;
}

/** Modell → Excel-Rahmen. */
export function borderToExcel(border) {
  const out = {};
  for (const s of SIDES) {
    const b = border?.[s];
    if (b) out[EXCEL_SIDE[s]] = { style: b.style, color: { argb: 'FF' + (b.color || '#000000').slice(1).toUpperCase() } };
  }
  return out;
}

/** Alter Stand (border: true) → vier duenne Rahmen. */
export function normalizeBorder(border) {
  if (border === true) {
    const thin = { style: 'thin', color: '#000000' };
    return { t: thin, b: thin, l: thin, r: thin };
  }
  return border && typeof border === 'object' ? border : null;
}

/** CSS fuer eine Rahmenseite: [Breite in px, CSS-Stil, Farbe]. */
export function cssBorder(side) {
  const st = side.style;
  const width = st === 'thick' ? 3 : st === 'double' ? 3 : /^medium/.test(st) ? 2 : 1;
  const css = st === 'double' ? 'double' : /dash/i.test(st) ? 'dashed' : /dot/i.test(st) || st === 'hair' ? 'dotted' : 'solid';
  return [width, css, side.color || '#000000'];
}

/**
 * Setzt Rahmen auf einen Bereich.
 * mode: all | outer | top | bottom | left | right | none
 */
export function applyBorders(sheet, range, mode, line = { style: 'thin', color: '#000000' }) {
  const r = normRange(range);
  for (let i = r.r1; i <= r.r2; i++) {
    for (let j = r.c1; j <= r.c2; j++) {
      const cell = sheet.cells.get(key(i, j));
      const border = { ...(normalizeBorder(cell?.s?.border) || {}) };
      const set = (side, on) => { if (on) border[side] = { ...line }; };
      switch (mode) {
        case 'all': SIDES.forEach(s => set(s, true)); break;
        case 'outer':
          set('t', i === r.r1); set('b', i === r.r2); set('l', j === r.c1); set('r', j === r.c2);
          break;
        case 'top': set('t', i === r.r1); break;
        case 'bottom': set('b', i === r.r2); break;
        case 'left': set('l', j === r.c1); break;
        case 'right': set('r', j === r.c2); break;
        case 'none': SIDES.forEach(s => delete border[s]); break;
      }
      const s = { ...(cell?.s || {}) };
      if (Object.keys(border).length) s.border = border; else delete s.border;
      setCell(sheet, i, j, { ...(cell || { v: null }), s });
    }
  }
  // "Kein Rahmen" entfernt auch die angrenzenden Seiten der Nachbarzellen
  if (mode === 'none') {
    const clearSide = (i, j, side) => {
      const cell = sheet.cells.get(key(i, j));
      const b = normalizeBorder(cell?.s?.border);
      if (!b?.[side]) return;
      const nb = { ...b };
      delete nb[side];
      const s = { ...cell.s };
      if (Object.keys(nb).length) s.border = nb; else delete s.border;
      setCell(sheet, i, j, { ...cell, s });
    };
    for (let j = r.c1; j <= r.c2; j++) { clearSide(r.r1 - 1, j, 'b'); clearSide(r.r2 + 1, j, 't'); }
    for (let i = r.r1; i <= r.r2; i++) { clearSide(i, r.c1 - 1, 'r'); clearSide(i, r.c2 + 1, 'l'); }
  }
}

/** Schriftgroesse in px fuer pt und Zoom. */
export function fontPx(pt, zoom = 1) {
  return Math.round(pt * 4 / 3 * zoom * 10) / 10;
}

/** CSS-Schriftfamilie mit Ersatzschriften (Calibri → Carlito usw.). */
export function cssFontFamily(name) {
  const fallback = {
    Calibri: '"Carlito", sans-serif',
    Cambria: '"Caladea", serif',
    Arial: '"Liberation Sans", "Helvetica", sans-serif',
    'Times New Roman': '"Liberation Serif", serif',
    'Courier New': '"Liberation Mono", monospace',
  };
  const clean = String(name || DEFAULT_FONT.name).replace(/"/g, '');
  return `"${clean}", ${fallback[clean] || 'sans-serif'}`;
}
