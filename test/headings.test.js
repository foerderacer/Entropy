import { describe, it, expect } from 'vitest';
import { extractHeadings } from '../src/logic/headings.js';

describe('extractHeadings', () => {
  it('extrahiert einfache Ueberschriften', () => {
    const h = extractHeadings('# Eins\n## Zwei\n### Drei');
    expect(h).toEqual([
      { level: 1, title: 'Eins', line: 0 },
      { level: 2, title: 'Zwei', line: 1 },
      { level: 3, title: 'Drei', line: 2 },
    ]);
  });

  it('ignoriert Rauten in Codebloecken (backticks)', () => {
    const h = extractHeadings('```\n# Kein Heading\n```\n# Echt');
    expect(h).toEqual([{ level: 1, title: 'Echt', line: 3 }]);
  });

  it('ignoriert Rauten in Codebloecken (tildes)', () => {
    const h = extractHeadings('~~~\n## Nein\n~~~\n## Ja');
    expect(h).toEqual([{ level: 2, title: 'Ja', line: 3 }]);
  });

  it('#ohneLeerschritt ist keine Ueberschrift', () => {
    const h = extractHeadings('#keine\n# Richtig');
    expect(h).toEqual([{ level: 1, title: 'Richtig', line: 1 }]);
  });

  it('schneidet Schluss-Rauten ab', () => {
    const h = extractHeadings('## Titel ##');
    expect(h).toEqual([{ level: 2, title: 'Titel', line: 0 }]);
  });

  it('erkennt alle Ebenen 1-6', () => {
    const src = '# A\n## B\n### C\n#### D\n##### E\n###### F';
    const h = extractHeadings(src);
    expect(h.map(x => x.level)).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it('gibt leeres Array fuer leeren Inhalt', () => {
    expect(extractHeadings('')).toEqual([]);
  });

  it('gibt leeres Array wenn keine Ueberschriften', () => {
    expect(extractHeadings('Normaler Text\n\nAbsatz')).toEqual([]);
  });
});
