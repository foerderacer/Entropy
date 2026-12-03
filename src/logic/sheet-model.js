// Datenmodell des Tabellen-Editors – reine Logik ohne DOM.
//
// Workbook: { sheets: Sheet[] }
// Sheet: { name, cells: Map<"r,c", Cell>, colWidths: {}, rowHeights: {},
//          merges: [{r1,c1,r2,c2}], frozen: {rows, cols}, hiddenRows: Set,
//          filter: { row, c1, c2, hidden: { [col]: string[] } } | null }
// Cell: { v: Wert (Zahl, Text, Wahrheitswert, null), f: Formel ohne "=", s: Stil }
// Stil: { bold, italic, color, fill, align, numFmt, border }

import { shiftFormula, translateFormula, renameSheetInFormula } from './formula.js';

export const DEFAULT_COL_WIDTH = 90;
export const DEFAULT_ROW_HEIGHT = 22;

export const NUM_FORMATS = {
  general: 'General',
  number: '#,##0.00',
  percent: '0.00%',
  currency: '#,##0.00 "€"',
  date: 'dd.mm.yyyy',
};

// ---------- Adressen ----------

export function colToIndex(letters) {
  let n = 0;
  for (const ch of letters.toUpperCase()) n = n * 26 + (ch.charCodeAt(0) - 64);
  return n - 1;
}

export function indexToCol(i) {
  let s = '';
  i += 1;
  while (i > 0) {
    const m = (i - 1) % 26;
    s = String.fromCharCode(65 + m) + s;
    i = Math.floor((i - 1) / 26);
  }
  return s;
}

export const key = (r, c) => r + ',' + c;
export const addr = (r, c) => indexToCol(c) + (r + 1);

export function parseAddr(a) {
  const m = /^\$?([A-Za-z]{1,3})\$?(\d+)$/.exec(a.trim());
  if (!m) return null;
  return { row: parseInt(m[2], 10) - 1, col: colToIndex(m[1]) };
}

export function normRange(r) {
  return {
    r1: Math.min(r.r1, r.r2), r2: Math.max(r.r1, r.r2),
    c1: Math.min(r.c1, r.c2), c2: Math.max(r.c1, r.c2),
  };
}

// ---------- Modell ----------

export function createSheet(name) {
  return {
    name, cells: new Map(), colWidths: {}, rowHeights: {}, merges: [],
    frozen: { rows: 0, cols: 0 }, hiddenRows: new Set(), filter: null,
  };
}

export function usedBounds(sheet) {
  let rows = 0, cols = 0;
  for (const k of sheet.cells.keys()) {
    const [r, c] = k.split(',').map(Number);
    if (r + 1 > rows) rows = r + 1;
    if (c + 1 > cols) cols = c + 1;
  }
  for (const m of sheet.merges) {
    rows = Math.max(rows, m.r2 + 1);
    cols = Math.max(cols, m.c2 + 1);
  }
  return { rows, cols };
}

export function isEmptyCell(cell) {
  return !cell || ((cell.v === null || cell.v === undefined || cell.v === '') && !cell.f && (!cell.s || Object.keys(cell.s).length === 0));
}

export function setCell(sheet, r, c, cell) {
  if (isEmptyCell(cell)) sheet.cells.delete(key(r, c));
  else sheet.cells.set(key(r, c), cell);
}

export function cloneWorkbook(wb) {
  return {
    sheets: wb.sheets.map(s => ({
      ...s,
      cells: new Map([...s.cells].map(([k, v]) => [k, { ...v, s: v.s ? { ...v.s } : undefined }])),
      colWidths: { ...s.colWidths },
      rowHeights: { ...s.rowHeights },
      merges: s.merges.map(m => ({ ...m })),
      frozen: { ...s.frozen },
      hiddenRows: new Set(s.hiddenRows),
      filter: s.filter ? { ...s.filter, hidden: { ...s.filter.hidden } } : null,
    })),
  };
}

// ---------- Eingabe und Anzeige ----------

