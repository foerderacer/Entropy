import { describe, it, expect, beforeAll } from 'vitest';
import * as formulajs from '@formulajs/formulajs';
import { parse, evaluate, setFunctions, translateFormula, shiftFormula, renameSheetInFormula, FormulaError } from '../src/logic/formula.js';
import {
  colToIndex, indexToCol, parseInput, formatValue, fmtKind, createSheet, insertDelete, key,
  fillDown, copyRange, pasteCells, sortRange, mergeRange, parseTsv, NUM_FORMATS,
} from '../src/logic/sheet-model.js';

beforeAll(() => setFunctions(formulajs));

function ctxFrom(values, sheet = 'S1') {
  return {
    sheet,
    getValue: (s, r, c) => values[s]?.[key(r, c)] ?? null,
    usedRows: () => 10,
  };
}

const calc = (f, values = {}) => evaluate(parse(f), ctxFrom(values));

describe('Adressen', () => {
  it('wandelt Spalten um', () => {
    expect(colToIndex('A')).toBe(0);
    expect(colToIndex('Z')).toBe(25);
    expect(colToIndex('AA')).toBe(26);
    expect(indexToCol(27)).toBe('AB');
    expect(indexToCol(colToIndex('XFD'))).toBe('XFD');
  });
});

describe('Formel-Auswertung', () => {
  const vals = { S1: { [key(0, 0)]: 2, [key(1, 0)]: 3, [key(2, 0)]: 'x' }, 'Mein Blatt': { [key(0, 1)]: 10 } };

  it('rechnet Operatoren mit Vorrang', () => {
    expect(calc('1+2*3^2')).toBe(19);
    expect(calc('-(1+2)*2')).toBe(-6);
    expect(calc('50%*4')).toBe(2);
    expect(calc('"a"&"b"&1')).toBe('ab1');
    expect(calc('2>1')).toBe(true);
  });

  it('liest Bezuege und Bereiche', () => {
    expect(calc('A1*A2', vals)).toBe(6);
    expect(calc('SUM(A1:A3)', vals)).toBe(5);
    expect(calc("'Mein Blatt'!B1+1", vals)).toBe(11);
    expect(calc('SUM(A:A)', vals)).toBe(5);
  });

  it('akzeptiert Semikolon als Trenner und IF/IFERROR', () => {
    expect(calc('IF(A1>1;"gross";"klein")', vals)).toBe('gross');
    expect(calc('IFERROR(1/0,"fehler")')).toBe('fehler');
    expect(calc('ROUND(2.345,2)')).toBe(2.35);
  });

  it('kennt TRUE() und FALSE() als Funktion', () => {
    expect(calc('IF(FALSE(),1,2)')).toBe(2);
    expect(calc('TRUE()')).toBe(true);
  });

  it('liefert #N/A fuer leeren Suchwert und #VALUE! fuer ""+Zahl', () => {
    const v = { S1: { [key(0, 1)]: 'x' } };
    expect(calc('VLOOKUP(A1,B1:C2,2,FALSE())', v).code).toBe('#N/A');
    expect(calc('""+1').code).toBe('#VALUE!');
  });

  it('ersetzt Fehler in Bereichen pro Zelle (IFERROR)', () => {
    const v = { S1: { [key(0, 0)]: 5, [key(1, 0)]: 'x', [key(2, 0)]: 3 } };
    const ctx = ctxFrom(v);
    ctx.getValue = (s, r, c) => (r === 1 ? new FormulaError('#VALUE!') : v.S1[key(r, c)] ?? null);
    expect(evaluate(parse('LARGE(IFERROR(A1:A3,0),2)'), ctx)).toBe(3);
  });

  it('liefert Fehlerwerte', () => {
    expect(calc('1/0').code).toBe('#DIV/0!');
    expect(calc('FOO(1)').code).toBe('#NAME?');
    expect(calc('A3+1', vals)).toBeInstanceOf(FormulaError);
  });
});

describe('Bezuege umschreiben', () => {
  it('verschiebt relative, nicht absolute Bezuege', () => {
    expect(translateFormula('A1+$B$1+B$2+$C3', 2, 1)).toBe('B3+$B$1+C$2+$C5');
    expect(translateFormula('A1', -1, 0)).toBe('#REF!');
  });

  it('passt Bezuege beim Einfuegen und Loeschen an', () => {
    expect(shiftFormula('SUM(A1:A5)', 'S1', 'S1', 'row', 2, 1)).toBe('SUM(A1:A6)');
    expect(shiftFormula('A3', 'S1', 'S1', 'row', 2, -1)).toBe('#REF!');
    expect(shiftFormula('C1', 'S1', 'S1', 'col', 0, 1)).toBe('D1');
    expect(shiftFormula('S2!A3', 'S1', 'S1', 'row', 0, 1)).toBe('S2!A3');
    expect(shiftFormula('S2!A3', 'S1', 'S2', 'row', 0, 1)).toBe('S2!A4');
  });

  it('benennt Blaetter in Formeln um', () => {
    expect(renameSheetInFormula('Alt!A1+1', 'Alt', 'Neu Blatt')).toBe("'Neu Blatt'!A1+1");
  });
});

