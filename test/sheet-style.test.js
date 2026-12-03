import { describe, it, expect } from 'vitest';
import {
  parseThemeColors, resolveColor, applyTint, borderFromExcel, borderToExcel, normalizeBorder,
  applyBorders, cssBorder, fontPx, cssFontFamily,
} from '../src/logic/sheet-style.js';
import { createSheet, key } from '../src/logic/sheet-model.js';

const THEME_XML = '<a:clrScheme name="Sheets"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>'
  + '<a:dk2><a:srgbClr val="1F1F1F"/></a:dk2><a:lt2><a:srgbClr val="EEEEEE"/></a:lt2><a:accent1><a:srgbClr val="4285F4"/></a:accent1></a:clrScheme>';

describe('Farben', () => {
  it('liest das Farbschema in Excel-Reihenfolge', () => {
    const t = parseThemeColors(THEME_XML);
    expect(t[0]).toBe('FFFFFF');
    expect(t[1]).toBe('000000');
    expect(t[3]).toBe('1F1F1F');
    expect(t[4]).toBe('4285F4');
    expect(t[5]).toBe('ED7D31'); // fehlt im XML → Standard
  });

  it('loest argb, theme, indexed und tint auf', () => {
    const t = parseThemeColors(THEME_XML);
    expect(resolveColor({ argb: 'FFFF0000' }, t)).toBe('#FF0000');
    expect(resolveColor({ theme: 1 }, t)).toBe('#000000');
    expect(resolveColor({ indexed: 2 }, t)).toBe('#FF0000');
    expect(resolveColor(undefined, t)).toBeNull();
    expect(applyTint('000000', 0.5)).toBe('808080');
    expect(applyTint('FFFFFF', -0.5)).toBe('808080');
  });
});

describe('Rahmen', () => {
  it('liest Seiten einzeln und schreibt sie zurueck', () => {
    const b = borderFromExcel({ top: { style: 'thin', color: { argb: 'FF000000' } }, left: { style: 'medium' } });
    expect(Object.keys(b).sort()).toEqual(['l', 't']);
    expect(b.l.style).toBe('medium');
    const x = borderToExcel(b);
    expect(x.top.style).toBe('thin');
    expect(x.right).toBeUndefined();
    expect(borderFromExcel({})).toBeNull();
  });

  it('wandelt den alten Wahrheitswert in vier Seiten um', () => {
    expect(Object.keys(normalizeBorder(true))).toHaveLength(4);
  });

  it('setzt Aussenrahmen nur an den Kanten', () => {
    const s = createSheet('S');
    applyBorders(s, { r1: 0, c1: 0, r2: 2, c2: 2 }, 'outer');
    expect(Object.keys(s.cells.get(key(0, 0)).s.border).sort()).toEqual(['l', 't']);
    expect(s.cells.get(key(1, 1))).toBeUndefined();
    expect(Object.keys(s.cells.get(key(2, 2)).s.border).sort()).toEqual(['b', 'r']);
  });

  it('entfernt Rahmen auch an Nachbarzellen', () => {
    const s = createSheet('S');
    applyBorders(s, { r1: 0, c1: 0, r2: 1, c2: 0 }, 'all');
    applyBorders(s, { r1: 1, c1: 0, r2: 1, c2: 0 }, 'none');
    expect(s.cells.get(key(1, 0))).toBeUndefined();
    expect(s.cells.get(key(0, 0)).s.border.b).toBeUndefined();
    expect(s.cells.get(key(0, 0)).s.border.t).toBeDefined();
  });

  it('uebersetzt Linienarten in CSS', () => {
    expect(cssBorder({ style: 'thin', color: '#000000' })).toEqual([1, 'solid', '#000000']);
    expect(cssBorder({ style: 'mediumDashed' })).toEqual([2, 'dashed', '#000000']);
    expect(cssBorder({ style: 'double' })[1]).toBe('double');
  });
});

describe('Schrift', () => {
  it('rechnet pt mit Zoom in px um', () => {
    expect(fontPx(12)).toBe(16);
    expect(fontPx(11, 1.6)).toBe(23.5);
  });

  it('setzt Ersatzschriften', () => {
    expect(cssFontFamily('Calibri')).toContain('Carlito');
    expect(cssFontFamily('"Google Sans Text"')).toBe('"Google Sans Text", sans-serif');
  });
});
