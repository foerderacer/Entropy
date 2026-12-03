import { describe, it, expect } from 'vitest';
import {
  buildLibraryEntry,
  mergeLibraries,
  filterLibrary,
  exportLibraryJson,
} from '../src/modules/formula-library.js';

describe('formula-library Logik', () => {
  describe('buildLibraryEntry', () => {
    it('erzeugt Eintrag mit allen Pflichtfeldern', () => {
      const e = buildLibraryEntry('Quadratisch', 'x^2', 'Mathematik');
      expect(e.name).toBe('Quadratisch');
      expect(e.latex).toBe('x^2');
      expect(e.category).toBe('Mathematik');
      expect(typeof e.id).toBe('string');
      expect(e.id.length).toBeGreaterThan(0);
      expect(typeof e.created).toBe('string');
    });

    it('setzt Standardkategorie wenn keine angegeben', () => {
      const e = buildLibraryEntry('Test', 'x', '');
      expect(e.category).toBe('Sonstiges');
    });

    it('erzeugt verschiedene IDs fuer verschiedene Eintraege', () => {
      const e1 = buildLibraryEntry('A', 'a', 'K');
      const e2 = buildLibraryEntry('B', 'b', 'K');
      expect(e1.id).not.toBe(e2.id);
    });
  });

  describe('mergeLibraries', () => {
    it('fuegt neue Eintraege ohne Duplikate hinzu', () => {
      const existing = [{ id: 'a1', name: 'A', latex: 'a', category: 'K', created: '' }];
      const imported = [
        { id: 'b1', name: 'B', latex: 'b', category: 'K', created: '' },
        { id: 'a1', name: 'A-Duplikat', latex: 'a', category: 'K', created: '' },
      ];
      const merged = mergeLibraries(existing, imported);
      expect(merged).toHaveLength(2);
      expect(merged.find(e => e.id === 'b1')).toBeTruthy();
    });

    it('behandelt leere Arrays korrekt', () => {
      expect(mergeLibraries([], [])).toHaveLength(0);
      expect(mergeLibraries(null, [{ id: 'x1', name: 'X', latex: 'x', category: 'K', created: '' }])).toHaveLength(1);
    });

    it('behaelt Reihenfolge existing vor imported', () => {
      const existing = [{ id: 'e1', name: 'E', latex: 'e', category: 'K', created: '' }];
      const imported = [{ id: 'i1', name: 'I', latex: 'i', category: 'K', created: '' }];
      const merged = mergeLibraries(existing, imported);
      expect(merged[0].id).toBe('e1');
      expect(merged[1].id).toBe('i1');
    });
  });

  describe('filterLibrary', () => {
    const entries = [
      { id: '1', name: 'Quadratisch', latex: 'x^2', category: 'Mathematik', created: '' },
      { id: '2', name: 'Hooke', latex: 'F=-kx', category: 'Mechanik', created: '' },
      { id: '3', name: 'Euler', latex: 'e^{i\\pi}', category: 'Mathematik', created: '' },
    ];

    it('gibt alle Eintraege bei leerer Abfrage zurueck', () => {
      expect(filterLibrary(entries, '')).toHaveLength(3);
    });

    it('filtert nach Name', () => {
      const r = filterLibrary(entries, 'quad');
      expect(r).toHaveLength(1);
      expect(r[0].id).toBe('1');
    });

    it('filtert nach Kategorie', () => {
      const r = filterLibrary(entries, 'mathematik');
      expect(r).toHaveLength(2);
    });

    it('filtert nach LaTeX', () => {
      const r = filterLibrary(entries, 'kx');
      expect(r).toHaveLength(1);
      expect(r[0].name).toBe('Hooke');
    });

    it('ist case-insensitiv', () => {
      const r = filterLibrary(entries, 'EULER');
      expect(r).toHaveLength(1);
    });
  });

  describe('exportLibraryJson', () => {
    it('erzeugt gueltiges JSON', () => {
      const entries = [buildLibraryEntry('Test', 'x', 'K')];
      const json = exportLibraryJson(entries);
      const parsed = JSON.parse(json);
      expect(Array.isArray(parsed)).toBe(true);
      expect(parsed[0].name).toBe('Test');
    });

    it('exportiert leere Bibliothek als leeres Array', () => {
      const json = exportLibraryJson([]);
      expect(JSON.parse(json)).toEqual([]);
    });
  });
});
