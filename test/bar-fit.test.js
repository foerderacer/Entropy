import { describe, it, expect } from 'vitest';
import { countRows, fitCount } from '../src/logic/bar-fit.js';

describe('bar-fit (Kopfzeile hoechstens zwei Zeilen)', () => {
  it('countRows: alles in einer Zeile', () => {
    expect(countRows([50, 50, 50], 10, 400)).toBe(1);
  });

  it('countRows: bricht um', () => {
    expect(countRows([100, 100, 100], 10, 250)).toBe(2);
    expect(countRows([100, 100, 100], 10, 200)).toBe(3);
  });

  it('countRows: leer', () => {
    expect(countRows([], 10, 200)).toBe(0);
  });

  it('alles passt in zwei Zeilen: nichts wird versteckt', () => {
    expect(fitCount({ widths: [100, 80, 80, 80], gap: 6, maxWidth: 250 })).toBe(4);
  });

  it('zu viel: der Rest kommt hinter den Pfeil', () => {
    const widths = [100, 80, 80, 80, 80, 80];
    const k = fitCount({ widths, gap: 6, maxWidth: 200, moreWidth: 24 });
    expect(k).toBeLessThan(widths.length);
    expect(countRows([...widths.slice(0, k), 24], 6, 200)).toBeLessThanOrEqual(2);
  });

  it('der Pfeil passt immer noch in die zweite Zeile', () => {
    // Zeile 1: 100 + 6 + 80 = 186; Zeile 2: 80 + 6 + 24 = 110
    expect(fitCount({ widths: [100, 80, 80, 80, 80], gap: 6, maxWidth: 190, moreWidth: 24 })).toBe(3);
  });

  it('der erste Eintrag (Titel) bleibt immer', () => {
    expect(fitCount({ widths: [500, 80, 80], gap: 6, maxWidth: 100, moreWidth: 24 })).toBeGreaterThanOrEqual(1);
  });

  it('breiter wird alles wieder sichtbar', () => {
    const widths = [100, 80, 80, 80, 80, 80];
    const narrow = fitCount({ widths, gap: 6, maxWidth: 200 });
    const wide = fitCount({ widths, gap: 6, maxWidth: 800 });
    expect(wide).toBe(widths.length);
    expect(narrow).toBeLessThan(wide);
  });

  it('unbekannte Breite (0): alles bleibt sichtbar', () => {
    expect(fitCount({ widths: [10, 10, 10], maxWidth: 0 })).toBe(3);
  });
});
