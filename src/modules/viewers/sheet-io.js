// Laden und Speichern von Tabellen.
// .xlsx/.xlsm: ExcelJS (behaelt Formatierung weitgehend).
// .xls/.ods: SheetJS. .csv: eigener Leser/Schreiber mit Trennzeichen-Erkennung.

import {
  createSheet, key, colToIndex, NUM_FORMATS, fmtKind, DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT, parseInput,
} from '../../logic/sheet-model.js';
import { translateFormula } from '../../logic/formula.js';
import { parseThemeColors, resolveColor, borderFromExcel, borderToExcel, normalizeBorder } from '../../logic/sheet-style.js';
import { extOf } from '../../logic/file-types.js';

async function loadExcelJS() {
  const mod = await import('exceljs');
  return mod.default ?? mod;
}

async function loadSheetJS() {
  const mod = await import('xlsx');
  return mod.default?.read ? mod.default : mod;
}

function parseRangeRef(ref) {
  const m = /^\$?([A-Z]+)\$?(\d+)(?::\$?([A-Z]+)\$?(\d+))?$/i.exec(String(ref).replace(/^.*!/, ''));
  if (!m) return null;
  const r1 = +m[2] - 1, c1 = colToIndex(m[1]);
  return { r1, c1, r2: m[4] ? +m[4] - 1 : r1, c2: m[3] ? colToIndex(m[3]) : c1 };
}

const hexToArgb = (hex) => 'FF' + hex.replace('#', '').toUpperCase();

// ---------- XLSX (ExcelJS) ----------

