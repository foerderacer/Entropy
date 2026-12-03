import { describe, it, expect } from 'vitest';
import {
  detectNumericPrefix,
  incrementNumericPrefix,
  deepenNumericPrefix,
  shallowNumericPrefix,
  buildNumericLinePrefix,
  detectMixedPrefix,
  incrementMixedPrefix,
} from '../src/modules/outline-numbering.js';

describe('outline-numbering Logik', () => {
  describe('detectNumericPrefix', () => {
    it('erkennt einfache Nummerierung', () => {
      const r = detectNumericPrefix('1. Erster Punkt');
      expect(r).not.toBeNull();
      expect(r.prefix).toBe('1.');
      expect(r.indent).toBe('');
    });

    it('erkennt verschachtelte Nummerierung', () => {
      const r = detectNumericPrefix('1.2. Unterpunkt');
      expect(r).not.toBeNull();
      expect(r.prefix).toBe('1.2.');
    });

    it('erkennt eingerueckte Nummerierung', () => {
      const r = detectNumericPrefix('  1.1. Eingerueckt');
      expect(r).not.toBeNull();
      expect(r.indent).toBe('  ');
      expect(r.prefix).toBe('1.1.');
    });

    it('gibt null fuer normalen Text', () => {
      expect(detectNumericPrefix('Kein Prefix')).toBeNull();
    });

    it('gibt null fuer Aufzaehlungszeichen', () => {
      expect(detectNumericPrefix('- Listenpunkt')).toBeNull();
    });

    it('gibt null fuer Ueberschrift', () => {
      expect(detectNumericPrefix('# Ueberschrift')).toBeNull();
    });
  });

  describe('incrementNumericPrefix', () => {
    it('inkrementiert einfache Nummer', () => {
      expect(incrementNumericPrefix('1.')).toBe('2.');
    });

    it('inkrementiert letzte Zahl bei Schachtelung', () => {
      expect(incrementNumericPrefix('1.2.')).toBe('1.3.');
    });

    it('inkrementiert dreifach verschachtelt', () => {
      expect(incrementNumericPrefix('2.3.1.')).toBe('2.3.2.');
    });

    it('inkrementiert von 9 auf 10', () => {
      expect(incrementNumericPrefix('1.9.')).toBe('1.10.');
    });
  });

  describe('deepenNumericPrefix', () => {
    it('fuegt Unterebene 1. hinzu', () => {
      expect(deepenNumericPrefix('1.')).toBe('1.1.');
    });

    it('fuegt weitere Unterebene hinzu', () => {
      expect(deepenNumericPrefix('2.3.')).toBe('2.3.1.');
    });
  });

  describe('shallowNumericPrefix', () => {
    it('entfernt letzte Ebene bei 1.1.', () => {
      expect(shallowNumericPrefix('1.1.')).toBe('1.');
    });

    it('entfernt letzte Ebene bei 2.3.4.', () => {
      expect(shallowNumericPrefix('2.3.4.')).toBe('2.3.');
    });

    it('gibt null bei einfacher Nummerierung', () => {
      expect(shallowNumericPrefix('1.')).toBeNull();
    });
  });

  describe('buildNumericLinePrefix', () => {
    it('haengt Leerzeichen an Prefix', () => {
      expect(buildNumericLinePrefix('1.')).toBe('1. ');
    });

    it('haengt Leerzeichen an verschachteltes Prefix', () => {
      expect(buildNumericLinePrefix('1.2.')).toBe('1.2. ');
    });
  });

  describe('detectMixedPrefix', () => {
    it('erkennt numerisches Prefix auf oberster Ebene', () => {
      const r = detectMixedPrefix('1. Punkt');
      expect(r).not.toBeNull();
      expect(r.type).toBe('numeric');
    });

    it('erkennt alphabetisches Prefix auf zweiter Ebene', () => {
      const r = detectMixedPrefix('  a) Unterpunkt');
      expect(r).not.toBeNull();
      expect(r.type).toBe('alpha');
    });

    it('gibt null fuer normalen Text', () => {
      expect(detectMixedPrefix('Normaler Text')).toBeNull();
    });
  });

  describe('incrementMixedPrefix', () => {
    it('inkrementiert numerisches Prefix', () => {
      expect(incrementMixedPrefix('2.', 'numeric')).toBe('3.');
    });

    it('inkrementiert alphabetisches Prefix', () => {
      expect(incrementMixedPrefix('a)', 'alpha')).toBe('b)');
    });

    it('inkrementiert roemisches Prefix', () => {
      expect(incrementMixedPrefix('i.', 'roman')).toBe('ii.');
    });
  });
});
