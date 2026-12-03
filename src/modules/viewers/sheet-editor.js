// Tabellen-Editor: Raster mit Bearbeitungsleiste, Formeln, Formatierung,
// Blaettern, Sortieren, Filter und Suchen/Ersetzen.
//
// Aufbau: Ueber den gezeichneten Ebenen liegt ein durchsichtiges Scroll-
// Element. Es liefert die Scrollbalken und nimmt alle Mausereignisse an;
// die getroffene Zelle wird aus den Koordinaten berechnet. Gezeichnet werden
// nur die sichtbaren Zellen, getrennt nach fixierten und scrollenden Bereichen.

import * as formulajs from '@formulajs/formulajs';
import { parse, evaluate, setFunctions, FormulaError, ERR } from '../../logic/formula.js';
import {
  key, addr, parseAddr, normRange, indexToCol, createSheet, usedBounds, setCell, cloneWorkbook,
  parseInput, inputText, formatValue, fmtKind, NUM_FORMATS, DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT,
  insertDelete, renameSheet, copyRange, pasteCells, clearRange, fillDown, rangeToTsv, parseTsv,
  sortRange, applyFilter, mergeAt, mergeRange, unmergeRange, uniqueSheetName,
} from '../../logic/sheet-model.js';
import { showMenu, showMenuAt } from '../popup-menu.js';
import {
  DEFAULT_FONT, FONT_CHOICES, SIZE_CHOICES, applyBorders, normalizeBorder, cssBorder, fontPx, cssFontFamily,
} from '../../logic/sheet-style.js';

setFunctions(formulajs);

const HEAD_W = 46;
const HEAD_H = 22;
const UNDO_MAX = 50;
const ZOOM_STEPS = [50, 75, 90, 100, 110, 125, 150, 160, 175, 200];