function styleFromExcel(cell, theme) {
  const s = {};
  const st = cell.style || {};
  if (st.font?.bold) s.bold = true;
  if (st.font?.italic) s.italic = true;
  if (st.font?.name) s.font = String(st.font.name).replace(/"/g, '');
  if (st.font?.size) s.size = st.font.size;
  const color = resolveColor(st.font?.color, theme);
  if (color && color !== '#000000') s.color = color;
  if (st.fill?.type === 'pattern' && st.fill.pattern === 'solid') {
    const fill = resolveColor(st.fill.fgColor, theme);
    if (fill) s.fill = fill;
  }
  if (['left', 'center', 'right'].includes(st.alignment?.horizontal)) s.align = st.alignment.horizontal;
  if (['top', 'middle'].includes(st.alignment?.vertical)) s.valign = st.alignment.vertical;
  if (st.alignment?.wrapText) s.wrap = true;
  if (st.numFmt && st.numFmt !== 'General') s.numFmt = st.numFmt;
  const border = borderFromExcel(st.border, theme);
  if (border) s.border = border;
  return s;
}

function autoFilterRange(af) {
  if (!af) return null;
  if (typeof af === 'string') return parseRangeRef(af);
  const end = (p) => (typeof p === 'string' ? parseRangeRef(p) : p && { r1: p.row - 1, c1: p.column - 1 });
  const a = end(af.from), b = end(af.to);
  return a && b ? { r1: a.r1, c1: a.c1, r2: b.r1, c2: b.c1 } : null;
}

async function loadXlsx(bytes) {
  const ExcelJS = await loadExcelJS();
  const book = new ExcelJS.Workbook();
  await book.xlsx.load(bytes);
  const wb = { sheets: [], source: { type: 'xlsx', book } };
  const theme = parseThemeColors(book._themes?.theme1);

  for (const ws of book.worksheets) {
    const sheet = createSheet(ws.name);
    sheet.wsId = ws.id;
    ws.eachRow({ includeEmpty: true }, (row, rn) => {
      if (row.height) sheet.rowHeights[rn - 1] = Math.round(row.height * 4 / 3);
      row.eachCell({ includeEmpty: true }, (cell, cn) => {
        if (cell.isMerged && cell.master !== cell) return;
        const s = styleFromExcel(cell, theme);
        const out = { v: null, x: JSON.parse(JSON.stringify(cell.style || {})) };
        if (Object.keys(s).length) out.s = s;
        const v = cell.value;
        if (v === null || v === undefined) { /* leer */ }
        else if (v instanceof Date) {
          out.v = Date.UTC(v.getUTCFullYear(), v.getUTCMonth(), v.getUTCDate(), v.getUTCHours(), v.getUTCMinutes(), v.getUTCSeconds()) / 86400000 + 25569;
          if (fmtKind(s.numFmt) !== 'date') out.s = { ...out.s, numFmt: NUM_FORMATS.date };
        } else if (typeof v === 'object') {
          if (v.formula) out.f = v.formula;
          else if (v.sharedFormula) {
            const master = ws.getCell(v.sharedFormula);
            const mf = master.value?.formula;
            if (mf) out.f = translateFormula(mf, cell.row - master.row, cell.col - master.col);
            else out.v = v.result ?? null;
          } else if (v.richText) out.v = v.richText.map(t => t.text).join('');
          else if (v.hyperlink) out.v = v.text ?? v.hyperlink;
          else if (v.error) out.v = v.error;
          else if ('result' in v) out.v = v.result;
        } else out.v = v;
        sheet.cells.set(key(rn - 1, cn - 1), out);
      });
    });
    for (let c = 1; c <= ws.columnCount; c++) {
      const w = ws.getColumn(c).width;
      if (w) sheet.colWidths[c - 1] = Math.round(w * 7 + 5);
    }
    for (const m of ws.model.merges || []) {
      const r = parseRangeRef(m);
      if (r) sheet.merges.push(r);
    }
    const view = (ws.views || [])[0];
    if (view?.state === 'frozen') sheet.frozen = { rows: view.ySplit || 0, cols: view.xSplit || 0 };
    if (view?.zoomScale) sheet.zoom = view.zoomScale;
    if (ws.properties?.defaultRowHeight) sheet.defRowH = Math.round(ws.properties.defaultRowHeight * 4 / 3);
    if (ws.properties?.defaultColWidth) sheet.defColW = Math.round(ws.properties.defaultColWidth * 7 + 5);
    const afr = autoFilterRange(ws.autoFilter);
    if (afr) sheet.filter = { row: afr.r1, c1: afr.c1, c2: afr.c2, hidden: {} };
    wb.sheets.push(sheet);
  }
  if (wb.sheets.length === 0) wb.sheets.push(createSheet('Tabelle1'));
  return wb;
}

function styleToExcel(cell) {
  const base = cell.x ? JSON.parse(JSON.stringify(cell.x)) : {};
  const s = cell.s || {};
  base.font = { ...(base.font || {}), bold: !!s.bold, italic: !!s.italic };
  if (s.font) base.font.name = s.font;
  if (s.size) base.font.size = s.size;
  if (s.color) base.font.color = { argb: hexToArgb(s.color) };
  else if (base.font.color && !(base.font.color.theme === 1 && !base.font.color.tint)) delete base.font.color;
  if (s.fill) base.fill = { type: 'pattern', pattern: 'solid', fgColor: { argb: hexToArgb(s.fill) } };
  else if (base.fill?.pattern === 'solid') delete base.fill;
  base.alignment = { ...(base.alignment || {}) };
  if (s.align) base.alignment.horizontal = s.align; else delete base.alignment.horizontal;
  if (s.valign) base.alignment.vertical = s.valign; else base.alignment.vertical = 'bottom';
  base.alignment.wrapText = !!s.wrap;
  base.numFmt = s.numFmt || 'General';
  base.border = borderToExcel(normalizeBorder(s.border));
  return base;
}

function excelValue(cell, computed) {
  if (cell.f) {
    const result = computed && typeof computed === 'object' && computed.code ? { error: computed.code } : computed;
    return { formula: cell.f, result: result ?? undefined };
  }
  return cell.v ?? null;
}

async function saveXlsx(wb, computeValue) {
  const book = wb.source.book;
  const keep = new Set();
  for (const sheet of wb.sheets) {
    let ws = sheet.wsId != null ? book.getWorksheet(sheet.wsId) : null;
    if (!ws) { ws = book.addWorksheet(sheet.name); sheet.wsId = ws.id; }
    keep.add(ws.id);
    ws.name = sheet.name;

    for (const m of [...(ws.model.merges || [])]) ws.unMergeCells(m);
    ws.eachRow({ includeEmpty: true }, (row) => {
      row.eachCell({ includeEmpty: true }, (c) => { c.value = null; c.style = {}; });
      row.hidden = false;
      row.height = undefined;
    });

    for (const [k, cell] of sheet.cells) {
      const [r, c] = k.split(',').map(Number);
      const xc = ws.getCell(r + 1, c + 1);
      xc.value = excelValue(cell, computeValue(sheet.name, r, c));
      xc.style = styleToExcel(cell);
    }
    for (const m of sheet.merges) ws.mergeCells(m.r1 + 1, m.c1 + 1, m.r2 + 1, m.c2 + 1);
    for (const [c, w] of Object.entries(sheet.colWidths)) ws.getColumn(+c + 1).width = Math.max(1, (w - 5) / 7);
    for (const [r, h] of Object.entries(sheet.rowHeights)) ws.getRow(+r + 1).height = h * 3 / 4;
    for (const r of sheet.hiddenRows) ws.getRow(r + 1).hidden = true;
    const { rows: fr, cols: fc } = sheet.frozen;
    const zoom = sheet.zoom && sheet.zoom !== 100 ? { zoomScale: sheet.zoom, zoomScaleNormal: sheet.zoom } : {};
    ws.views = fr || fc ? [{ state: 'frozen', xSplit: fc, ySplit: fr, ...zoom }] : [{ ...zoom }];
    if (sheet.filter) {
      ws.autoFilter = { from: { row: sheet.filter.row + 1, column: sheet.filter.c1 + 1 }, to: { row: sheet.filter.row + 1, column: sheet.filter.c2 + 1 } };
    } else ws.autoFilter = undefined;
  }
  for (const ws of [...book.worksheets]) {
    if (!keep.has(ws.id)) book.removeWorksheet(ws.id);
  }
  book.calcProperties = { ...(book.calcProperties || {}), fullCalcOnLoad: true };
  const buf = await book.xlsx.writeBuffer();
  return new Uint8Array(buf);
}

// ---------- XLS / ODS (SheetJS) ----------

async function loadSheetJSBook(bytes, ext) {
  const XLSX = await loadSheetJS();
  const book = XLSX.read(bytes, { type: 'array', cellFormula: true, cellNF: true, cellStyles: true });
  const wb = { sheets: [], source: { type: ext }, defaultFont: { name: 'Arial', size: 10 } };
  for (const name of book.SheetNames) {
    const ws = book.Sheets[name];
    const sheet = createSheet(name);
    for (const [ref, c] of Object.entries(ws)) {
      if (ref.startsWith('!')) continue;
      const pos = parseRangeRef(ref);
      if (!pos) continue;
      const out = { v: c.v ?? null };
      if (c.f) out.f = c.f;
      if (c.t === 'e') out.v = c.w ?? '#N/A';
      if (c.z && c.z !== 'General') out.s = { numFmt: c.z };
      sheet.cells.set(key(pos.r1, pos.c1), out);
    }
    for (const m of ws['!merges'] || []) sheet.merges.push({ r1: m.s.r, c1: m.s.c, r2: m.e.r, c2: m.e.c });
    (ws['!cols'] || []).forEach((col, i) => { if (col?.wpx) sheet.colWidths[i] = Math.round(col.wpx); });
    (ws['!rows'] || []).forEach((row, i) => { if (row?.hpx) sheet.rowHeights[i] = Math.round(row.hpx); });
    wb.sheets.push(sheet);
  }
  if (wb.sheets.length === 0) wb.sheets.push(createSheet('Tabelle1'));
  return wb;
}

async function saveSheetJSBook(wb, computeValue, ext) {
  const XLSX = await loadSheetJS();
  const book = XLSX.utils.book_new();
  for (const sheet of wb.sheets) {
    const ws = {};
    let maxR = 0, maxC = 0;
    for (const [k, cell] of sheet.cells) {
      const [r, c] = k.split(',').map(Number);
      const v = cell.f ? computeValue(sheet.name, r, c) : cell.v;
      if (v === null && !cell.f) continue;
      const out = {};
      if (v && typeof v === 'object' && v.code) { out.t = 'e'; out.w = v.code; }
      else if (typeof v === 'number') { out.t = 'n'; out.v = v; }
      else if (typeof v === 'boolean') { out.t = 'b'; out.v = v; }
      else { out.t = 's'; out.v = v == null ? '' : String(v); }
      if (cell.f) out.f = cell.f;
      if (cell.s?.numFmt) out.z = cell.s.numFmt;
      ws[XLSX.utils.encode_cell({ r, c })] = out;
      maxR = Math.max(maxR, r); maxC = Math.max(maxC, c);
    }
    ws['!ref'] = XLSX.utils.encode_range({ s: { r: 0, c: 0 }, e: { r: maxR, c: maxC } });
    ws['!merges'] = sheet.merges.map(m => ({ s: { r: m.r1, c: m.c1 }, e: { r: m.r2, c: m.c2 } }));
    ws['!cols'] = Object.entries(sheet.colWidths).reduce((a, [c, w]) => { a[+c] = { wpx: w }; return a; }, []);
    XLSX.utils.book_append_sheet(book, ws, sheet.name);
  }
  const out = XLSX.write(book, { type: 'array', bookType: ext === 'ods' ? 'ods' : 'biff8' });
  return new Uint8Array(out);
}

// ---------- CSV ----------

function decodeText(bytes) {
  try { return new TextDecoder('utf-8', { fatal: true }).decode(bytes).replace(/^﻿/, ''); }
  catch { return new TextDecoder('windows-1252').decode(bytes); }
}

export function detectDelimiter(text) {
  const firstLine = text.split(/\r?\n/, 1)[0] || '';
  const counts = [';', ',', '\t'].map(d => [d, firstLine.split(d).length - 1]);
  counts.sort((a, b) => b[1] - a[1]);
  return counts[0][1] > 0 ? counts[0][0] : ',';
}

export function parseCsv(text, delim) {
  const rows = [];
  let row = [], field = '', inQ = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQ) {
      if (ch === '"') {
        if (text[i + 1] === '"') { field += '"'; i++; } else inQ = false;
      } else field += ch;
    } else if (ch === '"' && field === '') inQ = true;
    else if (ch === delim) { row.push(field); field = ''; }
    else if (ch === '\n' || ch === '\r') {
      if (ch === '\r' && text[i + 1] === '\n') i++;
      row.push(field); rows.push(row); row = []; field = '';
    } else field += ch;
  }
  if (field !== '' || row.length) { row.push(field); rows.push(row); }
  return rows;
}