describe('Eingabe und Anzeige', () => {
  it('erkennt deutsche Zahlen, Prozent, Datum, Formeln', () => {
    expect(parseInput('1,5')).toEqual({ v: 1.5 });
    expect(parseInput('1.234,5')).toEqual({ v: 1234.5 });
    expect(parseInput('12%')).toEqual({ v: 0.12, numFmt: NUM_FORMATS.percent });
    expect(parseInput('=A1+1')).toEqual({ f: 'A1+1' });
    expect(parseInput('31.10.2026').numFmt).toBe(NUM_FORMATS.date);
    expect(parseInput('Hallo')).toEqual({ v: 'Hallo' });
  });

  it('formatiert Werte', () => {
    expect(formatValue(1234.5, NUM_FORMATS.number)).toBe('1.234,50');
    expect(formatValue(0.125, NUM_FORMATS.percent)).toBe('12,50 %');
    expect(formatValue(3, NUM_FORMATS.currency)).toBe('3,00 €');
    expect(formatValue(46326, NUM_FORMATS.date)).toBe('31.10.2026');
    expect(formatValue(0.1 + 0.2)).toBe('0,3');
    expect(fmtKind('m/d/yy')).toBe('date');
  });
});

describe('Blatt-Operationen', () => {
  it('fuegt Zeilen ein und passt Formeln an', () => {
    const wb = { sheets: [createSheet('S1')] };
    const s = wb.sheets[0];
    s.cells.set(key(0, 0), { v: 1 });
    s.cells.set(key(1, 0), { v: 2 });
    s.cells.set(key(2, 0), { f: 'SUM(A1:A2)' });
    insertDelete(wb, 0, 'row', 1, 1);
    expect(s.cells.get(key(2, 0)).v).toBe(2);
    expect(s.cells.get(key(3, 0)).f).toBe('SUM(A1:A3)');
    insertDelete(wb, 0, 'row', 0, -1);
    expect(s.cells.get(key(2, 0)).f).toBe('SUM(#REF!:A2)');
  });

  it('fuellt nach unten aus und fuegt Kopien relativ ein', () => {
    const s = createSheet('S1');
    s.cells.set(key(0, 1), { f: 'A1*2' });
    fillDown(s, { r1: 0, c1: 1, r2: 2, c2: 1 });
    expect(s.cells.get(key(2, 1)).f).toBe('A3*2');
    const clip = copyRange(s, { r1: 0, c1: 1, r2: 0, c2: 1 });
    pasteCells(s, clip, 5, 3);
    expect(s.cells.get(key(5, 3)).f).toBe('C6*2');
  });

  it('sortiert, leere Zellen ans Ende', () => {
    const s = createSheet('S1');
    [3, null, 1, 2].forEach((v, i) => { if (v !== null) s.cells.set(key(i, 0), { v }); });
    sortRange(s, { r1: 0, c1: 0, r2: 3, c2: 0 }, 0, false, (r, c) => s.cells.get(key(r, c))?.v ?? null);
    expect([0, 1, 2, 3].map(r => s.cells.get(key(r, 0))?.v ?? null)).toEqual([3, 2, 1, null]);
  });

  it('nimmt Formeln beim Sortieren mit ihrer Zeile mit', () => {
    const s = createSheet('S1');
    s.cells.set(key(0, 0), { v: 1 });
    s.cells.set(key(0, 1), { f: 'A1*2' });
    s.cells.set(key(1, 0), { v: 5 });
    s.cells.set(key(1, 1), { f: 'A2*2' });
    sortRange(s, { r1: 0, c1: 0, r2: 1, c2: 1 }, 0, false, (r, c) => s.cells.get(key(r, c))?.v ?? null);
    expect(s.cells.get(key(0, 0)).v).toBe(5);
    expect(s.cells.get(key(0, 1)).f).toBe('A1*2');
    expect(s.cells.get(key(1, 1)).f).toBe('A2*2');
  });

  it('verbindet Zellen und behaelt nur oben links', () => {
    const s = createSheet('S1');
    s.cells.set(key(0, 0), { v: 'a' });
    s.cells.set(key(0, 1), { v: 'b' });
    mergeRange(s, { r1: 0, c1: 0, r2: 1, c2: 1 });
    expect(s.merges).toHaveLength(1);
    expect(s.cells.has(key(0, 1))).toBe(false);
  });

  it('liest Tab-getrennten Text', () => {
    expect(parseTsv('a\tb\r\nc\td\n')).toEqual([['a', 'b'], ['c', 'd']]);
  });
});
