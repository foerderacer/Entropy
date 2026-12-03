import { describe, it, expect } from 'vitest';
import { clampZoom, stepZoom, wheelDirection, zoomFontPx, MIN_ZOOM, MAX_ZOOM } from '../src/logic/zoom-model.js';
import { computeStats } from '../src/logic/stats.js';
import { decideExternalChange, canOverwrite } from '../src/logic/external-change.js';

describe('zoom-model', () => {
  it('Grenzen 50 bis 200', () => {
    expect(MIN_ZOOM).toBe(50);
    expect(MAX_ZOOM).toBe(200);
    expect(clampZoom(10)).toBe(50);
    expect(clampZoom(999)).toBe(200);
    expect(clampZoom('abc')).toBe(100);
  });

  it('Schritte von 10', () => {
    expect(stepZoom(100, 1)).toBe(110);
    expect(stepZoom(100, -1)).toBe(90);
    expect(stepZoom(200, 1)).toBe(200);
    expect(stepZoom(50, -1)).toBe(50);
  });

  it('Mausrad nach oben zoomt hinein', () => {
    expect(wheelDirection(-100)).toBe(1);
    expect(wheelDirection(100)).toBe(-1);
  });

  it('Schriftgroesse 100 % = 15 px', () => {
    expect(zoomFontPx(100)).toBeCloseTo(15);
    expect(zoomFontPx(200)).toBeCloseTo(30);
  });
});

describe('stats', () => {
  it('zaehlt Zeilen, Woerter, Zeichen', () => {
    expect(computeStats('')).toEqual({ lines: 1, words: 0, chars: 0 });
    expect(computeStats('a b\nc')).toEqual({ lines: 2, words: 3, chars: 5 });
    expect(computeStats(null).words).toBe(0);
  });
});

describe('external-change', () => {
  it('gleicher Inhalt wird ignoriert', () => {
    expect(decideExternalChange({ known: 'a', disk: 'a', dirty: true })).toBe('ignore');
  });
  it('ohne eigene Aenderungen still neu laden', () => {
    expect(decideExternalChange({ known: 'a', disk: 'b', dirty: false })).toBe('reload');
  });
  it('mit eigenen Aenderungen Konflikt', () => {
    expect(decideExternalChange({ known: 'a', disk: 'b', dirty: true })).toBe('conflict');
  });
  it('Speichern ueberschreibt keine fremde Aenderung', () => {
    expect(canOverwrite({ known: 'a', disk: 'a' })).toBe(true);
    expect(canOverwrite({ known: 'a', disk: 'b' })).toBe(false);
    expect(canOverwrite({ known: null, disk: 'b' })).toBe(true);
  });
});
