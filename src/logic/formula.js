// Formel-Engine fuer den Tabellen-Editor: Tokenizer, Parser, Auswertung und
// Verschieben von Bezuegen (Kopieren, Zeilen/Spalten einfuegen oder loeschen).
// Funktionsnamen sind englisch wie in der Datei (SUM, IF, ...). Als
// Argumenttrenner gelten Komma und Semikolon.

import { colToIndex, indexToCol } from './sheet-model.js';

export class FormulaError {
  constructor(code) { this.code = code; }
  toString() { return this.code; }
}

export const ERR = {
  REF: '#REF!', VALUE: '#VALUE!', NAME: '#NAME?', DIV0: '#DIV/0!', NA: '#N/A', NUM: '#NUM!', CIRC: '#ZIRKEL!',
};

const REF_RE = /^(\$?)([A-Za-z]{1,3})(\$?)(\d+)/;
const COLRANGE_RE = /^(\$?)([A-Za-z]{1,3}):(\$?)([A-Za-z]{1,3})(?![A-Za-z0-9(])/;

// ---------- Tokenizer ----------

export function tokenize(src) {
  const tokens = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (c === ' ' || c === '\t' || c === '\n') { i++; continue; }
    if (c === '"') {
      let j = i + 1, s = '';
      while (j < src.length) {
        if (src[j] === '"') {
          if (src[j + 1] === '"') { s += '"'; j += 2; continue; }
          break;
        }
        s += src[j++];
      }
      tokens.push({ t: 'str', v: s, raw: src.slice(i, j + 1) });
      i = j + 1;
      continue;
    }
    if (c === '#') {
      const m = /^#(REF!|VALUE!|NAME\?|DIV\/0!|N\/A|NUM!|NULL!)/.exec(src.slice(i));
      if (m) { tokens.push({ t: 'err', v: m[0], raw: m[0] }); i += m[0].length; continue; }
    }
    // Blattname in Anfuehrungszeichen: 'Mein Blatt'!A1
    if (c === "'") {
      let j = i + 1, s = '';
      while (j < src.length) {
        if (src[j] === "'") {
          if (src[j + 1] === "'") { s += "'"; j += 2; continue; }
          break;
        }
        s += src[j++];
      }
      if (src[j + 1] === '!') {
        tokens.push({ t: 'sheet', v: s, raw: src.slice(i, j + 2) });
        i = j + 2;
        continue;
      }
      throw new FormulaError(ERR.NAME);
    }
    const rest = src.slice(i);
    let m = /^\d+(\.\d+)?([eE][+-]?\d+)?/.exec(rest) || /^\.\d+/.exec(rest);
    if (m) { tokens.push({ t: 'num', v: parseFloat(m[0]), raw: m[0] }); i += m[0].length; continue; }
    m = /^[A-Za-z_][A-Za-z0-9_.]*!/.exec(rest);
    if (m) { tokens.push({ t: 'sheet', v: m[0].slice(0, -1), raw: m[0] }); i += m[0].length; continue; }
    m = COLRANGE_RE.exec(rest);
    if (m) { tokens.push({ t: 'colrange', raw: m[0], a: { absC: !!m[1], col: colToIndex(m[2]) }, b: { absC: !!m[3], col: colToIndex(m[4]) } }); i += m[0].length; continue; }
    m = REF_RE.exec(rest);
    if (m && !/^[A-Za-z0-9_(]/.test(rest.slice(m[0].length))) {
      tokens.push({ t: 'ref', raw: m[0], absC: !!m[1], col: colToIndex(m[2]), absR: !!m[3], row: parseInt(m[4], 10) - 1 });
      i += m[0].length;
      continue;
    }
    m = /^[A-Za-z_][A-Za-z0-9_.]*/.exec(rest);
    if (m) {
      const up = m[0].toUpperCase();
      // TRUE() und FALSE() sind auch als Funktion erlaubt
      const isCall = /^\s*\(/.test(rest.slice(m[0].length));
      if ((up === 'TRUE' || up === 'FALSE') && !isCall) tokens.push({ t: 'bool', v: up === 'TRUE', raw: m[0] });
      else tokens.push({ t: 'name', v: up, raw: m[0] });
      i += m[0].length;
      continue;
    }
    m = /^(<>|<=|>=|[-+*/^&=<>%():,;])/.exec(rest);
    if (m) { tokens.push({ t: 'op', v: m[0] === ';' ? ',' : m[0], raw: m[0] }); i += m[0].length; continue; }
    throw new FormulaError(ERR.NAME);
  }
  return tokens;
}

// ---------- Parser ----------

export function parse(src) {
  const tokens = tokenize(src);
  let p = 0;
  const peek = () => tokens[p];
  const isOp = (v) => tokens[p] && tokens[p].t === 'op' && tokens[p].v === v;
  const expectOp = (v) => { if (!isOp(v)) throw new FormulaError(ERR.NAME); p++; };

  function comparison() {
    let left = concat();
    while (peek() && peek().t === 'op' && ['=', '<>', '<', '>', '<=', '>='].includes(peek().v)) {
      const op = tokens[p++].v;
      left = { type: 'bin', op, left, right: concat() };
    }
    return left;
  }
  function concat() {
    let left = additive();
    while (isOp('&')) { p++; left = { type: 'bin', op: '&', left, right: additive() }; }
    return left;
  }
  function additive() {
    let left = mult();
    while (isOp('+') || isOp('-')) { const op = tokens[p++].v; left = { type: 'bin', op, left, right: mult() }; }
    return left;
  }
  function mult() {
    let left = power();
    while (isOp('*') || isOp('/')) { const op = tokens[p++].v; left = { type: 'bin', op, left, right: power() }; }
    return left;
  }
  function power() {
    let left = unary();
    while (isOp('^')) { p++; left = { type: 'bin', op: '^', left, right: unary() }; }
    return left;
  }
  function unary() {
    if (isOp('-')) { p++; return { type: 'neg', arg: unary() }; }
    if (isOp('+')) { p++; return unary(); }
    let node = primary();
    while (isOp('%')) { p++; node = { type: 'pct', arg: node }; }
    return node;
  }
  function refNode(tok, sheet) {
    if (isOp(':') && tokens[p + 1] && tokens[p + 1].t === 'ref') {
      p++;
      const b = tokens[p++];
      return { type: 'range', sheet, a: tok, b };
    }
    return { type: 'ref', sheet, ref: tok };
  }
  function primary() {
    const tok = tokens[p];
    if (!tok) throw new FormulaError(ERR.NAME);
    switch (tok.t) {
      case 'num': p++; return { type: 'num', v: tok.v };
      case 'str': p++; return { type: 'str', v: tok.v };
      case 'bool': p++; return { type: 'bool', v: tok.v };
      case 'err': p++; return { type: 'err', v: tok.v };
      case 'sheet': {
        p++;
        const next = tokens[p++];
        if (!next) throw new FormulaError(ERR.REF);
        if (next.t === 'ref') return refNode(next, tok.v);
        if (next.t === 'colrange') return { type: 'colrange', sheet: tok.v, a: next.a, b: next.b };
        throw new FormulaError(ERR.REF);
      }
      case 'ref': p++; return refNode(tok, null);
      case 'colrange': p++; return { type: 'colrange', sheet: null, a: tok.a, b: tok.b };
      case 'name': {
        p++;
        if (!isOp('(')) throw new FormulaError(ERR.NAME);
        p++;
        const args = [];
        if (!isOp(')')) {
          for (;;) {
            if (isOp(',') || isOp(')')) args.push({ type: 'empty' });
            else args.push(comparison());
            if (isOp(',')) { p++; continue; }
            break;
          }
        }
        expectOp(')');
        return { type: 'call', name: tok.v, args };
      }
      case 'op':
        if (tok.v === '(') { p++; const e = comparison(); expectOp(')'); return e; }
        break;
    }
    throw new FormulaError(ERR.NAME);
  }

  const ast = comparison();
  if (p !== tokens.length) throw new FormulaError(ERR.NAME);
  return ast;
}

// ---------- Auswertung ----------

let fnTable = null;

/** Setzt die Funktionstabelle (z. B. das Modul @formulajs/formulajs). */
export function setFunctions(table) { fnTable = table; }

function lookupFn(name) {
  if (!fnTable) return null;
  let f = fnTable;
  for (const part of name.split('.')) {
    f = f?.[part];
    if (f === undefined) return null;
  }
  if (typeof f === 'function') return f;
  return null;
}

const isErr = (v) => v instanceof FormulaError || v instanceof Error;

function toNum(v) {
  if (isErr(v)) throw v;
  if (Array.isArray(v)) return toNum(v[0]?.[0]);
  if (v === null || v === undefined) return 0;
  if (v === '') throw new FormulaError(ERR.VALUE); // wie Excel: ="" + 1 ergibt #VALUE!
  if (typeof v === 'boolean') return v ? 1 : 0;
  if (typeof v === 'number') return v;
  const n = Number(String(v).replace(',', '.'));
  if (Number.isNaN(n)) throw new FormulaError(ERR.VALUE);
  return n;
}

function scalar(v) {
  if (Array.isArray(v)) return v[0]?.[0] ?? null;
  return v;
}

function compare(a, b) {
  a = scalar(a) ?? ''; b = scalar(b) ?? '';
  if (typeof a === 'string' && typeof b === 'string') return a.toLowerCase().localeCompare(b.toLowerCase());
  if (typeof a === 'number' && typeof b === 'number') return a - b;
  if (typeof a === 'boolean' && typeof b === 'boolean') return Number(a) - Number(b);
  // Excel-Reihenfolge: Zahl < Text < Wahrheitswert
  const rank = (x) => (typeof x === 'number' ? 0 : typeof x === 'string' ? 1 : 2);
  return rank(a) - rank(b);
}

/**
 * Wertet einen Formel-AST aus.
 * ctx: { sheet, getValue(sheet, row, col), usedRows(sheet) }
 */
export function evaluate(ast, ctx) {
  try {
    return evalNode(ast, ctx);
  } catch (e) {
    if (e instanceof FormulaError) return e;
    return new FormulaError(ERR.VALUE);
  }
}

function evalNode(n, ctx) {
  switch (n.type) {
    case 'num': case 'str': case 'bool': return n.v;
    case 'err': return new FormulaError(n.v);
    case 'empty': return null;
    case 'ref': {
      const v = ctx.getValue(n.sheet ?? ctx.sheet, n.ref.row, n.ref.col);
      return v === undefined ? null : v;
    }
    case 'range': return rangeValues(ctx, n.sheet ?? ctx.sheet, n.a.row, n.a.col, n.b.row, n.b.col);
    case 'colrange': {
      const sheet = n.sheet ?? ctx.sheet;
      const rows = Math.max(1, ctx.usedRows ? ctx.usedRows(sheet) : 1);
      return rangeValues(ctx, sheet, 0, n.a.col, rows - 1, n.b.col);
    }
    case 'neg': return -toNum(evalNode(n.arg, ctx));
    case 'pct': return toNum(evalNode(n.arg, ctx)) / 100;
    case 'bin': {
      const l = evalNode(n.left, ctx);
      const r = evalNode(n.right, ctx);
      if (isErr(scalar(l))) return scalar(l);
      if (isErr(scalar(r))) return scalar(r);
      switch (n.op) {
        case '+': return toNum(l) + toNum(r);
        case '-': return toNum(l) - toNum(r);
        case '*': return toNum(l) * toNum(r);
        case '/': { const d = toNum(r); if (d === 0) return new FormulaError(ERR.DIV0); return toNum(l) / d; }
        case '^': return Math.pow(toNum(l), toNum(r));
        case '&': return String(scalar(l) ?? '') + String(scalar(r) ?? '');
        case '=': return compare(l, r) === 0;
        case '<>': return compare(l, r) !== 0;
        case '<': return compare(l, r) < 0;
        case '>': return compare(l, r) > 0;
        case '<=': return compare(l, r) <= 0;
        case '>=': return compare(l, r) >= 0;
      }
      return new FormulaError(ERR.VALUE);
    }
    case 'call': {
      // IF und IFERROR werten nur den benoetigten Zweig aus.
      if (n.name === 'IF') {
        const cond = scalar(evalNode(n.args[0] ?? { type: 'empty' }, ctx));
        if (isErr(cond)) return cond;
        const branch = toBool(cond) ? n.args[1] : n.args[2];
        if (!branch) return toBool(cond) ? true : false;
        return evalNode(branch, ctx);
      }
      if (n.name === 'TRUE' || n.name === 'FALSE') return n.name === 'TRUE';
      if (n.name === 'IFERROR' || n.name === 'IFNA') {
        const v = evalNode(n.args[0], ctx);
        const hit = (x) => (n.name === 'IFNA' ? isErr(x) && (x.code || x.message) === ERR.NA : isErr(x));
        if (Array.isArray(v)) {
          // Bereich: Fehler werden pro Zelle ersetzt
          let fallback;
          return v.map(row => row.map(x => {
            if (!hit(x)) return x;
            if (fallback === undefined) fallback = scalar(evalNode(n.args[1] ?? { type: 'empty' }, ctx));
            return fallback;
          }));
        }
        return hit(v) ? evalNode(n.args[1] ?? { type: 'empty' }, ctx) : v;
      }
      const fn = lookupFn(n.name);
      if (!fn) return new FormulaError(ERR.NAME);
      const args = n.args.map(a => evalNode(a, ctx));
      // Leerer Suchwert findet nichts (wie Excel/LibreOffice), statt leere Zeilen zu treffen
      if (['VLOOKUP', 'HLOOKUP', 'MATCH', 'XLOOKUP'].includes(n.name)) {
        const needle = scalar(args[0]);
        if (needle === null || needle === undefined) return new FormulaError(ERR.NA);
      }
      const res = fn(...args.map(toLibArg));
      return fromLib(res);
    }
  }
  return new FormulaError(ERR.VALUE);
}

function toBool(v) {
  if (typeof v === 'string') {
    const up = v.toUpperCase();
    if (up === 'TRUE') return true;
    if (up === 'FALSE') return false;
    throw new FormulaError(ERR.VALUE);
  }
  return !!v;
}

function toLibArg(a) {
  if (a instanceof FormulaError) return toLibError(a);
  if (Array.isArray(a)) return a.map(toLibArg);
  return a;
}

function toLibError(e) {
  const err = new Error(e.code);
  err.message = e.code;
  return err;
}

function fromLib(res) {
  if (res instanceof Error) return new FormulaError(Object.values(ERR).includes(res.message) ? res.message : ERR.VALUE);
  if (res instanceof Date) return dateToSerial(res);
  if (typeof res === 'number' && !Number.isFinite(res)) return new FormulaError(ERR.NUM);
  return res === undefined ? null : res;
}

export function dateToSerial(d) {
  const utc = Date.UTC(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds());
  return utc / 86400000 + 25569;
}

function rangeValues(ctx, sheet, r1, c1, r2, c2) {
  const [ra, rb] = r1 <= r2 ? [r1, r2] : [r2, r1];
  const [ca, cb] = c1 <= c2 ? [c1, c2] : [c2, c1];
  const out = [];
  for (let r = ra; r <= rb; r++) {
    const row = [];
    for (let c = ca; c <= cb; c++) {
      const v = ctx.getValue(sheet, r, c);
      row.push(v === undefined ? null : v);
    }
    out.push(row);
  }
  return out;
}

// ---------- Bezuege umschreiben ----------

function refText(absC, col, absR, row) {
  return (absC ? '$' : '') + indexToCol(col) + (absR ? '$' : '') + (row + 1);
}

/**
 * Schreibt alle Zellbezuege einer Formel um. map(ref, sheetName) liefert
 * { row, col } oder null (=> #REF!). sheetName ist null fuer Bezuege ohne Blatt.
 */
function rewrite(formula, map) {
  let tokens;
  try { tokens = tokenize(formula); } catch { return formula; }
  let out = '';
  let pendingSheet = null;
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (tok.t === 'sheet') { pendingSheet = tok.v; out += tok.raw; continue; }
    if (tok.t === 'ref') {
      const m = map({ row: tok.row, col: tok.col, absR: tok.absR, absC: tok.absC }, pendingSheet);
      out += m ? refText(tok.absC, m.col, tok.absR, m.row) : ERR.REF;
      // Bereichsende gehoert zum selben Blatt
      if (!(tokens[i + 1]?.t === 'op' && tokens[i + 1].v === ':')) pendingSheet = null;
      continue;
    }
    if (tok.t === 'colrange') {
      const a = map({ row: 0, col: tok.a.col, absR: true, absC: tok.a.absC, colOnly: true }, pendingSheet);
      const b = map({ row: 0, col: tok.b.col, absR: true, absC: tok.b.absC, colOnly: true }, pendingSheet);
      out += a && b ? (tok.a.absC ? '$' : '') + indexToCol(a.col) + ':' + (tok.b.absC ? '$' : '') + indexToCol(b.col) : ERR.REF;
      pendingSheet = null;
      continue;
    }
    if (!(tok.t === 'op' && tok.v === ':')) pendingSheet = null;
    out += tok.t === 'op' ? tok.raw : tok.raw;
  }
  return out;
}

/** Verschiebt relative Bezuege um dr Zeilen und dc Spalten (Kopieren/Ausfuellen). */
export function translateFormula(formula, dr, dc) {
  return rewrite(formula, (ref) => {
    const row = ref.absR || ref.colOnly ? ref.row : ref.row + dr;
    const col = ref.absC ? ref.col : ref.col + dc;
    if (row < 0 || col < 0) return null;
    return { row, col };
  });
}

/**
 * Passt Bezuege an, wenn im Blatt `sheet` Zeilen oder Spalten eingefuegt
 * (count > 0) oder geloescht (count < 0) werden. formulaSheet ist das Blatt,
 * in dem die Formel steht.
 */
export function shiftFormula(formula, formulaSheet, sheet, axis, at, count) {
  return rewrite(formula, (ref, refSheet) => {
    if ((refSheet ?? formulaSheet) !== sheet) return { row: ref.row, col: ref.col };
    if (axis === 'row' && ref.colOnly) return { row: ref.row, col: ref.col };
    const key = axis === 'row' ? 'row' : 'col';
    const v = ref[key];
    let nv = v;
    if (count > 0) { if (v >= at) nv = v + count; }
    else {
      const del = -count;
      if (v >= at && v < at + del) return null;
      if (v >= at + del) nv = v - del;
    }
    return { ...{ row: ref.row, col: ref.col }, [key]: nv };
  });
}

/** Benennt einen Blattnamen in allen Bezuegen um. */
export function renameSheetInFormula(formula, oldName, newName) {
  let tokens;
  try { tokens = tokenize(formula); } catch { return formula; }
  return tokens.map(t => (t.t === 'sheet' && t.v === oldName ? quoteSheet(newName) + '!' : t.raw)).join('');
}

export function quoteSheet(name) {
  return /^[A-Za-z_][A-Za-z0-9_.]*$/.test(name) ? name : "'" + name.replace(/'/g, "''") + "'";
}
