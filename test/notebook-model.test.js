import { describe, it, expect } from 'vitest';
import { migrateNotebook, migrateNotebooks, addEntry, removeEntry, orderedEntries } from '../src/logic/notebook-model.js';
import { fileKind, isHiddenEntry, sortEntries, baseName, dirName, joinPath, extOf } from '../src/logic/file-types.js';
import { detectDelimiter, parseCsv } from '../src/modules/viewers/sheet-io.js';

describe('Notebook-Modell', () => {
  it('wandelt alte Notebooks mit files[] um', () => {
    expect(migrateNotebook({ name: 'A', files: ['/a.md'] })).toEqual({ name: 'A', entries: [{ type: 'file', path: '/a.md' }] });
    expect(migrateNotebooks(null)).toEqual([]);
  });

  it('laesst neue Notebooks unveraendert', () => {
    const nb = { name: 'B', entries: [{ type: 'folder', path: '/x' }] };
    expect(migrateNotebook(nb)).toEqual(nb);
  });

  it('verhindert doppelte Pfade, unabhaengig vom Typ', () => {
    const nb = { name: 'C', entries: [] };
    expect(addEntry(nb, 'folder', '/x')).toBe(true);
    expect(addEntry(nb, 'folder', '/x')).toBe(false);
    expect(nb.entries).toHaveLength(1);
  });

  it('zeigt Ordner vor Dateien und behaelt die Indizes', () => {
    const nb = { name: 'D', entries: [{ type: 'file', path: '/a.md' }, { type: 'folder', path: '/x' }] };
    const ordered = orderedEntries(nb);
    expect(ordered.map(e => e.path)).toEqual(['/x', '/a.md']);
    expect(ordered[0].index).toBe(1);
    removeEntry(nb, ordered[0].index);
    expect(nb.entries).toEqual([{ type: 'file', path: '/a.md' }]);
  });
});

describe('Dateitypen', () => {
  it('ordnet Endungen zu', () => {
    expect(fileKind('/a/b.MD')).toBe('markdown');
    expect(fileKind('x.pdf')).toBe('pdf');
    expect(fileKind('x.xlsx')).toBe('sheet');
    expect(fileKind('x.csv')).toBe('sheet');
    expect(fileKind('x.docx')).toBe('external');
    expect(fileKind('x.pptx')).toBe('external');
    expect(extOf('.bashrc')).toBe('');
  });

  it('blendet versteckte Eintraege aus', () => {
    expect(isHiddenEntry('.git')).toBe(true);
    expect(isHiddenEntry('node_modules')).toBe(true);
    expect(isHiddenEntry('99_Archive')).toBe(true);
    expect(isHiddenEntry('01_Data')).toBe(false);
  });

  it('sortiert Ordner zuerst und natuerlich', () => {
    const sorted = sortEntries([
      { name: 'b10.md' }, { name: 'b2.md' }, { name: 'z', isDirectory: true }, { name: 'a', isDirectory: true },
    ]);
    expect(sorted.map(e => e.name)).toEqual(['a', 'z', 'b2.md', 'b10.md']);
  });

  it('zerlegt und verbindet Pfade', () => {
    expect(baseName('/home/u/x.pdf')).toBe('x.pdf');
    expect(baseName('C:\\Daten\\x.pdf')).toBe('x.pdf');
    expect(dirName('/home/u/x.pdf')).toBe('/home/u');
    expect(joinPath('/home/u/', 'x')).toBe('/home/u/x');
    expect(joinPath('C:\\Daten', 'x')).toBe('C:\\Daten\\x');
  });
});

describe('CSV', () => {
  it('erkennt Trennzeichen', () => {
    expect(detectDelimiter('a;b;c\n1;2;3')).toBe(';');
    expect(detectDelimiter('a,b\n1,2')).toBe(',');
    expect(detectDelimiter('a\tb')).toBe('\t');
  });

  it('liest Anfuehrungszeichen und Zeilenumbrueche in Feldern', () => {
    expect(parseCsv('a;"b;c";"d ""e"""\r\n1;"x\ny";3', ';')).toEqual([['a', 'b;c', 'd "e"'], ['1', 'x\ny', '3']]);
  });
});
