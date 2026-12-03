import { describe, it, expect } from 'vitest';
import katex from 'katex';

describe('formula-editor', () => {
  it('rendert einfache griechische Buchstaben', () => {
    const result = katex.renderToString('\\alpha + \\beta', { throwOnError: false });
    expect(result).toContain('katex');
    expect(result).toBeTruthy();
  });

  it('rendert Bruch-Struktur', () => {
    const result = katex.renderToString('\\frac{a}{b}', { throwOnError: false });
    expect(result).toContain('frac');
  });

  it('rendert Summenzeichen', () => {
    const result = katex.renderToString('\\sum_{i=0}^{n} x_i', { throwOnError: false });
    expect(result).toBeTruthy();
  });

  it('rendert Matrix', () => {
    const result = katex.renderToString('\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}', { throwOnError: false });
    expect(result).toContain('katex');
  });

  it('behandelt ungueltige Formel ohne Absturz', () => {
    const result = katex.renderToString('\\invalid{', { throwOnError: false });
    expect(result).toBeTruthy();
  });

  it('rendert Integral im Display-Modus', () => {
    const result = katex.renderToString('\\int_0^\\infty e^{-x^2} dx', { displayMode: true, throwOnError: false });
    expect(result).toContain('katex');
  });

  it('rendert Wurzel', () => {
    const result = katex.renderToString('\\sqrt{x^2 + y^2}', { throwOnError: false });
    expect(result).toBeTruthy();
  });

  it('rendert Pfeile', () => {
    const result = katex.renderToString('A \\rightarrow B \\Leftrightarrow C', { throwOnError: false });
    expect(result).toBeTruthy();
  });
});
