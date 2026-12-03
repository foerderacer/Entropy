import { describe, it, expect } from 'vitest';

describe('status-bar Statistik-Berechnung', () => {
  function computeStats(content) {
    const lines = content.split('\n').length;
    const words = content.trim() === '' ? 0 : content.trim().split(/\s+/).length;
    const chars = content.length;
    return { lines, words, chars };
  }

  it('leerer Inhalt: 1 Zeile, 0 Woerter, 0 Zeichen', () => {
    const s = computeStats('');
    expect(s.lines).toBe(1);
    expect(s.words).toBe(0);
    expect(s.chars).toBe(0);
  });

  it('einzeiliger Text', () => {
    const s = computeStats('Hallo Welt');
    expect(s.lines).toBe(1);
    expect(s.words).toBe(2);
    expect(s.chars).toBe(10);
  });

  it('mehrzeiliger Text', () => {
    const s = computeStats('Zeile eins\nZeile zwei\nZeile drei');
    expect(s.lines).toBe(3);
    expect(s.words).toBe(6);
  });

  it('Text mit mehrfachen Leerzeichen', () => {
    const s = computeStats('Eins  Zwei   Drei');
    expect(s.words).toBe(3);
  });

  it('Zeichenanzahl entspricht String-Laenge', () => {
    const text = 'abc\ndef';
    const s = computeStats(text);
    expect(s.chars).toBe(7);
  });

  it('nur Leerzeichen: 0 Woerter', () => {
    const s = computeStats('   ');
    expect(s.words).toBe(0);
  });
});
