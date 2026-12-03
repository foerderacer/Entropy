import { describe, it, expect } from 'vitest';
import { buildImageMarkdown, buildLinkMarkdown } from '../src/modules/insert-helpers.js';

describe('insert-helpers Wizard-Logik', () => {
  describe('buildImageMarkdown', () => {
    it('erzeugt Markdown-Syntax ohne Breite', () => {
      expect(buildImageMarkdown('bild.png', 'Katze', '')).toBe('![Katze](bild.png)');
    });

    it('erzeugt img-Tag mit Breite in Pixel', () => {
      expect(buildImageMarkdown('foto.jpg', 'Hund', '400')).toBe('<img src="foto.jpg" alt="Hund" width="400">');
    });

    it('erzeugt img-Tag mit prozentualer Breite', () => {
      expect(buildImageMarkdown('chart.svg', '', '80%')).toBe('<img src="chart.svg" alt="" width="80%">');
    });

    it('leere URL ergibt leeren String', () => {
      expect(buildImageMarkdown('', 'alt', '')).toBe('');
    });

    it('alt-Text darf leer sein', () => {
      expect(buildImageMarkdown('x.png', '', '')).toBe('![](x.png)');
    });

    it('URL mit Leerzeichen wird unveraendert uebernommen', () => {
      expect(buildImageMarkdown('mein bild.png', 'Test', '')).toBe('![Test](mein bild.png)');
    });
  });

  describe('buildLinkMarkdown', () => {
    it('erzeugt einfachen Markdown-Link', () => {
      expect(buildLinkMarkdown('https://example.com', 'Beispiel', '', false)).toBe('[Beispiel](https://example.com)');
    });

    it('erzeugt Link mit Titel', () => {
      expect(buildLinkMarkdown('https://example.com', 'Beispiel', 'Tooltip', false)).toBe('[Beispiel](https://example.com "Tooltip")');
    });

    it('erzeugt HTML-Link fuer neuen Tab', () => {
      expect(buildLinkMarkdown('https://example.com', 'Beispiel', '', true)).toBe('<a href="https://example.com" target="_blank">Beispiel</a>');
    });

    it('neuer Tab: kein Titel in HTML-Link', () => {
      expect(buildLinkMarkdown('https://x.de', 'X', 'Titel', true)).toBe('<a href="https://x.de" target="_blank">X</a>');
    });

    it('leere URL ergibt leeren String', () => {
      expect(buildLinkMarkdown('', 'Text', '', false)).toBe('');
    });

    it('ohne Text wird URL als Text verwendet', () => {
      expect(buildLinkMarkdown('https://x.de', '', '', false)).toBe('[https://x.de](https://x.de)');
    });

    it('ohne Text und neuer Tab: URL als Inhalt', () => {
      expect(buildLinkMarkdown('https://x.de', '', '', true)).toBe('<a href="https://x.de" target="_blank">https://x.de</a>');
    });
  });
});