const FMT_OPTIONS = [
  ['general', 'Standard'], ['number', 'Zahl'], ['percent', 'Prozent'], ['currency', 'Waehrung'], ['date', 'Datum'],
];

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export class SheetEditor {
  /**
   * @param {HTMLElement} host
   * @param {object} wb Arbeitsmappe aus sheet-io
   * @param {{ onDirty: Function, onSave: Function }} hooks
   */
  constructor(host, wb, hooks) {
    this.host = host;
    this.wb = wb;
    this.hooks = hooks;
    this.si = 0;
    this.sel = { r1: 0, c1: 0, r2: 0, c2: 0 };
    this.active = { r: 0, c: 0 };
    this.undoStack = [];
    this.redoStack = [];
    this.cache = new Map();
    this.astCache = new Map();
    this.computing = new Set();
    this.editing = null;
    this.clip = null;
    this.searchMatch = null;
    this.defaultFont = wb.defaultFont || DEFAULT_FONT;
    this.build();
    this.recalcAll();
  }

  get sheet() { return this.wb.sheets[this.si]; }

  // ---------- Berechnung ----------

  sheetByName(name) {
    const low = String(name).toLowerCase();
    return this.wb.sheets.find(s => s.name.toLowerCase() === low) || null;
  }

  value(sheetName, r, c) {
    const sheet = this.sheetByName(sheetName);
    if (!sheet) return new FormulaError(ERR.REF);
    const cell = sheet.cells.get(key(r, c));
    if (!cell) return null;
    if (!cell.f) return cell.v ?? null;
    const ck = sheet.name + '|' + r + ',' + c;
    if (this.cache.has(ck)) return this.cache.get(ck);
    if (this.computing.has(ck)) return new FormulaError(ERR.CIRC);
    this.computing.add(ck);
    let ast = this.astCache.get(cell.f);
    if (ast === undefined) {
      try { ast = parse(cell.f); } catch (e) { ast = e instanceof FormulaError ? e : new FormulaError(ERR.NAME); }
      this.astCache.set(cell.f, ast);
    }
    let v = ast instanceof FormulaError ? ast : evaluate(ast, {
      sheet: sheet.name,
      getValue: (s, rr, cc) => this.value(s, rr, cc),
      usedRows: (s) => usedBounds(this.sheetByName(s) || sheet).rows,
    });
    if (Array.isArray(v)) v = v[0]?.[0] ?? null;
    this.computing.delete(ck);
    this.cache.set(ck, v);
    return v;
  }

  recalcAll() {
    this.cache.clear();
    this.computing.clear();
  }

  display(sheet, r, c) {
    const cell = sheet.cells.get(key(r, c));
    if (!cell) return '';
    return formatValue(this.value(sheet.name, r, c), cell.s?.numFmt);
  }

  // ---------- Aenderungen ----------

  snapshot() {
    this.undoStack.push({ wb: cloneWorkbook(this.wb), si: this.si });
    if (this.undoStack.length > UNDO_MAX) this.undoStack.shift();
    this.redoStack = [];
  }

  restore(state) {
    this.wb.sheets = state.wb.sheets;
    this.si = Math.min(state.si, this.wb.sheets.length - 1);
    this.changed(true);
  }

  undo() {
    const s = this.undoStack.pop();
    if (!s) return;
    this.redoStack.push({ wb: cloneWorkbook(this.wb), si: this.si });
    this.restore(s);
  }

  redo() {
    const s = this.redoStack.pop();
    if (!s) return;
    this.undoStack.push({ wb: cloneWorkbook(this.wb), si: this.si });
    this.restore(s);
  }

  /** Fuehrt eine Aenderung mit Rueckgaengig-Punkt aus. */
  mutate(fn) {
    this.snapshot();
    fn();
    this.changed(true);
  }

  changed(structure = false) {
    this.recalcAll();
    if (this.sheet.filter) applyFilter(this.sheet, (r, c) => this.display(this.sheet, r, c));
    this.hooks.onDirty?.();
    if (structure) { this.renderTabs(); this.layout(); }
    this.render();
  }

  /** Ersetzt die Arbeitsmappe (z. B. nach Neu laden). */
  replaceWorkbook(wb) {
    this.wb = wb;
    this.si = Math.min(this.si, wb.sheets.length - 1);
    this.undoStack = [];
    this.redoStack = [];
    this.recalcAll();
    this.renderTabs();
    this.layout();
    this.render();
  }

  computeValue = (sheetName, r, c) => this.value(sheetName, r, c);

  // ---------- Aufbau ----------

  build() {
    const root = el('div', 'sheet-editor');
    this.root = root;

    // Werkzeugleiste
    const tb = el('div', 'sheet-toolbar');
    const btn = (label, title, fn, cls = '') => {
      const b = el('button', 'sheet-btn ' + cls, label);
      b.title = title;
      b.addEventListener('mousedown', e => e.preventDefault());
      b.addEventListener('click', () => { fn(b); this.focusGrid(); });
      tb.appendChild(b);
      return b;
    };
    const sep = () => tb.appendChild(el('span', 'sheet-sep'));

    btn('↶', 'Rueckgaengig (Strg+Z)', () => this.undo());
    btn('↷', 'Wiederholen (Strg+Y)', () => this.redo());
    sep();
    this.boldBtn = btn('F', 'Fett (Strg+B)', () => this.toggleStyle('bold'), 'b');
    this.italicBtn = btn('K', 'Kursiv (Strg+I)', () => this.toggleStyle('italic'), 'i');
    this.fontSel = el('select', 'sheet-select sheet-font');
    this.fontSel.title = 'Schriftart';
    this.fontSel.addEventListener('change', () => { this.setStyle('font', this.fontSel.value); this.focusGrid(); });
    tb.appendChild(this.fontSel);
    this.sizeSel = el('select', 'sheet-select sheet-size');
    this.sizeSel.title = 'Schriftgroesse';
    this.sizeSel.addEventListener('change', () => { this.setStyle('size', Number(this.sizeSel.value)); this.focusGrid(); });
    tb.appendChild(this.sizeSel);
    this.fillFontOptions();
    this.colorInput = this.colorPicker(tb, 'A', 'Schriftfarbe', (v) => this.setStyle('color', v));
    this.fillInput = this.colorPicker(tb, '▇', 'Fuellfarbe', (v) => this.setStyle('fill', v));
    btn('⌫', 'Formatierung entfernen', () => this.clearStyle());
    sep();
    btn('⇤', 'Linksbuendig', () => this.setStyle('align', 'left'));
    btn('↔', 'Zentriert', () => this.setStyle('align', 'center'));
    btn('⇥', 'Rechtsbuendig', () => this.setStyle('align', 'right'));
    btn('▢ ▾', 'Rahmen', (b) => showMenuAt(b, [
      { label: 'Alle Rahmen', action: () => this.setBorders('all') },
      { label: 'Aussenrahmen', action: () => this.setBorders('outer') },
      { label: 'Dicker Aussenrahmen', action: () => this.setBorders('outer', { style: 'medium', color: '#000000' }) },
      '-',
      { label: 'Rahmen oben', action: () => this.setBorders('top') },
      { label: 'Rahmen unten', action: () => this.setBorders('bottom') },
      { label: 'Rahmen links', action: () => this.setBorders('left') },
      { label: 'Rahmen rechts', action: () => this.setBorders('right') },
      '-',
      { label: 'Kein Rahmen', action: () => this.setBorders('none') },
    ]));
    btn('⤓ ▾', 'Vertikale Ausrichtung und Umbruch', (b) => showMenuAt(b, [
      { label: 'Oben', action: () => this.setStyle('valign', 'top') },
      { label: 'Mitte', action: () => this.setStyle('valign', 'middle') },
      { label: 'Unten', action: () => this.setStyle('valign', null) },
      '-',
      { label: 'Zeilenumbruch ein/aus', action: () => this.toggleStyle('wrap') },
    ]));
    sep();
    const fmtSel = el('select', 'sheet-select');
    fmtSel.title = 'Zahlenformat';
    for (const [v, l] of FMT_OPTIONS) { const o = el('option', '', l); o.value = v; fmtSel.appendChild(o); }
    fmtSel.addEventListener('change', () => { this.setStyle('numFmt', fmtSel.value === 'general' ? null : NUM_FORMATS[fmtSel.value]); this.focusGrid(); });
    tb.appendChild(fmtSel);
    this.fmtSel = fmtSel;
    btn('⊞', 'Zellen verbinden / trennen', () => this.toggleMerge());
    sep();
    btn('Zeile +', 'Zeile oberhalb einfuegen', () => this.insertRows());
    btn('Zeile −', 'Zeile loeschen', () => this.deleteRows());
    btn('Spalte +', 'Spalte links einfuegen', () => this.insertCols());
    btn('Spalte −', 'Spalte loeschen', () => this.deleteCols());
    sep();
    btn('Fixieren ▾', 'Zeilen/Spalten fixieren', (b) => showMenuAt(b, [
      { label: 'Keine Fixierung', action: () => this.setFrozen(0, 0) },
      { label: 'Erste Zeile', action: () => this.setFrozen(1, 0) },
      { label: 'Erste Spalte', action: () => this.setFrozen(0, 1) },
      { label: 'Bis zur aktiven Zelle', action: () => this.setFrozen(this.active.r, this.active.c) },
    ]));
    btn('A→Z', 'Aufsteigend sortieren', () => this.sort(true));
    btn('Z→A', 'Absteigend sortieren', () => this.sort(false));
    btn('Filter', 'Filter ein/aus', () => this.toggleFilter());
    btn('Suchen', 'Suchen und Ersetzen (Strg+F)', () => this.openSearch());
    root.appendChild(tb);

    // Bearbeitungsleiste
    const fb = el('div', 'sheet-formula-bar');
    this.nameBox = el('input', 'sheet-namebox');
    this.nameBox.title = 'Zelladresse – Eingabe springt zur Zelle';
    this.nameBox.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      const a = parseAddr(this.nameBox.value);
      if (a) this.select(a.row, a.col);
      this.focusGrid();
    });
    fb.appendChild(this.nameBox);
    fb.appendChild(el('span', 'sheet-fx', 'fx'));
    this.formulaInput = el('input', 'sheet-formula-input');
    this.formulaInput.addEventListener('focus', () => {
      if (!this.editing) this.startEdit(false, null, 'bar');
    });
    this.formulaInput.addEventListener('input', () => {
      if (this.editing && this.editor) this.editor.value = this.formulaInput.value;
    });
    this.formulaInput.addEventListener('keydown', (e) => this.onEditKey(e));
    fb.appendChild(this.formulaInput);
    root.appendChild(fb);

    // Suchleiste
    this.searchBar = el('div', 'sheet-search');
    this.searchBar.style.display = 'none';
    this.findInput = el('input');
    this.findInput.placeholder = 'Suchen';
    this.replaceInput = el('input');
    this.replaceInput.placeholder = 'Ersetzen durch';
    const sbtn = (label, fn) => { const b = el('button', 'sheet-btn', label); b.addEventListener('click', fn); this.searchBar.appendChild(b); };
    this.searchBar.append(this.findInput, this.replaceInput);
    sbtn('Weiter', () => this.findNext());
    sbtn('Ersetzen', () => this.replaceOne());
    sbtn('Alle ersetzen', () => this.replaceAll());
    sbtn('×', () => { this.searchBar.style.display = 'none'; this.focusGrid(); });
    this.searchInfo = el('span', 'sheet-search-info');
    this.searchBar.appendChild(this.searchInfo);
    this.findInput.addEventListener('keydown', (e) => { if (e.key === 'Enter') this.findNext(); if (e.key === 'Escape') { this.searchBar.style.display = 'none'; this.focusGrid(); } });
    root.appendChild(this.searchBar);

    // Raster
    const wrap = el('div', 'sheet-grid');
    this.wrap = wrap;
    this.layers = {};
    for (const name of ['main', 'top', 'left', 'corner', 'colHead', 'colHeadF', 'rowHead', 'rowHeadF']) {
      const clip = el('div', 'sheet-clip sheet-clip-' + name);
      const inner = el('div', 'sheet-layer');
      clip.appendChild(inner);
      wrap.appendChild(clip);
      this.layers[name] = { clip, inner };
    }
    const cornerHead = el('div', 'sheet-corner-head');
    wrap.appendChild(cornerHead);
    this.scroller = el('div', 'sheet-scroller');
    this.scroller.tabIndex = 0;
    this.spacer = el('div', 'sheet-spacer');
    this.scroller.appendChild(this.spacer);
    wrap.appendChild(this.scroller);
    this.editor = el('input', 'sheet-cell-editor');
    this.editor.style.display = 'none';
    this.editor.addEventListener('keydown', (e) => this.onEditKey(e));
    this.editor.addEventListener('input', () => { this.formulaInput.value = this.editor.value; });
    wrap.appendChild(this.editor);
    root.appendChild(wrap);

    // Blatt-Reiter und Statuszeile
    const bottom = el('div', 'sheet-bottom');
    this.tabsEl = el('div', 'sheet-tabs');
    this.statusEl = el('div', 'sheet-status');
    this.zoomSel = el('select', 'sheet-select sheet-zoom');
    this.zoomSel.title = 'Zoom (Strg+Mausrad)';
    this.zoomSel.addEventListener('change', () => { this.setZoom(Number(this.zoomSel.value)); this.focusGrid(); });
    bottom.append(this.tabsEl, this.statusEl, this.zoomSel);
    root.appendChild(bottom);

    this.host.appendChild(root);

    this.scroller.addEventListener('scroll', () => this.scheduleRender());
    this.scroller.addEventListener('wheel', (e) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      const cur = this.zoomPct();
      const next = e.deltaY < 0 ? ZOOM_STEPS.find(z => z > cur) : [...ZOOM_STEPS].reverse().find(z => z < cur);
      if (next) this.setZoom(next);
    }, { passive: false });
    this.scroller.addEventListener('mousedown', (e) => this.onMouseDown(e));
    this.scroller.addEventListener('mousemove', (e) => this.onHover(e));
    this.scroller.addEventListener('dblclick', (e) => this.onDblClick(e));
    this.scroller.addEventListener('contextmenu', (e) => this.onContextMenu(e));
    this.scroller.addEventListener('keydown', (e) => this.onKey(e));
    this.onCopy = (e) => this.handleCopy(e, false);
    this.onCut = (e) => this.handleCopy(e, true);
    this.onPaste = (e) => this.handlePaste(e);
    document.addEventListener('copy', this.onCopy);
    document.addEventListener('cut', this.onCut);
    document.addEventListener('paste', this.onPaste);
    this.resizeObs = new ResizeObserver(() => { this.layout(); this.render(); });
    this.resizeObs.observe(wrap);

    this.renderTabs();
    this.layout();
    this.render();
  }

  colorPicker(parent, label, title, onPick) {
    const wrapEl = el('label', 'sheet-color');
    wrapEl.title = title;
    const span = el('span', '', label);
    const input = el('input');
    input.type = 'color';
    input.addEventListener('input', () => { span.style.color = input.value; });
    input.addEventListener('change', () => { onPick(input.value); this.focusGrid(); });
    const clear = el('button', 'sheet-color-clear', '×');
    clear.title = title + ' entfernen';
    clear.addEventListener('click', (e) => { e.preventDefault(); onPick(null); this.focusGrid(); });
    wrapEl.append(span, input);
    parent.append(wrapEl, clear);
    return input;
  }

  destroy() {
    document.removeEventListener('copy', this.onCopy);
    document.removeEventListener('cut', this.onCut);
    document.removeEventListener('paste', this.onPaste);
    this.resizeObs.disconnect();
    this.root.remove();
  }

  focusGrid() {
    this.scroller.focus({ preventScroll: true });
  }

  // ---------- Geometrie ----------

  zoomPct() { return this.sheet.zoom || 100; }
  get z() { return this.zoomPct() / 100; }
  colW(c) { return Math.round((this.sheet.colWidths[c] ?? this.sheet.defColW ?? DEFAULT_COL_WIDTH) * this.z); }
  rowH(r) { return this.sheet.hiddenRows.has(r) ? 0 : Math.round((this.sheet.rowHeights[r] ?? this.sheet.defRowH ?? DEFAULT_ROW_HEIGHT) * this.z); }

  setZoom(pct) {
    this.sheet.zoom = Math.min(400, Math.max(25, pct));
    this.layout();
    this.render();
  }

  fillFontOptions() {
    const fonts = new Set(FONT_CHOICES);
    for (const sh of this.wb.sheets) for (const c of sh.cells.values()) if (c.s?.font) fonts.add(c.s.font);
    this.fontSel.textContent = '';
    for (const f of [...fonts].sort((a, b) => a.localeCompare(b))) {
      const o = el('option', '', f);
      o.value = f;
      o.style.fontFamily = cssFontFamily(f);
      this.fontSel.appendChild(o);
    }
    this.sizeSel.textContent = '';
    for (const sz of SIZE_CHOICES) {
      const o = el('option', '', String(sz));
      o.value = String(sz);
      this.sizeSel.appendChild(o);
    }
  }

  setBorders(mode, line) {
    this.mutate(() => applyBorders(this.sheet, this.limitedSelForStyle(), mode, line));
  }

  /** Auswahl fuer Formatierung; ganze Zeilen/Spalten werden auf den genutzten Bereich begrenzt. */
  limitedSelForStyle() {
    const s = normRange(this.sel);
    if ((s.r2 - s.r1 + 1) * (s.c2 - s.c1 + 1) <= 5000) return s;
    return this.limitedSel();
  }

  layout() {
    const { rows, cols } = usedBounds(this.sheet);
    const needR = Math.max(rows + 100, this.active.r + 50, this.sel.r2 + 50, 200);
    const needC = Math.max(cols + 10, this.active.c + 10, this.sel.c2 + 5, 26);
    this.nRows = needR;
    this.nCols = needC;
    this.colX = new Array(needC + 1);
    this.colX[0] = 0;
    for (let c = 0; c < needC; c++) this.colX[c + 1] = this.colX[c] + this.colW(c);
    this.rowY = new Array(needR + 1);
    this.rowY[0] = 0;
    for (let r = 0; r < needR; r++) this.rowY[r + 1] = this.rowY[r] + this.rowH(r);

    const fr = Math.min(this.sheet.frozen.rows, needR);
    const fc = Math.min(this.sheet.frozen.cols, needC);
    this.fw = this.colX[fc];
    this.fh = this.rowY[fr];
    this.spacer.style.width = (HEAD_W + this.colX[needC]) + 'px';
    this.spacer.style.height = (HEAD_H + this.rowY[needR]) + 'px';

    const W = this.wrap.clientWidth, H = this.wrap.clientHeight;
    const place = (name, left, top, width, height) => {
      const s = this.layers[name].clip.style;
      s.left = left + 'px'; s.top = top + 'px';
      s.width = Math.max(0, width) + 'px'; s.height = Math.max(0, height) + 'px';
    };
    const x0 = HEAD_W + this.fw, y0 = HEAD_H + this.fh;
    place('main', x0, y0, W - x0, H - y0);
    place('top', x0, HEAD_H, W - x0, this.fh);
    place('left', HEAD_W, y0, this.fw, H - y0);
    place('corner', HEAD_W, HEAD_H, this.fw, this.fh);
    place('colHead', x0, 0, W - x0, HEAD_H);
    place('colHeadF', HEAD_W, 0, this.fw, HEAD_H);
    place('rowHead', 0, y0, HEAD_W, H - y0);
    place('rowHeadF', 0, HEAD_H, HEAD_W, this.fh);
  }

  /** Index im Praefix-Array, dessen Abschnitt `pos` enthaelt. */
  static find(arr, pos, n) {
    let lo = 0, hi = n - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (arr[mid] <= pos) lo = mid; else hi = mid - 1;
    }
    return lo;
  }

  /** Bildschirmposition (relativ zum Raster) → Zeile/Spalte. */
  hit(x, y) {
    const sl = this.scroller.scrollLeft, st = this.scroller.scrollTop;
    const fr = this.sheet.frozen.rows, fc = this.sheet.frozen.cols;
    let col = -1, row = -1;
    if (x >= HEAD_W) {
      const ax = x - HEAD_W < this.fw ? x - HEAD_W : x - HEAD_W + sl;
      col = SheetEditor.find(this.colX, ax, this.nCols);
      if (x - HEAD_W >= this.fw && col < fc) col = fc;
    }
    if (y >= HEAD_H) {
      const ay = y - HEAD_H < this.fh ? y - HEAD_H : y - HEAD_H + st;
      row = SheetEditor.find(this.rowY, ay, this.nRows);
      while (row > 0 && this.rowH(row) === 0) row--;
      if (y - HEAD_H >= this.fh && row < fr) row = fr;
    }
    return { row, col };
  }

  /** Bildschirm-Rechteck einer Zelle relativ zum Raster. */
  cellRect(r, c, r2 = r, c2 = c) {
    const sl = this.scroller.scrollLeft, st = this.scroller.scrollTop;
    const fr = this.sheet.frozen.rows, fc = this.sheet.frozen.cols;
    const left = HEAD_W + this.colX[c] - (c >= fc ? sl : 0);
    const top = HEAD_H + this.rowY[r] - (r >= fr ? st : 0);
    return { left, top, width: this.colX[c2 + 1] - this.colX[c], height: this.rowY[r2 + 1] - this.rowY[r] };
  }

  // ---------- Zeichnen ----------

  scheduleRender() {
    if (this.raf) return;
    this.raf = requestAnimationFrame(() => { this.raf = null; this.render(); });
  }

  visibleRange(axis, scrolls) {
    const isCol = axis === 'col';
    const arr = isCol ? this.colX : this.rowY;
    const n = isCol ? this.nCols : this.nRows;
    const frozen = isCol ? this.sheet.frozen.cols : this.sheet.frozen.rows;
    if (!scrolls) return [0, Math.min(frozen, n) - 1];
    const off = isCol ? this.scroller.scrollLeft : this.scroller.scrollTop;
    const size = isCol ? this.wrap.clientWidth - HEAD_W : this.wrap.clientHeight - HEAD_H;
    const start = Math.max(frozen, SheetEditor.find(arr, arr[frozen] + off, n));
    const end = SheetEditor.find(arr, arr[frozen] + off + size, n);
    return [start, Math.min(n - 1, end + 1)];
  }

  render() {
    if (!this.colX) return;
    const sheet = this.sheet;
    const sel = normRange(this.sel);
    const sl = this.scroller.scrollLeft, st = this.scroller.scrollTop;
    const filterRow = sheet.filter ? sheet.filter.row : -1;

    const drawCells = (layer, [ra, rb], [ca, cb], offX, offY) => {
      const inner = this.layers[layer].inner;
      inner.textContent = '';
      if (ra > rb || ca > cb) return;
      const frag = document.createDocumentFragment();
      const drawn = new Set();
      const drawOne = (r, c, r2, c2) => {
        const x = this.colX[c] - offX, y = this.rowY[r] - offY;
        const w = this.colX[c2 + 1] - this.colX[c], h = this.rowY[r2 + 1] - this.rowY[r];
        if (w <= 0 || h <= 0) return;
        const cell = sheet.cells.get(key(r, c));
        const d = el('div', 'sc');
        d.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
        const s = cell?.s || {};
        if (s.fill) d.style.background = s.fill;
        if (cell) {
          const v = this.value(sheet.name, r, c);
          const t = el('span', 'sc-t', formatValue(v, s.numFmt));
          const align = s.align || (typeof v === 'number' ? 'right' : typeof v === 'boolean' || v instanceof FormulaError ? 'center' : 'left');
          t.style.cssText = `font-family:${cssFontFamily(s.font || this.defaultFont.name)};font-size:${fontPx(s.size || this.defaultFont.size, this.z)}px;`
            + `justify-content:${align === 'right' ? 'flex-end' : align === 'center' ? 'center' : 'flex-start'};text-align:${align};`
            + `align-items:${s.valign === 'top' ? 'flex-start' : s.valign === 'middle' ? 'center' : 'flex-end'}`;
          if (s.bold) t.style.fontWeight = '700';
          if (s.italic) t.style.fontStyle = 'italic';
          if (s.color) t.style.color = s.color;
          if (s.wrap) t.classList.add('sc-wrap');
          if (v instanceof FormulaError) t.classList.add('sc-err');
          d.appendChild(t);
        }
        const border = normalizeBorder(s.border);
        if (border) {
          const b = el('span', 'sc-b');
          const side = { t: 'Top', b: 'Bottom', l: 'Left', r: 'Right' };
          for (const k of Object.keys(side)) {
            if (!border[k]) continue;
            const [bw, bs, bc] = cssBorder(border[k]);
            b.style['border' + side[k]] = `${bw}px ${bs} ${bc}`;
          }
          d.appendChild(b);
        }
        if (r === filterRow && c >= sheet.filter.c1 && c <= sheet.filter.c2) {
          const fb = el('span', 'sc-filter' + (sheet.filter.hidden[c]?.length ? ' on' : ''), '▾');
          d.appendChild(fb);
        }
        if (r2 > r || c2 > c) d.classList.add('sc-merged');
        if (r <= sel.r2 && r2 >= sel.r1 && c <= sel.c2 && c2 >= sel.c1) d.classList.add('sc-sel');
        if (this.searchMatch && this.searchMatch.r === r && this.searchMatch.c === c) d.classList.add('sc-found');
        frag.appendChild(d);
      };
      for (const m of sheet.merges) {
        if (m.r2 < ra || m.r1 > rb || m.c2 < ca || m.c1 > cb) continue;
        drawOne(m.r1, m.c1, m.r2, m.c2);
        for (let r = m.r1; r <= m.r2; r++) for (let c = m.c1; c <= m.c2; c++) drawn.add(key(r, c));
      }
      for (let r = ra; r <= rb; r++) {
        if (this.rowH(r) === 0) continue;
        for (let c = ca; c <= cb; c++) {
          if (!drawn.has(key(r, c))) drawOne(r, c, r, c);
        }
      }
      // Rahmen der aktiven Zelle
      const m = mergeAt(sheet, this.active.r, this.active.c);
      const ar = m ? m.r1 : this.active.r, ac = m ? m.c1 : this.active.c;
      if (ar >= ra && ar <= rb && ac >= ca && ac <= cb) {
        const r2 = m ? m.r2 : ar, c2 = m ? m.c2 : ac;
        const box = el('div', 'sc-active');
        box.style.cssText = `left:${this.colX[ac] - offX}px;top:${this.rowY[ar] - offY}px;width:${this.colX[c2 + 1] - this.colX[ac]}px;height:${this.rowY[r2 + 1] - this.rowY[ar]}px`;
        frag.appendChild(box);
      }
      inner.appendChild(frag);
    };

    const rowsS = this.visibleRange('row', true), rowsF = this.visibleRange('row', false);
    const colsS = this.visibleRange('col', true), colsF = this.visibleRange('col', false);
    drawCells('main', rowsS, colsS, this.fw + sl, this.fh + st);
    drawCells('top', rowsF, colsS, this.fw + sl, 0);
    drawCells('left', rowsS, colsF, 0, this.fh + st);
    drawCells('corner', rowsF, colsF, 0, 0);

    const drawColHead = (layer, [ca, cb], offX) => {
      const inner = this.layers[layer].inner;
      inner.textContent = '';
      for (let c = ca; c <= cb; c++) {
        const d = el('div', 'sh sh-col' + (c >= sel.c1 && c <= sel.c2 ? ' sh-sel' : ''), indexToCol(c));
        d.style.cssText = `left:${this.colX[c] - offX}px;width:${this.colW(c)}px;height:${HEAD_H}px;line-height:${HEAD_H}px`;
        inner.appendChild(d);
      }
    };
    const drawRowHead = (layer, [ra, rb], offY) => {
      const inner = this.layers[layer].inner;
      inner.textContent = '';
      for (let r = ra; r <= rb; r++) {
        const h = this.rowH(r);
        if (!h) continue;
        const d = el('div', 'sh sh-row' + (r >= sel.r1 && r <= sel.r2 ? ' sh-sel' : ''), String(r + 1));
        d.style.cssText = `top:${this.rowY[r] - offY}px;height:${h}px;width:${HEAD_W}px;line-height:${h}px`;
        inner.appendChild(d);
      }
    };
    drawColHead('colHead', colsS, this.fw + sl);
    drawColHead('colHeadF', colsF, 0);
    drawRowHead('rowHead', rowsS, this.fh + st);
    drawRowHead('rowHeadF', rowsF, 0);

    if (this.editing) this.positionEditor();
    this.updateBars();
  }

  updateBars() {
    const { r, c } = this.active;
    const sel = normRange(this.sel);
    this.nameBox.value = sel.r1 === sel.r2 && sel.c1 === sel.c2 ? addr(r, c) : addr(sel.r1, sel.c1) + ':' + addr(sel.r2, sel.c2);
    const cell = this.sheet.cells.get(key(r, c));
    if (!this.editing) this.formulaInput.value = inputText(cell);
    const s = cell?.s || {};
    this.boldBtn.classList.toggle('on', !!s.bold);
    this.italicBtn.classList.toggle('on', !!s.italic);
    this.fmtSel.value = fmtKind(s.numFmt) === 'general' && s.numFmt ? 'general' : fmtKind(s.numFmt);
    const font = s.font || this.defaultFont.name;
    if (![...this.fontSel.options].some(o => o.value === font)) this.fillFontOptions();
    this.fontSel.value = font;
    const size = String(s.size || this.defaultFont.size);
    if (![...this.sizeSel.options].some(o => o.value === size)) {
      const o = el('option', '', size);
      o.value = size;
      this.sizeSel.appendChild(o);
    }
    this.sizeSel.value = size;
    const zp = String(this.zoomPct());
    if (![...this.zoomSel.options].some(o => o.value === zp)) {
      this.zoomSel.textContent = '';
      for (const zv of [...new Set([...ZOOM_STEPS, this.zoomPct()])].sort((a, b) => a - b)) {
        const o = el('option', '', zv + ' %');
        o.value = String(zv);
        this.zoomSel.appendChild(o);
      }
    }
    this.zoomSel.value = zp;

    // Statuszeile: Summe, Mittelwert, Anzahl der Auswahl
    let sum = 0, nums = 0, count = 0;
    const cells = (sel.r2 - sel.r1 + 1) * (sel.c2 - sel.c1 + 1);
    if (cells > 1 && cells <= 200000) {
      for (const [k] of this.sheet.cells) {
        const [rr, cc] = k.split(',').map(Number);
        if (rr < sel.r1 || rr > sel.r2 || cc < sel.c1 || cc > sel.c2 || this.sheet.hiddenRows.has(rr)) continue;
        const v = this.value(this.sheet.name, rr, cc);
        if (v === null || v === '') continue;
        count++;
        if (typeof v === 'number') { sum += v; nums++; }
      }
    }
    this.statusEl.textContent = count > 0
      ? `Anzahl: ${count}` + (nums ? `   Summe: ${formatValue(sum)}   Mittelwert: ${formatValue(sum / nums)}` : '')
      : '';
  }

  renderTabs() {
    this.tabsEl.textContent = '';
    this.wb.sheets.forEach((s, i) => {
      const t = el('div', 'sheet-tab' + (i === this.si ? ' active' : ''), s.name);
      t.addEventListener('click', () => this.switchSheet(i));
      t.addEventListener('dblclick', () => this.renameSheetUi(i, t));
      t.addEventListener('contextmenu', (e) => {
        e.preventDefault();
        showMenu([
          { label: 'Umbenennen', action: () => this.renameSheetUi(i, t) },
          { label: 'Loeschen', disabled: this.wb.sheets.length < 2, action: () => this.deleteSheet(i) },
          '-',
          { label: 'Nach links', disabled: i === 0, action: () => this.moveSheet(i, -1) },
          { label: 'Nach rechts', disabled: i === this.wb.sheets.length - 1, action: () => this.moveSheet(i, 1) },
        ], e.clientX, e.clientY);
      });
      this.tabsEl.appendChild(t);
    });
    const add = el('div', 'sheet-tab sheet-tab-add', '+');
    add.title = 'Blatt hinzufuegen';
    add.addEventListener('click', () => this.mutate(() => {
      this.wb.sheets.push(createSheet(uniqueSheetName(this.wb)));
      this.si = this.wb.sheets.length - 1;
    }));
    this.tabsEl.appendChild(add);
  }

  switchSheet(i) {
    this.commitEdit();
    this.si = i;
    this.sel = { r1: 0, c1: 0, r2: 0, c2: 0 };
    this.active = { r: 0, c: 0 };
    this.scroller.scrollTo(0, 0);
    this.renderTabs();
    this.layout();
    this.render();
  }

  renameSheetUi(i, tabEl) {
    const input = el('input', 'sheet-tab-rename');
    input.value = this.wb.sheets[i].name;
    tabEl.textContent = '';
    tabEl.appendChild(input);
    input.focus();
    input.select();
    let done = false;
    const finish = (ok) => {
      if (done) return;
      done = true;
      const name = input.value.trim().replace(/[\\/?*[\]:]/g, '').slice(0, 31);
      const taken = this.wb.sheets.some((s, j) => j !== i && s.name.toLowerCase() === name.toLowerCase());
      if (ok && name && !taken && name !== this.wb.sheets[i].name) this.mutate(() => renameSheet(this.wb, i, name));
      else this.renderTabs();
    };
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') finish(true); if (e.key === 'Escape') finish(false); });
    input.addEventListener('blur', () => finish(true));
  }

  deleteSheet(i) {
    if (!globalThis.confirm?.(`Blatt "${this.wb.sheets[i].name}" loeschen?`)) return;
    this.mutate(() => {
      this.wb.sheets.splice(i, 1);
      this.si = Math.min(this.si, this.wb.sheets.length - 1);
    });
  }

  moveSheet(i, d) {
    this.mutate(() => {
      const [s] = this.wb.sheets.splice(i, 1);
      this.wb.sheets.splice(i + d, 0, s);
      this.si = i + d;
    });
  }

  // ---------- Auswahl ----------

  select(r, c, extend = false) {
    r = Math.max(0, r); c = Math.max(0, c);
    if (extend) {
      this.sel = { r1: this.anchor.r, c1: this.anchor.c, r2: r, c2: c };
    } else {
      this.anchor = { r, c };
      this.active = { r, c };
      this.sel = { r1: r, c1: c, r2: r, c2: c };
    }
    this.expandSelForMerges();
    if (r + 20 > this.nRows || c + 5 > this.nCols) this.layout();
    this.scrollIntoView(extend ? r : this.active.r, extend ? c : this.active.c);
    this.render();
  }

  expandSelForMerges() {
    let s = normRange(this.sel);
    let changed = true;
    while (changed) {
      changed = false;
      for (const m of this.sheet.merges) {
        if (m.r2 < s.r1 || m.r1 > s.r2 || m.c2 < s.c1 || m.c1 > s.c2) continue;
        const n = { r1: Math.min(s.r1, m.r1), r2: Math.max(s.r2, m.r2), c1: Math.min(s.c1, m.c1), c2: Math.max(s.c2, m.c2) };
        if (n.r1 !== s.r1 || n.r2 !== s.r2 || n.c1 !== s.c1 || n.c2 !== s.c2) { s = n; changed = true; }
      }
    }
    this.sel = s;
  }

  scrollIntoView(r, c) {
    const fr = this.sheet.frozen.rows, fc = this.sheet.frozen.cols;
    const W = this.wrap.clientWidth - HEAD_W - this.fw, H = this.wrap.clientHeight - HEAD_H - this.fh;
    if (c >= fc) {
      const x = this.colX[c] - this.fw, w = this.colW(c);
      if (x < this.scroller.scrollLeft) this.scroller.scrollLeft = x;
      else if (x + w > this.scroller.scrollLeft + W) this.scroller.scrollLeft = x + w - W + 16;
    }
    if (r >= fr) {
      const y = this.rowY[r] - this.fh, h = this.rowH(r);
      if (y < this.scroller.scrollTop) this.scroller.scrollTop = y;
      else if (y + h > this.scroller.scrollTop + H) this.scroller.scrollTop = y + h - H + 16;
    }
  }

  move(dr, dc, extend) {
    const base = extend ? { r: this.sel.r2 === this.anchor.r && this.sel.r1 !== this.anchor.r ? this.sel.r1 : this.sel.r2, c: this.sel.c2 === this.anchor.c && this.sel.c1 !== this.anchor.c ? this.sel.c1 : this.sel.c2 } : this.active;
    let r = base.r, c = base.c;
    const m = !extend && mergeAt(this.sheet, r, c);
    if (m) { if (dr > 0) r = m.r2; if (dc > 0) c = m.c2; if (dr < 0) r = m.r1; if (dc < 0) c = m.c1; }
    r += dr; c += dc;
    while (r > 0 && r < this.nRows && this.rowH(r) === 0) r += dr || 1;
    this.select(Math.max(0, r), Math.max(0, c), extend);
  }

  /** Strg+Pfeil: springt an den Rand des Datenblocks. */
  jump(dr, dc, extend) {
    const filled = (r, c) => this.sheet.cells.get(key(r, c))?.v != null || !!this.sheet.cells.get(key(r, c))?.f;
    let { r, c } = this.active;
    const { rows, cols } = usedBounds(this.sheet);
    const maxR = Math.max(rows - 1, 0), maxC = Math.max(cols - 1, 0);
    const inside = (rr, cc) => rr >= 0 && cc >= 0 && rr <= maxR && cc <= maxC;
    if (inside(r + dr, c + dc) && filled(r, c) && filled(r + dr, c + dc)) {
      while (inside(r + dr, c + dc) && filled(r + dr, c + dc)) { r += dr; c += dc; }
    } else {
      r += dr; c += dc;
      while (inside(r, c) && !filled(r, c)) { r += dr; c += dc; }
      if (!inside(r, c)) { r = Math.min(Math.max(r, 0), maxR); c = Math.min(Math.max(c, 0), maxC); }
    }
    this.select(Math.max(0, r), Math.max(0, c), extend);
  }

  // ---------- Bearbeiten ----------

  startEdit(replace, initial, source = 'cell') {
    const { r, c } = this.active;
    const cell = this.sheet.cells.get(key(r, c));
    this.editing = { r, c, mode: replace ? 'enter' : 'edit', source };
    const text = replace ? (initial ?? '') : inputText(cell);
    this.editor.value = text;
    this.formulaInput.value = text;
    this.editor.style.display = 'block';
    this.positionEditor();
    if (source === 'cell') {
      this.editor.focus();
      const len = this.editor.value.length;
      this.editor.setSelectionRange(len, len);
    }
  }

  positionEditor() {
    const { r, c } = this.editing;
    const m = mergeAt(this.sheet, r, c);
    const rect = m ? this.cellRect(m.r1, m.c1, m.r2, m.c2) : this.cellRect(r, c);
    const st = this.sheet.cells.get(key(r, c))?.s || {};
    Object.assign(this.editor.style, {
      left: rect.left + 'px', top: rect.top + 'px',
      minWidth: rect.width + 'px', height: Math.max(rect.height, 20) + 'px',
      fontFamily: cssFontFamily(st.font || this.defaultFont.name),
      fontSize: fontPx(st.size || this.defaultFont.size, this.z) + 'px',
      fontWeight: st.bold ? '700' : '400',
      fontStyle: st.italic ? 'italic' : 'normal',
    });
  }

  commitEdit() {
    if (!this.editing) return false;
    const { r, c } = this.editing;
    const text = this.editing.source === 'bar' ? this.formulaInput.value : this.editor.value;
    this.editing = null;
    this.editor.style.display = 'none';
    const cell = this.sheet.cells.get(key(r, c));
    if (text === inputText(cell)) { this.render(); return true; }
    const p = parseInput(text);
    this.mutate(() => {
      const next = { ...(cell || {}), v: p.f ? null : p.v };
      delete next.f;
      if (p.f) next.f = p.f;
      if (p.numFmt && fmtKind(cell?.s?.numFmt) === 'general') next.s = { ...(cell?.s || {}), numFmt: p.numFmt };
      setCell(this.sheet, r, c, next);
    });
    return true;
  }

  cancelEdit() {
    this.editing = null;
    this.editor.style.display = 'none';
    this.render();
  }

  onEditKey(e) {
    if (!this.editing) {
      if (e.key === 'Enter') { this.startEdit(false, null, 'bar'); this.commitEdit(); }
      return;
    }
    const k = e.key;
    if (k === 'Enter' || k === 'Tab') {
      e.preventDefault();
      this.commitEdit();
      if (k === 'Enter') this.move(e.shiftKey ? -1 : 1, 0);
      else this.move(0, e.shiftKey ? -1 : 1);
      this.focusGrid();
    } else if (k === 'Escape') {
      e.preventDefault();
      this.cancelEdit();
      this.focusGrid();
    } else if (this.editing.mode === 'enter' && this.editing.source === 'cell' && k.startsWith('Arrow') && !this.editor.value.startsWith('=')) {
      e.preventDefault();
      this.commitEdit();
      const d = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[k];
      this.move(d[0], d[1]);
      this.focusGrid();
    }
  }

  // ---------- Tastatur ----------

  onKey(e) {
    if (this.editing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key;
    const arrows = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
    if (arrows[k]) {
      e.preventDefault();
      if (ctrl) this.jump(...arrows[k], e.shiftKey);
      else this.move(...arrows[k], e.shiftKey);
      return;
    }
    // AltGr meldet unter Windows Strg+Alt; das ist eine Zeicheneingabe, kein Kuerzel.
    if (ctrl && !e.altKey) {
      const lk = k.toLowerCase();
      const map = {
        z: () => (e.shiftKey ? this.redo() : this.undo()),
        y: () => this.redo(),
        b: () => this.toggleStyle('bold'),
        i: () => this.toggleStyle('italic'),
        d: () => this.mutate(() => fillDown(this.sheet, this.sel)),
        a: () => { this.anchor = { r: 0, c: 0 }; this.sel = { r1: 0, c1: 0, r2: this.nRows - 1, c2: this.nCols - 1 }; this.render(); },
        f: () => this.openSearch(),
        h: () => this.openSearch(true),
        s: () => this.hooks.onSave?.(),
        home: () => this.select(0, 0),
      };
      if (map[lk]) { e.preventDefault(); e.stopPropagation(); map[lk](); }
      return;
    }
    switch (k) {
      case 'Enter': e.preventDefault(); this.move(e.shiftKey ? -1 : 1, 0); return;
      case 'Tab': e.preventDefault(); this.move(0, e.shiftKey ? -1 : 1); return;
      case 'F2': e.preventDefault(); this.startEdit(false); return;
      case 'Delete': case 'Backspace': e.preventDefault(); this.mutate(() => clearRange(this.sheet, this.sel)); return;
      case 'Home': e.preventDefault(); this.select(this.active.r, 0, e.shiftKey); return;
      case 'PageDown': e.preventDefault(); this.move(20, 0, e.shiftKey); return;
      case 'PageUp': e.preventDefault(); this.move(-20, 0, e.shiftKey); return;
    }
    // Kein preventDefault: Der Browser setzt das Zeichen (auch Tottasten,
    // AltGr-Zeichen und Eingabemethoden) direkt in das fokussierte Eingabefeld.
    if (k.length === 1 || k === 'Dead' || k === 'Process' || k === 'Unidentified') {
      this.startEdit(true, '');
    }
  }

  // ---------- Maus ----------

  localPos(e) {
    const r = this.wrap.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  /** Liefert Spalten-/Zeilengrenze unter dem Mauszeiger fuer Groessenaenderung. */
  resizeTarget(x, y) {
    if (y < HEAD_H && x > HEAD_W) {
      const { col } = this.hit(x + 4, HEAD_H + 1);
      const rect = this.cellRect(0, col);
      if (Math.abs(rect.left + rect.width - x) <= 4) return { axis: 'col', i: col };
      if (col > 0 && Math.abs(rect.left - x) <= 4) return { axis: 'col', i: col - 1 };
    }
    if (x < HEAD_W && y > HEAD_H) {
      const { row } = this.hit(HEAD_W + 1, y);
      const rect = this.cellRect(row, 0);
      if (Math.abs(rect.top + rect.height - y) <= 3) return { axis: 'row', i: row };
    }
    return null;
  }

  onHover(e) {
    if (e.buttons) return;
    const { x, y } = this.localPos(e);
    const t = this.resizeTarget(x, y);
    this.scroller.style.cursor = t ? (t.axis === 'col' ? 'col-resize' : 'row-resize') : (x < HEAD_W || y < HEAD_H ? 'default' : 'cell');
  }

  onMouseDown(e) {
    const { x, y } = this.localPos(e);
    // Klick auf Scrollbalken ignorieren
    if (x > this.scroller.clientWidth || y > this.scroller.clientHeight) return;
    if (this.editing) this.commitEdit();
    this.focusGrid();
    e.preventDefault();
    if (e.button === 2) {
      const { row, col } = this.hit(x, y);
      const s = normRange(this.sel);
      if (row >= 0 && col >= 0 && !(row >= s.r1 && row <= s.r2 && col >= s.c1 && col <= s.c2)) this.select(row, col);
      return;
    }

    const rt = this.resizeTarget(x, y);
    if (rt) { this.startResize(rt, e); return; }

    const { row, col } = this.hit(x, y);
    if (row < 0 && col < 0) {
      this.anchor = { r: 0, c: 0 };
      this.active = { r: 0, c: 0 };
      this.sel = { r1: 0, c1: 0, r2: this.nRows - 1, c2: this.nCols - 1 };
      this.render();
      return;
    }
    if (row < 0) {
      if (!e.shiftKey) { this.anchor = { r: 0, c: col }; this.active = { r: 0, c: col }; }
      this.sel = { r1: 0, c1: this.anchor.c, r2: this.nRows - 1, c2: col };
      this.render();
      this.dragSelect('col');
      return;
    }
    if (col < 0) {
      if (!e.shiftKey) { this.anchor = { r: row, c: 0 }; this.active = { r: row, c: 0 }; }
      this.sel = { r1: this.anchor.r, c1: 0, r2: row, c2: this.nCols - 1 };
      this.render();
      this.dragSelect('row');
      return;
    }
    // Filter-Knopf in der Kopfzeile
    const f = this.sheet.filter;
    if (f && row === f.row && col >= f.c1 && col <= f.c2) {
      const rect = this.cellRect(row, col);
      if (x > rect.left + rect.width - 18) { this.openFilterMenu(col, e.clientX, e.clientY); return; }
    }
    this.select(row, col, e.shiftKey);
    this.dragSelect('cell');
  }

  dragSelect(kind) {
    const onMove = (ev) => {
      const { x, y } = this.localPos(ev);
      const { row, col } = this.hit(Math.max(HEAD_W + 1, x), Math.max(HEAD_H + 1, y));
      if (kind === 'col') this.sel = { r1: 0, c1: this.anchor.c, r2: this.nRows - 1, c2: col };
      else if (kind === 'row') this.sel = { r1: this.anchor.r, c1: 0, r2: row, c2: this.nCols - 1 };
      else { this.sel = { r1: this.anchor.r, c1: this.anchor.c, r2: row, c2: col }; this.expandSelForMerges(); }
      this.scheduleRender();
    };
    const onUp = () => {
      document.removeEventListener('mousemove', onMove);
      document.removeEventListener('mouseup', onUp);
    };
    document.addEventListener('mousemove', onMove);
    document.addEventListener('mouseup', onUp);
  }

  startResize(t, e) {
    const start = t.axis === 'col' ? e.clientX : e.clientY;
    const orig = t.axis === 'col' ? this.colW(t.i) : this.rowH(t.i);
    this.snapshot();
    const onMove = (ev) => {
      const d = (t.axis === 'col' ? ev.clientX : ev.clientY) - start;
      const v = Math.round(Math.max(t.axis === 'col' ? 20 : 12, orig + d) / this.z);
      if (t.axis === 'col') this.sheet.colWidths[t.i] = v; else this.sheet.rowHeights[t.i] = v;
      this.layout();
      this.scheduleRender();
    };
    const onUp = () => {
      document.removeEventListener('mousemove', onMove);
      document.removeEventListener('mouseup', onUp);
      this.hooks.onDirty?.();
    };
    document.addEventListener('mousemove', onMove);
    document.addEventListener('mouseup', onUp);
  }

  onDblClick(e) {
    const { x, y } = this.localPos(e);
    const rt = this.resizeTarget(x, y);
    if (rt?.axis === 'col') { this.autoFitCol(rt.i); return; }
    const { row, col } = this.hit(x, y);
    if (row >= 0 && col >= 0) { this.select(row, col); this.startEdit(false); }
  }

  autoFitCol(c) {
    const meas = el('span', 'sc-measure');
    this.root.appendChild(meas);
    let w = 30;
    for (const [k, cell] of this.sheet.cells) {
      const [r, cc] = k.split(',').map(Number);
      if (cc !== c) continue;
      const s = cell.s || {};
      meas.style.fontFamily = cssFontFamily(s.font || this.defaultFont.name);
      meas.style.fontSize = fontPx(s.size || this.defaultFont.size) + 'px';
      meas.style.fontWeight = s.bold ? '700' : '400';
      meas.textContent = this.display(this.sheet, r, c);
      w = Math.max(w, meas.offsetWidth + 12);
    }
    meas.remove();
    this.mutate(() => { this.sheet.colWidths[c] = Math.min(w, 600); });
  }

  onContextMenu(e) {
    e.preventDefault();
    const s = normRange(this.sel);
    const nr = s.r2 - s.r1 + 1, nc = s.c2 - s.c1 + 1;
    const plural = (n, one, many) => (n === 1 ? one : `${n} ${many}`);
    showMenu([
      { label: 'Ausschneiden', action: () => { this.copyToClip(true); } },
      { label: 'Kopieren', action: () => { this.copyToClip(false); } },
      { label: 'Einfuegen', disabled: !this.clip, action: () => this.pasteInternal() },
      '-',
      { label: `${plural(nr, 'Zeile', 'Zeilen')} oberhalb einfuegen`, action: () => this.insertRows() },
      { label: `${plural(nr, 'Zeile', 'Zeilen')} loeschen`, action: () => this.deleteRows() },
      { label: `${plural(nc, 'Spalte', 'Spalten')} links einfuegen`, action: () => this.insertCols() },
      { label: `${plural(nc, 'Spalte', 'Spalten')} loeschen`, action: () => this.deleteCols() },
      '-',
      { label: 'Inhalte loeschen', action: () => this.mutate(() => clearRange(this.sheet, this.sel)) },
      { label: 'Inhalte und Formate loeschen', action: () => this.mutate(() => clearRange(this.sheet, this.sel, false)) },
      { label: 'Nach unten ausfuellen (Strg+D)', action: () => this.mutate(() => fillDown(this.sheet, this.sel)) },
      '-',
      { label: 'Aufsteigend sortieren', action: () => this.sort(true) },
      { label: 'Absteigend sortieren', action: () => this.sort(false) },
    ], e.clientX, e.clientY);
  }

  // ---------- Zwischenablage ----------

  limitedSel() {
    const s = normRange(this.sel);
    const { rows, cols } = usedBounds(this.sheet);
    return { r1: s.r1, c1: s.c1, r2: Math.min(s.r2, Math.max(rows - 1, s.r1)), c2: Math.min(s.c2, Math.max(cols - 1, s.c1)) };
  }

  copyToClip(cut) {
    const range = this.limitedSel();
    this.clip = copyRange(this.sheet, range);
    this.clip.text = rangeToTsv(this.clip.rows, (i, j) => this.display(this.sheet, range.r1 + i, range.c1 + j));
    if (cut) { this.clip.cut = { si: this.si, range }; }
    try { navigator.clipboard?.writeText(this.clip.text); } catch { /* nur intern */ }
  }

  handleCopy(e, cut) {
    if (document.activeElement !== this.scroller || this.editing) return;
    e.preventDefault();
    this.copyToClip(cut);
    e.clipboardData?.setData('text/plain', this.clip.text);
  }

  handlePaste(e) {
    if (document.activeElement !== this.scroller || this.editing) return;
    e.preventDefault();
    const text = e.clipboardData?.getData('text/plain') ?? '';
    if (this.clip && text.replace(/\r/g, '') === this.clip.text) { this.pasteInternal(); return; }
    if (!text) return;
    const rows = parseTsv(text);
    const { r, c } = this.active;
    this.mutate(() => {
      rows.forEach((row, i) => row.forEach((val, j) => {
        const p = parseInput(val);
        const old = this.sheet.cells.get(key(r + i, c + j));
        const next = { s: old?.s, x: old?.x, v: p.f ? null : p.v };
        if (p.f) next.f = p.f;
        if (p.numFmt) next.s = { ...(old?.s || {}), numFmt: p.numFmt };
        setCell(this.sheet, r + i, c + j, next);
      }));
    });
  }

  pasteInternal() {
    if (!this.clip) return;
    const clip = this.clip;
    const { r, c } = this.active;
    this.mutate(() => {
      if (clip.cut) {
        const src = this.wb.sheets[clip.cut.si];
        if (src) clearRange(src, clip.cut.range, false);
        // Ausgeschnittene Formeln behalten ihre Bezuege
        pasteCells(this.sheet, { ...clip, origin: { row: r, col: c } }, r, c);
        this.clip = null;
      } else {
        pasteCells(this.sheet, clip, r, c);
      }
      this.sel = { r1: r, c1: c, r2: r + clip.rows.length - 1, c2: c + (clip.rows[0]?.length || 1) - 1 };
    });
  }

  // ---------- Formatierung ----------

  forEachSelCell(fn) {
    const full = normRange(this.sel);
    // Ganze Zeilen/Spalten: nur vorhandene Zellen anfassen
    const sparse = (full.r2 - full.r1 + 1) * (full.c2 - full.c1 + 1) > 5000;
    if (sparse) {
      for (const [k, cell] of [...this.sheet.cells]) {
        const [r, c] = k.split(',').map(Number);
        if (r >= full.r1 && r <= full.r2 && c >= full.c1 && c <= full.c2) fn(r, c, cell);
      }
      return;
    }
    for (let r = full.r1; r <= full.r2; r++) {
      for (let c = full.c1; c <= full.c2; c++) fn(r, c, this.sheet.cells.get(key(r, c)));
    }
  }

  setStyle(prop, value) {
    this.mutate(() => this.forEachSelCell((r, c, cell) => {
      const s = { ...(cell?.s || {}) };
      if (value === null || value === undefined || value === false) delete s[prop]; else s[prop] = value;
      setCell(this.sheet, r, c, { ...(cell || { v: null }), s });
    }));
  }

  toggleStyle(prop) {
    const cur = this.sheet.cells.get(key(this.active.r, this.active.c))?.s?.[prop];
    this.setStyle(prop, !cur);
  }

  clearStyle() {
    this.mutate(() => this.forEachSelCell((r, c, cell) => {
      if (cell) setCell(this.sheet, r, c, { ...cell, s: {} });
    }));
  }

  toggleMerge() {
    const s = normRange(this.sel);
    const m = mergeAt(this.sheet, s.r1, s.c1);
    this.mutate(() => {
      if (m && m.r1 === s.r1 && m.c1 === s.c1 && m.r2 === s.r2 && m.c2 === s.c2) unmergeRange(this.sheet, s);
      else {
        const filled = [...this.sheet.cells.keys()].filter(k => {
          const [r, c] = k.split(',').map(Number);
          return r >= s.r1 && r <= s.r2 && c >= s.c1 && c <= s.c2 && !(r === s.r1 && c === s.c1) && this.sheet.cells.get(k).v != null;
        });
        if (filled.length && !globalThis.confirm?.('Beim Verbinden bleibt nur der Inhalt der linken oberen Zelle erhalten. Fortfahren?')) return;
        mergeRange(this.sheet, s);
      }
    });
  }

  setFrozen(rows, cols) {
    this.mutate(() => { this.sheet.frozen = { rows, cols }; });
    this.scroller.scrollTo(0, 0);
  }

  // ---------- Zeilen und Spalten ----------

  insertRows() {
    const s = normRange(this.sel);
    const n = Math.min(s.r2 - s.r1 + 1, 1000);
    this.mutate(() => insertDelete(this.wb, this.si, 'row', s.r1, n));
  }

  deleteRows() {
    const s = normRange(this.sel);
    this.mutate(() => insertDelete(this.wb, this.si, 'row', s.r1, -(s.r2 - s.r1 + 1)));
    this.select(s.r1, this.active.c);
  }

  insertCols() {
    const s = normRange(this.sel);
    const n = Math.min(s.c2 - s.c1 + 1, 200);
    this.mutate(() => insertDelete(this.wb, this.si, 'col', s.c1, n));
  }

  deleteCols() {
    const s = normRange(this.sel);
    this.mutate(() => insertDelete(this.wb, this.si, 'col', s.c1, -(s.c2 - s.c1 + 1)));
    this.select(this.active.r, s.c1);
  }

  // ---------- Sortieren und Filter ----------

  /** Bereich zum Sortieren: Auswahl, sonst der Datenblock ohne Kopfzeile. */
  sortRangeFor() {
    const s = this.limitedSel();
    if (s.r2 > s.r1) return s;
    const { rows, cols } = usedBounds(this.sheet);
    const f = this.sheet.filter;
    const headerRow = f ? f.row : this.sheet.frozen.rows > 0 ? this.sheet.frozen.rows - 1 : this.looksLikeHeader() ? 0 : -1;
    return { r1: headerRow + 1, c1: f ? f.c1 : 0, r2: rows - 1, c2: f ? f.c2 : cols - 1 };
  }

  looksLikeHeader() {
    const { cols } = usedBounds(this.sheet);
    let text = 0, total = 0;
    for (let c = 0; c < cols; c++) {
      const v = this.sheet.cells.get(key(0, c))?.v;
      if (v == null) continue;
      total++;
      if (typeof v === 'string') text++;
    }
    const below = this.sheet.cells.get(key(1, this.active.c))?.v;
    return total > 0 && text === total && typeof below !== 'string';
  }

  sort(asc) {
    const range = this.sortRangeFor();
    if (range.r2 <= range.r1) return;
    const col = this.active.c;
    this.mutate(() => sortRange(this.sheet, range, col, asc, (r, c) => this.value(this.sheet.name, r, c)));
  }

  toggleFilter() {
    this.mutate(() => {
      if (this.sheet.filter) { this.sheet.filter = null; this.sheet.hiddenRows = new Set(); return; }
      const s = this.limitedSel();
      const { cols } = usedBounds(this.sheet);
      const multi = s.c2 > s.c1;
      this.sheet.filter = { row: s.r1, c1: multi ? s.c1 : 0, c2: multi ? s.c2 : Math.max(cols - 1, 0), hidden: {} };
    });
  }

  openFilterMenu(col, x, y) {
    const f = this.sheet.filter;
    const { rows } = usedBounds(this.sheet);
    const values = new Set();
    for (let r = f.row + 1; r < rows; r++) values.add(this.display(this.sheet, r, col));
    const list = [...values].sort((a, b) => a.localeCompare(b, 'de', { numeric: true }));
    const hidden = new Set(f.hidden[col] || []);

    const pop = el('div', 'popup-menu sheet-filter-pop');
    const head = el('div', 'sheet-filter-head');
    const all = el('button', 'sheet-btn', 'Alle');
    const none = el('button', 'sheet-btn', 'Keine');
    head.append(all, none);
    pop.appendChild(head);
    const box = el('div', 'sheet-filter-list');
    const checks = [];
    for (const v of list) {
      const lab = el('label');
      const cb = el('input');
      cb.type = 'checkbox';
      cb.checked = !hidden.has(v);
      checks.push([v, cb]);
      lab.append(cb, document.createTextNode(' ' + (v === '' ? '(Leer)' : v)));
      box.appendChild(lab);
    }
    pop.appendChild(box);
    all.addEventListener('click', () => checks.forEach(([, cb]) => { cb.checked = true; }));
    none.addEventListener('click', () => checks.forEach(([, cb]) => { cb.checked = false; }));
    const actions = el('div', 'sheet-filter-head');
    const ok = el('button', 'sheet-btn primary', 'OK');
    const cancel = el('button', 'sheet-btn', 'Abbrechen');
    actions.append(ok, cancel);
    pop.appendChild(actions);
    pop.style.left = x + 'px';
    pop.style.top = y + 'px';
    document.body.appendChild(pop);
    const close = () => { pop.remove(); document.removeEventListener('mousedown', outside, true); };
    const outside = (ev) => { if (!pop.contains(ev.target)) close(); };
    setTimeout(() => document.addEventListener('mousedown', outside, true));
    cancel.addEventListener('click', close);
    ok.addEventListener('click', () => {
      close();
      this.mutate(() => { f.hidden[col] = checks.filter(([, cb]) => !cb.checked).map(([v]) => v); });
    });
  }

  // ---------- Suchen und Ersetzen ----------

  openSearch(replace = false) {
    this.searchBar.style.display = 'flex';
    (replace ? this.replaceInput : this.findInput).focus();
    this.findInput.select();
  }

  findNext() {
    const q = this.findInput.value.toLowerCase();
    if (!q) return;
    const keys = [...this.sheet.cells.keys()].map(k => k.split(',').map(Number))
      .sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    const after = keys.findIndex(([r, c]) => r > this.active.r || (r === this.active.r && c > this.active.c));
    const order = after < 0 ? keys : [...keys.slice(after), ...keys.slice(0, after)];
    for (const [r, c] of order) {
      if (this.display(this.sheet, r, c).toLowerCase().includes(q)) {
        this.searchMatch = { r, c };
        this.select(r, c);
        this.searchInfo.textContent = addr(r, c);
        return true;
      }
    }
    this.searchMatch = null;
    this.searchInfo.textContent = 'Nicht gefunden';
    this.render();
    return false;
  }

  replaceIn(cell) {
    if (!cell || cell.f || cell.v == null) return null;
    const q = this.findInput.value;
    const re = new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi');
    const text = inputText(cell);
    if (!re.test(text)) return null;
    const p = parseInput(text.replace(re, this.replaceInput.value));
    return { ...cell, v: p.f ? text : p.v };
  }

  replaceOne() {
    const { r, c } = this.active;
    const next = this.replaceIn(this.sheet.cells.get(key(r, c)));
    if (next) this.mutate(() => setCell(this.sheet, r, c, next));
    this.findNext();
  }

  replaceAll() {
    if (!this.findInput.value) return;
    let n = 0;
    this.mutate(() => {
      for (const [k, cell] of [...this.sheet.cells]) {
        const next = this.replaceIn(cell);
        if (next) { const [r, c] = k.split(',').map(Number); setCell(this.sheet, r, c, next); n++; }
      }
    });
    this.searchInfo.textContent = `${n} ersetzt`;
  }
}
