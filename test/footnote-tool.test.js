import { describe, it, expect } from 'vitest';

function buildFootnoteText(author, title, year, url, note) {
  const parts = [];
  if (author) parts.push(author);
  if (title) parts.push(`*${title}*`);
  if (year) parts.push(`(${year})`);
  if (url) parts.push(`[Link](${url})`);
  if (note) parts.push(note);
  return parts.join(', ');
}

function getNextFootnoteNumber(content) {
  const matches = content.match(/\[\^(\d+)\]/g) || [];
  const nums = matches.map(m => parseInt(m.match(/\d+/)[0], 10));
  return nums.length > 0 ? Math.max(...nums) + 1 : 1;
}

describe('footnote-tool', () => {
  it('baut Quellen-Text mit allen Feldern', () => {
    const text = buildFootnoteText('Autor', 'Titel', '2024', 'https://example.com', 'Seite 42');
    expect(text).toBe('Autor, *Titel*, (2024), [Link](https://example.com), Seite 42');
  });

  it('baut Text nur mit Autor und Titel', () => {
    const text = buildFootnoteText('Max', 'Buch', '', '', '');
    expect(text).toBe('Max, *Buch*');
  });

  it('baut Text nur mit URL', () => {
    const text = buildFootnoteText('', '', '', 'https://x.com', '');
    expect(text).toBe('[Link](https://x.com)');
  });

  it('leere Eingabe ergibt leeren String', () => {
    const text = buildFootnoteText('', '', '', '', '');
    expect(text).toBe('');
  });

  it('erkennt naechste Fussnoten-Nummer in leerem Dokument', () => {
    expect(getNextFootnoteNumber('')).toBe(1);
  });

  it('erkennt naechste Nummer nach bestehenden Fussnoten', () => {
    const content = 'Text[^1] und mehr[^2]\n\n[^1]: A\n[^2]: B';
    expect(getNextFootnoteNumber(content)).toBe(3);
  });

  it('erkennt naechste Nummer bei Luecken', () => {
    const content = 'Text[^1] und[^5]\n\n[^1]: A\n[^5]: B';
    expect(getNextFootnoteNumber(content)).toBe(6);
  });

  it('ignoriert nicht-numerische Fussnoten', () => {
    const content = 'Text[^abc]\n\n[^abc]: Notiz';
    expect(getNextFootnoteNumber(content)).toBe(1);
  });
});
