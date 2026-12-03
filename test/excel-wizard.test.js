import { describe, it, expect, vi, beforeEach } from 'vitest';
import {
  colLetterToIndex,
  colIndexToLetter,
  parseRangeString,
  sliceSheetData,
  generateMarkdownTable,
  hashRows,
  generateUuid,
  sidecarPath,
  usedRange,
  rangeToString,
  rangeCellCount,
  IMPORT_MAX_CELLS,
} from '../src/modules/excel-wizard.js';

describe('colLetterToIndex', () => {
  it('A → 0', () => expect(colLetterToIndex('A')).toBe(0));
  it('B → 1', () => expect(colLetterToIndex('B')).toBe(1));
  it('Z → 25', () => expect(colLetterToIndex('Z')).toBe(25));
  it('AA → 26', () => expect(colLetterToIndex('AA')).toBe(26));
  it('AZ → 51', () => expect(colLetterToIndex('AZ')).toBe(51));
  it('kleinbuchstaben werden normiert', () => expect(colLetterToIndex('d')).toBe(3));
});

describe('colIndexToLetter', () => {
  it('0 → A', () => expect(colIndexToLetter(0)).toBe('A'));
  it('25 → Z', () => expect(colIndexToLetter(25)).toBe('Z'));
  it('26 → AA', () => expect(colIndexToLetter(26)).toBe('AA'));
  it('Roundtrip A', () => expect(colLetterToIndex(colIndexToLetter(0))).toBe(0));
  it('Roundtrip AA', () => expect(colLetterToIndex(colIndexToLetter(26))).toBe(26));
});

describe('parseRangeString', () => {
  it('parst A1:D10 korrekt', () => {
    const r = parseRangeString('A1:D10');
    expect(r).toEqual({ startCol: 0, startRow: 0, endCol: 3, endRow: 9 });
  });

  it('parst A1:A1 (einzelne Zelle)', () => {
    const r = parseRangeString('A1:A1');
    expect(r).toEqual({ startCol: 0, startRow: 0, endCol: 0, endRow: 0 });
  });

  it('parst B2:C5', () => {
    const r = parseRangeString('B2:C5');
    expect(r).toEqual({ startCol: 1, startRow: 1, endCol: 2, endRow: 4 });
  });

  it('akzeptiert Kleinbuchstaben', () => {
    const r = parseRangeString('a1:d10');
    expect(r).toEqual({ startCol: 0, startRow: 0, endCol: 3, endRow: 9 });
  });

  it('gibt null fuer ungueltige Eingabe', () => {
    expect(parseRangeString('ungueltig')).toBeNull();
    expect(parseRangeString('')).toBeNull();
    expect(parseRangeString('A1:10')).toBeNull();
  });
});

describe('sliceSheetData', () => {
  const sheet = {
    A1: { v: 'Name' },
    B1: { v: 'Alter' },
    A2: { v: 'Alice' },
    B2: { v: 30 },
    A3: { v: 'Bob' },
    B3: { v: 25 },
    '!ref': 'A1:B3',
  };

  it('extrahiert 3x2 Bereich', () => {
    const r = sliceSheetData(sheet, parseRangeString('A1:B3'));
    expect(r).toHaveLength(3);
    expect(r[0]).toEqual(['Name', 'Alter']);
    expect(r[1]).toEqual(['Alice', '30']);
    expect(r[2]).toEqual(['Bob', '25']);
  });

  it('leere Zellen werden als leerer String behandelt', () => {
    const sparse = { A1: { v: 'x' }, '!ref': 'A1:B1' };
    const r = sliceSheetData(sparse, parseRangeString('A1:B1'));
    expect(r[0]).toEqual(['x', '']);
  });

  it('einzelne Zelle', () => {
    const r = sliceSheetData(sheet, parseRangeString('A1:A1'));
    expect(r).toHaveLength(1);
    expect(r[0]).toEqual(['Name']);
  });
});

describe('generateMarkdownTable', () => {
  it('erzeugt GFM-Tabelle mit Header und Trennlinie', () => {
    const rows = [['Name', 'Alter'], ['Alice', '30'], ['Bob', '25']];
    const md = generateMarkdownTable(rows);
    const lines = md.trim().split('\n');
    expect(lines).toHaveLength(4);
    expect(lines[0]).toBe('| Name | Alter |');
    expect(lines[1]).toBe('| --- | --- |');
    expect(lines[2]).toBe('| Alice | 30 |');
    expect(lines[3]).toBe('| Bob | 25 |');
  });

  it('nur Headerzeile erzeugt Tabelle mit 2 Zeilen', () => {
    const md = generateMarkdownTable([['A', 'B']]);
    const lines = md.trim().split('\n');
    expect(lines).toHaveLength(2);
    expect(lines[1]).toContain('---');
  });

  it('leeres Array gibt leeren String', () => {
    expect(generateMarkdownTable([])).toBe('');
  });

  it('Sonderzeichen in Zellen bleiben erhalten', () => {
    const md = generateMarkdownTable([['Titel'], ['Text mit | Pipe']]);
    expect(md).toContain('Text mit | Pipe');
  });
});

describe('hashRows', () => {
  it('gibt SHA-256-Hex-String zurueck', async () => {
    const h = await hashRows([['a', 'b'], ['c', 'd']]);
    expect(h).toMatch(/^[0-9a-f]{64}$/);
  });

  it('gleiche Daten ergeben gleichen Hash', async () => {
    const rows = [['x', 'y']];
    const h1 = await hashRows(rows);
    const h2 = await hashRows(rows);
    expect(h1).toBe(h2);
  });

  it('unterschiedliche Daten ergeben unterschiedliche Hashes', async () => {
    const h1 = await hashRows([['a']]);
    const h2 = await hashRows([['b']]);
    expect(h1).not.toBe(h2);
  });
});

describe('generateUuid', () => {
  it('erzeugt UUID-v4-Format', () => {
    const uuid = generateUuid();
    expect(uuid).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i);
  });

  it('jede UUID ist eindeutig', () => {
    const uuids = new Set(Array.from({ length: 100 }, generateUuid));
    expect(uuids.size).toBe(100);
  });
});

describe('sidecarPath', () => {
  it('bericht.md → .bericht.md.entropy.json im selben Verzeichnis', () => {
    expect(sidecarPath('/home/user/bericht.md')).toBe('/home/user/.bericht.md.entropy.json');
  });

  it('nur Dateiname ohne Verzeichnis', () => {
    expect(sidecarPath('bericht.md')).toBe('.bericht.md.entropy.json');
  });

  it('tief verschachtelter Pfad', () => {
    expect(sidecarPath('/a/b/c/d.md')).toBe('/a/b/c/.d.md.entropy.json');
  });
});

describe('usedRange – belegter Bereich statt !ref', () => {
  it('ignoriert ein !ref bis Zeile 1048576 und leere Zellen', () => {
    const sheet = {
      '!ref': 'A1:T1048576',
      A1: { v: 'WET26' },
      B5: { v: 'Gr. 3' },
      D12: { v: 30 },
      Z900000: { v: '' },
      C2: { t: 'z' },
    };
    const r = usedRange(sheet);
    expect(rangeToString(r)).toBe('A1:D12');
    expect(rangeCellCount(r)).toBe(48);
  });

  it('liefert null fuer ein leeres Blatt', () => {
    expect(usedRange({ '!ref': 'A1:A1' })).toBeNull();
  });

  it('erkennt Bereiche ueber der Import-Grenze', () => {
    expect(rangeCellCount(parseRangeString('A1:T1048576'))).toBeGreaterThan(IMPORT_MAX_CELLS);
  });
});