function loadCsv(bytes) {
  const text = decodeText(bytes);
  const delim = detectDelimiter(text);
  const sheet = createSheet('Tabelle1');
  parseCsv(text, delim).forEach((row, r) => row.forEach((val, c) => {
    if (val === '') return;
    const p = parseInput(val);
    const cell = p.f ? { v: val } : { v: p.v };
    if (p.numFmt) cell.s = { numFmt: p.numFmt };
    sheet.cells.set(key(r, c), cell);
  }));
  return { sheets: [sheet], source: { type: 'csv', delim } };
}

function csvField(v, delim) {
  let s;
  if (v === null || v === undefined) s = '';
  else if (typeof v === 'object' && v.code) s = v.code;
  else if (typeof v === 'number') s = delim === ';' ? String(v).replace('.', ',') : String(v);
  else if (typeof v === 'boolean') s = v ? 'TRUE' : 'FALSE';
  else s = String(v);
  return /["\n\r]/.test(s) || s.includes(delim) ? '"' + s.replace(/"/g, '""') + '"' : s;
}

function saveCsv(wb, computeValue) {
  const sheet = wb.sheets[0];
  const delim = wb.source.delim || ',';
  let maxR = -1, maxC = -1;
  for (const k of sheet.cells.keys()) {
    const [r, c] = k.split(',').map(Number);
    maxR = Math.max(maxR, r); maxC = Math.max(maxC, c);
  }
  const lines = [];
  for (let r = 0; r <= maxR; r++) {
    const fields = [];
    for (let c = 0; c <= maxC; c++) {
      const cell = sheet.cells.get(key(r, c));
      fields.push(csvField(cell ? (cell.f ? computeValue(sheet.name, r, c) : cell.v) : null, delim));
    }
    lines.push(fields.join(delim));
  }
  return new TextEncoder().encode(lines.join('\n') + '\n');
}

// ---------- Oeffentliche Schnittstelle ----------

export async function loadWorkbook(path, bytes) {
  const ext = extOf(path);
  if (ext === 'csv') return loadCsv(bytes);
  if (ext === 'xlsx' || ext === 'xlsm') return loadXlsx(bytes);
  return loadSheetJSBook(bytes, ext);
}

export async function saveWorkbook(wb, computeValue) {
  switch (wb.source.type) {
    case 'csv': return saveCsv(wb, computeValue);
    case 'xlsx': return saveXlsx(wb, computeValue);
    default: return saveSheetJSBook(wb, computeValue, wb.source.type);
  }
}

/** Hinweistext, was beim Speichern im jeweiligen Format verloren gehen kann. */
export function saveLossHint(type) {
  switch (type) {
    case 'csv': return 'CSV speichert nur Werte des ersten Blatts. Formeln, Formatierung und weitere Blaetter gehen verloren.';
    case 'xlsx': return 'Diagramme, Bilder, Kommentare und bedingte Formatierung koennen verloren gehen oder verrutschen.';
    default: return 'Formatierung (Schrift, Farben, Rahmen), Diagramme und Bilder gehen beim Speichern in diesem Format verloren.';
  }
}

export { DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT };
