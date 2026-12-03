import { describe, it, expect } from 'vitest';
import { scopeCss, buildInPageCss } from '../src/modules/export-pdf.js';

describe('scopeCss', () => {
  it('setzt das Praefix vor jeden Selektor', () => {
    const out = scopeCss('h1, h2 { color: red; }\np { margin: 0; }', '#root');
    expect(out).toContain('#root h1, #root h2 {');
    expect(out).toContain('#root p {');
  });

  it('entfernt Kommentare', () => {
    const out = scopeCss('/* Titel */\nh1 { a: b; }', '#r');
    expect(out).not.toContain('Titel');
    expect(out).toContain('#r h1 {');
  });

  it('Universalselektoren bekommen das Praefix ebenfalls', () => {
    const out = scopeCss('*, *::before, *::after { box-sizing: border-box; }', '#r');
    expect(out).toContain('#r *, #r *::before, #r *::after {');
  });

  it('Deklarationen bleiben unveraendert', () => {
    const out = scopeCss('pre { padding: 10px 14px; white-space: pre-wrap; }', '#r');
    expect(out).toContain('padding: 10px 14px; white-space: pre-wrap;');
  });
});

describe('buildInPageCss (Drucken im selben Fenster)', () => {
  const css = buildInPageCss();

  it('Druckbereich ist auf dem Bildschirm unsichtbar', () => {
    expect(css).toContain('#print-root { display: none; }');
  });

  it('beim Drucken wird die Oberflaeche ausgeblendet und der Druckbereich gezeigt', () => {
    expect(css).toContain('@media print');
    expect(css).toContain('body > *:not(#print-root) { display: none !important; }');
    expect(css).toContain('#print-root { display: block !important;');
  });

  it('die Seite waechst beim Drucken (kein festes Fenster)', () => {
    expect(css).toContain('overflow: visible !important');
    expect(css).toContain('height: auto !important');
  });

  it('Gestaltung wirkt nur im Druckbereich, nie auf die Oberflaeche', () => {
    expect(css).toContain('#print-root pre {');
    expect(css).toContain('#print-root h1, #print-root h2');
    // keine ungeschuetzte Regel fuer h1 oder pre ausserhalb von #print-root
    expect(css).not.toMatch(/(^|\n)\s*h1[ ,{]/);
    expect(css).not.toMatch(/(^|\n)pre \{/);
  });

  it('Seitenformat A4', () => {
    expect(css).toContain('@page { size: A4; margin: 0; }');
  });
});