/** Wandelt eine Benutzereingabe in Wert, Formel und ggf. Zahlenformat um. */
export function parseInput(text) {
  if (text === null || text === undefined) return { v: null };
  const t = String(text);
  if (t.startsWith('=') && t.length > 1) return { f: t.slice(1) };
  const s = t.trim();
  if (s === '') return { v: null };
  if (/^-?\d+(,\d+)?$/.test(s)) return { v: parseFloat(s.replace(',', '.')) };
  if (/^-?\d+\.\d+$/.test(s) || /^-?\d+$/.test(s)) return { v: parseFloat(s) };
  if (/^-?\d{1,3}(\.\d{3})+(,\d+)?$/.test(s)) return { v: parseFloat(s.replace(/\./g, '').replace(',', '.')) };
  let m = /^(-?\d+(?:[.,]\d+)?)\s?%$/.exec(s);
  if (m) return { v: parseFloat(m[1].replace(',', '.')) / 100, numFmt: NUM_FORMATS.percent };
  m = /^(-?\d+(?:[.,]\d+)?)\s?€$/.exec(s);
  if (m) return { v: parseFloat(m[1].replace(',', '.')), numFmt: NUM_FORMATS.currency };
  m = /^(\d{1,2})\.(\d{1,2})\.(\d{4})$/.exec(s);
  if (m) {
    const serial = Date.UTC(+m[3], +m[2] - 1, +m[1]) / 86400000 + 25569;
    return { v: serial, numFmt: NUM_FORMATS.date };
  }
  const up = s.toUpperCase();
  if (up === 'WAHR' || up === 'TRUE') return { v: true };
  if (up === 'FALSCH' || up === 'FALSE') return { v: false };
  return { v: t };
}

/** Text fuer das Eingabefeld (Rohinhalt). */
export function inputText(cell) {
  if (!cell) return '';
  if (cell.f) return '=' + cell.f;
  if (cell.v === null || cell.v === undefined) return '';
  if (typeof cell.v === 'number') {
    if (fmtKind(cell.s?.numFmt) === 'date') return formatDate(cell.v);
    if (fmtKind(cell.s?.numFmt) === 'percent') return String(+(cell.v * 100).toFixed(10)).replace('.', ',') + '%';
    return String(cell.v).replace('.', ',');
  }
  if (typeof cell.v === 'boolean') return cell.v ? 'WAHR' : 'FALSCH';
  return String(cell.v);
}

