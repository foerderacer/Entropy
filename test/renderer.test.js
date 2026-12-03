import { describe, it, expect } from 'vitest';
import { renderMarkdown } from '../src/modules/renderer.js';

describe('renderMarkdown', () => {
  describe('data-line-Attribute', () => {
    it('setzt data-line-start auf Ueberschriften', () => {
      const html = renderMarkdown('# Titel\n\nAbsatz');
      expect(html).toContain('data-line-start="0"');
    });

    it('setzt data-line auf Absaetze', () => {
      const html = renderMarkdown('Zeile eins\n\nZeile drei');
      expect(html).toMatch(/data-line-start="0"/);
      expect(html).toMatch(/data-line-start="2"/);
    });

    it('setzt data-line auf Codeblöcke', () => {
      const html = renderMarkdown('Text\n\n```js\ncode\n```\n\nEnde');
      expect(html).toMatch(/data-line-start="2"/);
    });

    it('setzt data-line auf Tabellen', () => {
      const html = renderMarkdown('| A | B |\n|---|---|\n| 1 | 2 |');
      expect(html).toMatch(/data-line-start="0"/);
    });

    it('setzt data-line auf Listeneintraege', () => {
      const html = renderMarkdown('- Eintrag eins\n- Eintrag zwei');
      expect(html).toMatch(/data-line-start/);
    });

    it('setzt data-line auf Bilder im Absatz', () => {
      const html = renderMarkdown('Text davor\n\n![Bild](bild.png)\n\nText danach');
      expect(html).toMatch(/data-line-start="2"/);
    });

    it('behandelt lange Codeblöcke korrekt', () => {
      const lines = ['Text oben', '', '```', ...Array(20).fill('code-zeile'), '```', '', 'Text unten'];
      const html = renderMarkdown(lines.join('\n'));
      expect(html).toMatch(/data-line-start="2"/);
      const lastParagraph = html.match(/data-line-start="(\d+)"[^>]*>\s*<p/g);
      expect(html).toContain('Text unten');
    });
  });

  describe('Kontrollkaestchen', () => {
    it('rendert offene Checkbox', () => {
      const html = renderMarkdown('- [ ] Aufgabe');
      expect(html).toContain('type="checkbox"');
      expect(html).not.toContain('checked');
      expect(html).toContain('data-checkbox-line="0"');
    });

    it('rendert erledigte Checkbox', () => {
      const html = renderMarkdown('- [x] Erledigt');
      expect(html).toContain('checked');
      expect(html).toContain('data-checkbox-line="0"');
    });

    it('rendert Grossbuchstabe [X]', () => {
      const html = renderMarkdown('- [X] Gross');
      expect(html).toContain('checked');
    });

    it('behandelt verschiedene Aufzaehlungszeichen', () => {
      const md = '- [ ] Minus\n* [ ] Stern\n+ [ ] Plus';
      const html = renderMarkdown(md);
      expect(html).toContain('data-checkbox-line="0"');
      expect(html).toContain('data-checkbox-line="1"');
      expect(html).toContain('data-checkbox-line="2"');
    });

    it('behandelt verschachtelte Kontrollkaestchen', () => {
      const md = '- [ ] Eltern\n  - [ ] Kind\n    - [x] Enkel';
      const html = renderMarkdown(md);
      expect(html).toContain('data-checkbox-line="0"');
      expect(html).toContain('data-checkbox-line="1"');
      expect(html).toContain('data-checkbox-line="2"');
    });

    it('erhalt Einrueckung in verschachtelten Listen', () => {
      const md = '- [ ] Ebene 1\n  - [ ] Ebene 2\n- [x] Ebene 1 erledigt';
      const html = renderMarkdown(md);
      const checkboxes = html.match(/data-checkbox-line="\d+"/g);
      expect(checkboxes.length).toBe(3);
    });

    it('ueberspringt leere Zeilen', () => {
      const md = '- [ ] Eins\n\n- [ ] Drei';
      const html = renderMarkdown(md);
      expect(html).toContain('data-checkbox-line="0"');
      expect(html).toContain('data-checkbox-line="2"');
    });

    it('laesst normale Listeneintraege ohne Checkbox', () => {
      const md = '- Normaler Eintrag\n- [ ] Checkbox';
      const html = renderMarkdown(md);
      const checkboxes = html.match(/type="checkbox"/g);
      expect(checkboxes.length).toBe(1);
    });
  });
});

describe('Ueberschriften-Erkennung via Rendering', () => {
  it('ignoriert Rauten in Codeblöcken (Backticks)', () => {
    const md = '```\n# Kein Titel\n```\n\n# Echter Titel';
    const html = renderMarkdown(md);
    const headings = html.match(/<h1[^>]*>/g);
    expect(headings.length).toBe(1);
  });

  it('ignoriert Rauten in Codeblöcken (Tilden)', () => {
    const md = '~~~\n# Kein Titel\n~~~\n\n## Echt';
    const html = renderMarkdown(md);
    expect(html).not.toMatch(/<h1/);
    expect(html).toMatch(/<h2/);
  });

  it('erkennt #ohne Leerzeichen nicht als Ueberschrift', () => {
    const md = '#Kein Titel\n\n# Titel';
    const html = renderMarkdown(md);
    const headings = html.match(/<h1[^>]*>/g);
    expect(headings.length).toBe(1);
  });
});
