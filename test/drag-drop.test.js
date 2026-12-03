import { describe, it, expect } from 'vitest';
import { detectDropType, extractUrlFromDataTransfer } from '../src/modules/drag-drop.js';

describe('drag-drop', () => {
  describe('detectDropType', () => {
    it('erkennt PNG als Bild', () => {
      expect(detectDropType('foto.png')).toBe('image');
    });

    it('erkennt JPG als Bild', () => {
      expect(detectDropType('bild.jpg')).toBe('image');
    });

    it('erkennt JPEG als Bild', () => {
      expect(detectDropType('foto.JPEG')).toBe('image');
    });

    it('erkennt GIF als Bild', () => {
      expect(detectDropType('anim.gif')).toBe('image');
    });

    it('erkennt SVG als Bild', () => {
      expect(detectDropType('icon.svg')).toBe('image');
    });

    it('erkennt WEBP als Bild', () => {
      expect(detectDropType('img.webp')).toBe('image');
    });

    it('erkennt .md als Markdown', () => {
      expect(detectDropType('dokument.md')).toBe('markdown');
    });

    it('erkennt .markdown als Markdown', () => {
      expect(detectDropType('notiz.markdown')).toBe('markdown');
    });

    it('erkennt .xlsx als Excel', () => {
      expect(detectDropType('tabelle.xlsx')).toBe('excel');
    });

    it('erkennt .xls als Excel', () => {
      expect(detectDropType('alt.xls')).toBe('excel');
    });

    it('gibt null fuer unbekannte Endung', () => {
      expect(detectDropType('datei.pdf')).toBe(null);
    });

    it('gibt null fuer leeren String', () => {
      expect(detectDropType('')).toBe(null);
    });

    it('gibt null fuer null', () => {
      expect(detectDropType(null)).toBe(null);
    });
  });

  describe('extractUrlFromDataTransfer', () => {
    it('extrahiert URL aus text/uri-list', () => {
      const dt = { getData: (type) => type === 'text/uri-list' ? 'https://example.com\n' : '' };
      expect(extractUrlFromDataTransfer(dt)).toBe('https://example.com');
    });

    it('ignoriert Kommentarzeilen in uri-list', () => {
      const dt = { getData: (type) => type === 'text/uri-list' ? '# Kommentar\nhttps://real.com' : '' };
      expect(extractUrlFromDataTransfer(dt)).toBe('https://real.com');
    });

    it('extrahiert URL aus text/plain als Fallback', () => {
      const dt = { getData: (type) => type === 'text/uri-list' ? '' : 'https://fallback.de' };
      expect(extractUrlFromDataTransfer(dt)).toBe('https://fallback.de');
    });

    it('ignoriert Nicht-URL in text/plain', () => {
      const dt = { getData: () => 'kein link' };
      expect(extractUrlFromDataTransfer(dt)).toBeNull();
    });

    it('gibt null wenn keine URL gefunden', () => {
      const dt = { getData: () => '' };
      expect(extractUrlFromDataTransfer(dt)).toBeNull();
    });
  });
});
