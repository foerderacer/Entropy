import { describe, it, expect } from 'vitest';
import { recallZoom, rememberZoom } from '../src/logic/zoom-store.js';

describe('zoom-store (Zoom pro Datei)', () => {
  it('unbekannte Datei und Datei ohne Pfad: 100 %', () => {
    expect(recallZoom({}, '/a/b.md')).toBe(100);
    expect(recallZoom({ '/a/b.md': 130 }, null)).toBe(100);
    expect(recallZoom(undefined, '/a/b.md')).toBe(100);
  });

  it('merkt den Zoom je Pfad', () => {
    let m = rememberZoom({}, '/a/b.md', 130);
    m = rememberZoom(m, '/a/c.md', 70);
    expect(recallZoom(m, '/a/b.md')).toBe(130);
    expect(recallZoom(m, '/a/c.md')).toBe(70);
  });

  it('100 % loescht den Wert', () => {
    let m = rememberZoom({}, '/a/b.md', 130);
    m = rememberZoom(m, '/a/b.md', 100);
    expect(m).toEqual({});
  });

  it('ohne Pfad wird nichts gemerkt', () => {
    expect(rememberZoom({ x: 120 }, null, 150)).toEqual({ x: 120 });
  });

  it('Werte werden auf 50 bis 200 begrenzt', () => {
    expect(recallZoom(rememberZoom({}, '/p', 400), '/p')).toBe(200);
    expect(recallZoom(rememberZoom({}, '/p', 10), '/p')).toBe(50);
  });

  it('veraendert die Eingabe nicht', () => {
    const m = { '/a': 120 };
    rememberZoom(m, '/b', 80);
    expect(m).toEqual({ '/a': 120 });
  });

  it('begrenzt die Liste, die aeltesten fallen heraus', () => {
    let m = {};
    for (let i = 0; i < 5; i++) m = rememberZoom(m, `/f${i}`, 120, 3);
    expect(Object.keys(m)).toEqual(['/f2', '/f3', '/f4']);
  });

  it('erneutes Setzen schiebt den Eintrag ans Ende', () => {
    let m = rememberZoom({}, '/a', 120, 3);
    m = rememberZoom(m, '/b', 120, 3);
    m = rememberZoom(m, '/a', 140, 3);
    expect(Object.keys(m)).toEqual(['/b', '/a']);
  });
});
