import { describe, it, expect } from 'vitest';
import { buildTocHtml, buildPrintDocument } from '../src/modules/export-pdf.js';

describe('buildTocHtml', () => {
  it('gibt leeren String zurueck fuer leere Ueberschriften-Liste', () => {
    expect(buildTocHtml([])).toBe('');
  });

  it('erzeugt einfaches Inhaltsverzeichnis', () => {
    const headings = [
      { level: 1, title: 'Einleitung', line: 0 },
      { level: 2, title: 'Abschnitt 1', line: 5 },
    ];
    const toc = buildTocHtml(headings);
    expect(toc).toContain('Inhaltsverzeichnis');
    expect(toc).toContain('Einleitung');
    expect(toc).toContain('Abschnitt 1');
    expect(toc).toContain('<nav');
    expect(toc).toContain('<ul');
    expect(toc).toContain('<li');
  });

  it('erzeugt Anker-Links fuer jede Ueberschrift', () => {
    const headings = [{ level: 1, title: 'Hallo Welt', line: 0 }];
    const toc = buildTocHtml(headings);
    expect(toc).toContain('href="#hallo-welt"');
  });

  it('einrueckung steigt mit Ebene', () => {
    const headings = [
      { level: 1, title: 'H1', line: 0 },
      { level: 2, title: 'H2', line: 2 },
      { level: 3, title: 'H3', line: 4 },
    ];
    const toc = buildTocHtml(headings);
    expect(toc).toContain('toc-level-1');
    expect(toc).toContain('toc-level-2');
    expect(toc).toContain('toc-level-3');
    // H1 hat padding-left:0em, H2 1.2em, H3 2.4em
    expect(toc).toContain('padding-left:0em');
    expect(toc).toContain('padding-left:1.2em');
    expect(toc).toContain('padding-left:2.4em');
  });

  it('maskiert HTML-Sonderzeichen in Titeln', () => {
    const headings = [{ level: 1, title: '<Titel> & "Test"', line: 0 }];
    const toc = buildTocHtml(headings);
    expect(toc).toContain('&lt;Titel&gt;');
    expect(toc).toContain('&amp;');
    expect(toc).toContain('&quot;Test&quot;');
  });

  it('erzeugt Anker korrekt: Leerzeichen -> Bindestrich, Sonderzeichen entfernt', () => {
    const headings = [{ level: 1, title: 'Abschnitt: Ergebnisse!', line: 0 }];
    const toc = buildTocHtml(headings);
    // Sonderzeichen werden entfernt, Leerzeichen zu Bindestrichen
    expect(toc).toContain('href="#abschnitt-ergebnisse"');
  });
});

describe('buildPrintDocument', () => {
  it('erzeugt vollstaendiges HTML-Dokument', () => {
    const html = buildPrintDocument('Test', 'test.md', '<p>Inhalt</p>', '');
    expect(html).toContain('<!DOCTYPE html>');
    expect(html).toContain('<html');
    expect(html).toContain('<head>');
    expect(html).toContain('<body>');
    expect(html).toContain('Test');
    expect(html).toContain('<p>Inhalt</p>');
  });

  it('enthaelt Kopf- und Fusszeile', () => {
    const html = buildPrintDocument('Mein Dok', 'mein-dok.md', '', '');
    expect(html).toContain('print-header');
    expect(html).toContain('print-footer');
    expect(html).toContain('Mein Dok');
    expect(html).toContain('mein-dok.md');
  });

  it('bettet Inhaltsverzeichnis ein wenn angegeben', () => {
    const toc = '<nav class="toc"><p>TOC</p></nav>';
    const html = buildPrintDocument('Titel', 'titel.md', '<p>Text</p>', toc);
    expect(html).toContain('<nav class="toc">');
    expect(html).toContain('<p>Text</p>');
  });

  it('enthaelt @page CSS fuer Drucklayout', () => {
    const html = buildPrintDocument('T', 't.md', '', '');
    expect(html).toContain('@page');
    expect(html).toContain('size: A4');
  });

  it('maskiert Sonderzeichen in Titel und Dateiname', () => {
    const html = buildPrintDocument('<Test> & "X"', 'a.md', '', '');
    expect(html).toContain('&lt;Test&gt;');
    expect(html).toContain('&amp;');
    // Kein unescaped < oder > im Titel-Bereich
    expect(html).not.toContain('<Test>');
  });

  it('enthaelt KaTeX-CSS', () => {
    const html = buildPrintDocument('T', 't.md', '', '');
    // KaTeX CSS wird eingebettet (enthaelt mindestens .katex)
    expect(html).toContain('.katex');
  });

  it('enthaelt CSS fuer Codeblock-Styling', () => {
    const html = buildPrintDocument('T', 't.md', '', '');
    // pre/code-Styling ist immer vorhanden (nicht aus externem CSS-Import)
    expect(html).toContain('pre {');
    expect(html).toContain('pre code {');
  });
});
