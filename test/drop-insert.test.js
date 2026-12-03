import { describe, it, expect } from 'vitest';
import { dropReference, dropMarkdownLines } from '../src/modules/drag-drop.js';

describe('Datei von aussen ablegen: Einfuegen', () => {
  it('relativer Pfad zur Markdown-Datei', () => {
    expect(dropReference('/home/a/doc/img/bild.png', '/home/a/doc/text.md')).toBe('img/bild.png');
    expect(dropReference('/home/a/andere/x.pdf', '/home/a/doc/text.md')).toBe('../andere/x.pdf');
  });

  it('ohne Speicherort der Markdown-Datei: absoluter Pfad', () => {
    expect(dropReference('/home/a/bild.png', undefined)).toBe('/home/a/bild.png');
  });

  it('Leerzeichen im Pfad werden kodiert', () => {
    expect(dropReference('/home/a/doc/mein bild.png', '/home/a/doc/text.md')).toBe('mein%20bild.png');
  });

  it('Bilder als Bild, andere Dateien als Link', () => {
    const lines = dropMarkdownLines(['/d/a.png', '/d/b.pdf', '/d/c.md'], '/d/text.md');
    expect(lines).toEqual(['![a](a.png)', '[b.pdf](b.pdf)', '[c.md](c.md)']);
  });
});