export function fmtKind(numFmt) {
  if (!numFmt || numFmt === 'General' || numFmt === '@') return 'general';
  if (numFmt.includes('%')) return 'percent';
  if (/[€$£]|\[\$/.test(numFmt)) return 'currency';
  if (/(^|[^"\\])[dy]|mm[./-]|[./-]mm|h:mm/i.test(numFmt.replace(/"[^"]*"/g, ''))) return 'date';
  if (/0/.test(numFmt)) return 'number';
  return 'general';
}

function decimalsOf(numFmt) {
  const m = /0\.(0+)/.exec(numFmt || '');
  return m ? m[1].length : 0;
}

const deNum = (n, min, max) => n.toLocaleString('de-DE', { minimumFractionDigits: min, maximumFractionDigits: max });

export function formatDate(serial) {
  const d = new Date(Math.round((serial - 25569) * 86400000));
  const dd = String(d.getUTCDate()).padStart(2, '0');
  const mm = String(d.getUTCMonth() + 1).padStart(2, '0');
  return `${dd}.${mm}.${d.getUTCFullYear()}`;
}

/** Anzeigetext eines berechneten Werts mit Zahlenformat. */
export function formatValue(v, numFmt) {
  if (v === null || v === undefined) return '';
  if (typeof v === 'object' && v.code) return v.code;
  if (typeof v === 'boolean') return v ? 'WAHR' : 'FALSCH';
  if (typeof v !== 'number') return String(v);
  const kind = fmtKind(numFmt);
  const dec = decimalsOf(numFmt);
  switch (kind) {
    case 'percent': return deNum(v * 100, dec, dec) + ' %';
    case 'currency': return deNum(v, dec, dec) + ' €';
    case 'date': return formatDate(v);
    case 'number': return numFmt.includes(',') ? deNum(v, dec, dec) : v.toFixed(dec).replace('.', ',');
    default: {
      if (Number.isInteger(v)) return String(v);
      return String(+v.toPrecision(12)).replace('.', ',');
    }
  }
}

// ---------- Zeilen und Spalten ----------

function shiftCellMap(sheet, axis, at, count) {
  const next = new Map();
  for (const [k, cell] of sheet.cells) {
    let [r, c] = k.split(',').map(Number);
    const v = axis === 'row' ? r : c;
    if (count < 0 && v >= at && v < at - count) continue;
    const nv = v >= at ? v + count : v;
    if (axis === 'row') r = nv; else c = nv;
    next.set(key(r, c), cell);
  }
  sheet.cells = next;
}

function shiftSizes(obj, at, count) {
  const out = {};
  for (const [k, w] of Object.entries(obj)) {
    const i = Number(k);
    if (count < 0 && i >= at && i < at - count) continue;
    out[i >= at ? i + count : i] = w;
  }
  return out;
}

function shiftMerges(sheet, axis, at, count) {
  const [a, b] = axis === 'row' ? ['r1', 'r2'] : ['c1', 'c2'];
  sheet.merges = sheet.merges.map(m => {
    const n = { ...m };
    if (count > 0) {
      if (n[a] >= at) n[a] += count;
      if (n[b] >= at) n[b] += count;
    } else {
      const del = -count;
      const map = (v, isEnd) => {
        if (v < at) return v;
        if (v >= at + del) return v - del;
        return isEnd ? at - 1 : at;
      };
      n[a] = map(n[a], false);
      n[b] = map(n[b], true);
    }
    return n;
  }).filter(m => m.r2 >= m.r1 && m.c2 >= m.c1 && (m.r2 > m.r1 || m.c2 > m.c1));
}

/**
 * Fuegt `count` Zeilen/Spalten ab Index `at` ein (count > 0) oder loescht sie
 * (count < 0). Passt Formeln in allen Blaettern an.
 */
export function insertDelete(wb, sheetIndex, axis, at, count) {
  const sheet = wb.sheets[sheetIndex];
  shiftCellMap(sheet, axis, at, count);
  if (axis === 'row') {
    sheet.rowHeights = shiftSizes(sheet.rowHeights, at, count);
    const hidden = new Set();
    for (const r of sheet.hiddenRows) {
      if (count < 0 && r >= at && r < at - count) continue;
      hidden.add(r >= at ? r + count : r);
    }
    sheet.hiddenRows = hidden;
  } else {
    sheet.colWidths = shiftSizes(sheet.colWidths, at, count);
  }
  shiftMerges(sheet, axis, at, count);
  for (const s of wb.sheets) {
    for (const cell of s.cells.values()) {
      if (cell.f) cell.f = shiftFormula(cell.f, s.name, sheet.name, axis, at, count);
    }
  }
}

export function renameSheet(wb, index, newName) {
  const old = wb.sheets[index].name;
  wb.sheets[index].name = newName;
  for (const s of wb.sheets) {
    for (const cell of s.cells.values()) {
      if (cell.f) cell.f = renameSheetInFormula(cell.f, old, newName);
    }
  }
}

// ---------- Bereiche ----------

/** Kopiert Zellen eines Bereichs (fuer Zwischenablage). */
export function copyRange(sheet, range) {
  const r = normRange(range);
  const rows = [];
  for (let i = r.r1; i <= r.r2; i++) {
    const row = [];
    for (let j = r.c1; j <= r.c2; j++) {
      const cell = sheet.cells.get(key(i, j));
      row.push(cell ? { ...cell, s: cell.s ? { ...cell.s } : undefined } : null);
    }
    rows.push(row);
  }
  return { origin: { row: r.r1, col: r.c1 }, rows };
}

/** Fuegt kopierte Zellen ab (row, col) ein, verschiebt relative Formelbezuege. */
export function pasteCells(sheet, clip, row, col) {
  const dr = row - clip.origin.row;
  const dc = col - clip.origin.col;
  clip.rows.forEach((cells, i) => {
    cells.forEach((cell, j) => {
      if (!cell) { sheet.cells.delete(key(row + i, col + j)); return; }
      const copy = { ...cell, s: cell.s ? { ...cell.s } : undefined };
      if (copy.f) copy.f = translateFormula(copy.f, dr, dc);
      setCell(sheet, row + i, col + j, copy);
    });
  });
}

export function clearRange(sheet, range, keepStyle = true) {
  const r = normRange(range);
  for (let i = r.r1; i <= r.r2; i++) {
    for (let j = r.c1; j <= r.c2; j++) {
      const cell = sheet.cells.get(key(i, j));
      if (!cell) continue;
      if (keepStyle && cell.s) setCell(sheet, i, j, { v: null, s: cell.s });
      else sheet.cells.delete(key(i, j));
    }
  }
}

/** Fuellt die oberste Zeile des Bereichs nach unten aus (Strg+D). */
export function fillDown(sheet, range) {
  const r = normRange(range);
  for (let j = r.c1; j <= r.c2; j++) {
    const src = sheet.cells.get(key(r.r1, j));
    for (let i = r.r1 + 1; i <= r.r2; i++) {
      if (!src) { sheet.cells.delete(key(i, j)); continue; }
      const copy = { ...src, s: src.s ? { ...src.s } : undefined };
      if (copy.f) copy.f = translateFormula(copy.f, i - r.r1, 0);
      setCell(sheet, i, j, copy);
    }
  }
}

/** Text der Zellen als Tab-getrennte Zeilen (fuer externe Programme). */
export function rangeToTsv(rows, display) {
  return rows.map((row, i) => row.map((_, j) => display(i, j).replace(/[\t\n]/g, ' ')).join('\t')).join('\n');
}

export function parseTsv(text) {
  const lines = text.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n');
  return lines.map(l => l.split('\t'));
}

/** Sortiert die Zeilen eines Bereichs nach einer Spalte. Formeln bleiben unveraendert. */
export function sortRange(sheet, range, col, ascending, valueOf) {
  const r = normRange(range);
  const rows = [];
  for (let i = r.r1; i <= r.r2; i++) {
    const cells = [];
    for (let j = r.c1; j <= r.c2; j++) cells.push(sheet.cells.get(key(i, j)) || null);
    rows.push({ cells, sortVal: valueOf(i, col), from: i });
  }
  const rank = (v) => (v === null || v === undefined || v === '' ? 3 : typeof v === 'number' ? 0 : typeof v === 'string' ? 1 : 2);
  rows.sort((a, b) => {
    const ra = rank(a.sortVal), rb = rank(b.sortVal);
    if (ra === 3 || rb === 3) return ra - rb; // leere Zellen immer ans Ende
    let d = ra - rb;
    if (d === 0) {
      if (ra === 0) d = a.sortVal - b.sortVal;
      else d = String(a.sortVal).localeCompare(String(b.sortVal), 'de', { numeric: true, sensitivity: 'base' });
    }
    return ascending ? d : -d;
  });
  // Wie in Excel: Formeln wandern mit ihrer Zeile, relative Bezuege folgen.
  rows.forEach((row, idx) => {
    const target = r.r1 + idx;
    row.cells.forEach((cell, j) => {
      if (!cell) { sheet.cells.delete(key(target, r.c1 + j)); return; }
      const moved = cell.f && target !== row.from ? { ...cell, f: translateFormula(cell.f, target - row.from, 0) } : cell;
      sheet.cells.set(key(target, r.c1 + j), moved);
    });
  });
}

/** Berechnet die durch den Filter versteckten Zeilen. */
export function applyFilter(sheet, displayOf) {
  const f = sheet.filter;
  sheet.hiddenRows = new Set();
  if (!f) return;
  const { rows } = usedBounds(sheet);
  for (let r = f.row + 1; r < rows; r++) {
    for (const [col, hidden] of Object.entries(f.hidden)) {
      if (hidden.length && hidden.includes(displayOf(r, Number(col)))) {
        sheet.hiddenRows.add(r);
        break;
      }
    }
  }
}

/** Findet die Zusammenfuehrung, die (r, c) enthaelt. */
export function mergeAt(sheet, r, c) {
  return sheet.merges.find(m => r >= m.r1 && r <= m.r2 && c >= m.c1 && c <= m.c2) || null;
}

export function mergeRange(sheet, range) {
  const r = normRange(range);
  if (r.r1 === r.r2 && r.c1 === r.c2) return;
  sheet.merges = sheet.merges.filter(m => m.r2 < r.r1 || m.r1 > r.r2 || m.c2 < r.c1 || m.c1 > r.c2);
  // Nur die linke obere Zelle behaelt ihren Inhalt.
  for (let i = r.r1; i <= r.r2; i++) {
    for (let j = r.c1; j <= r.c2; j++) {
      if (i === r.r1 && j === r.c1) continue;
      sheet.cells.delete(key(i, j));
    }
  }
  sheet.merges.push(r);
}

export function unmergeRange(sheet, range) {
  const r = normRange(range);
  sheet.merges = sheet.merges.filter(m => m.r2 < r.r1 || m.r1 > r.r2 || m.c2 < r.c1 || m.c1 > r.c2);
}

export function uniqueSheetName(wb, base = 'Tabelle') {
  let i = wb.sheets.length + 1;
  const names = new Set(wb.sheets.map(s => s.name.toLowerCase()));
  while (names.has((base + i).toLowerCase())) i++;
  return base + i;
}
