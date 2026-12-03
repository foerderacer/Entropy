import { describe, it, expect } from 'vitest';
import { renderMarkdown } from '../src/modules/renderer.js';

describe('Renderer Stufe 1', () => {
  describe('KaTeX inline', () => {
    it('rendert $E=mc^2$ als KaTeX', () => {
      const html = renderMarkdown('Formel: $E=mc^2$ hier');
      expect(html).toContain('katex');
      expect(html).not.toContain('$E=mc^2$');
    });

    it('ignoriert escaped dollar', () => {
      const html = renderMarkdown('Preis: \\$5 Dollar');
      expect(html).not.toContain('katex');
    });
  });

  describe('KaTeX block', () => {
    it('rendert $$-Block als display math', () => {
      const html = renderMarkdown('$$\nx^2\n$$');
      expect(html).toContain('katex-display');
    });

    it('hat data-line Attribute auf display math', () => {
      const html = renderMarkdown('Text\n\n$$\nx^2\n$$');
      expect(html).toMatch(/data-line-start/);
    });
  });

  describe('Fussnoten', () => {
    it('rendert Fussnotenreferenz und -inhalt', () => {
      const html = renderMarkdown('Text[^1]\n\n[^1]: Fussnote');
      expect(html).toContain('footnote');
    });
  });

  describe('Code-Highlighting', () => {
    it('hebt JavaScript hervor', () => {
      const html = renderMarkdown('```javascript\nconst x = 1;\n```');
      expect(html).toContain('hljs-');
    });

    it('hebt Python hervor', () => {
      const html = renderMarkdown('```python\ndef foo():\n  pass\n```');
      expect(html).toContain('hljs-');
    });

    it('rendert unbekannte Sprachen ohne Fehler', () => {
      const html = renderMarkdown('```unbekannt\nfoo\n```');
      expect(html).toContain('foo');
    });
  });

  describe('Mermaid', () => {
    it('rendert mermaid-Block als div.mermaid', () => {
      const html = renderMarkdown('```mermaid\ngraph LR\nA-->B\n```');
      expect(html).toContain('class="mermaid"');
      expect(html).toContain('graph LR');
    });

    it('hat data-line Attribute auf mermaid div', () => {
      const html = renderMarkdown('```mermaid\ngraph LR\nA-->B\n```');
      expect(html).toMatch(/data-line-start/);
    });
  });

  describe('Tabellen', () => {
    it('rendert GFM-Tabellen', () => {
      const html = renderMarkdown('| A | B |\n|---|---|\n| 1 | 2 |');
      expect(html).toContain('<table');
      expect(html).toContain('<th');
    });
  });
});
