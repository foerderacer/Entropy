import { describe, it, expect } from 'vitest';
import { toggleCheckboxLine, toggleCheckboxInDocument } from '../src/logic/checkbox.js';

describe('toggleCheckboxLine', () => {
  it('schaltet [ ] zu [x]', () => {
    expect(toggleCheckboxLine('- [ ] Aufgabe')).toBe('- [x] Aufgabe');
  });

  it('schaltet [x] zu [ ]', () => {
    expect(toggleCheckboxLine('- [x] Erledigt')).toBe('- [ ] Erledigt');
  });

  it('schaltet [X] (gross) zu [ ]', () => {
    expect(toggleCheckboxLine('- [X] Gross')).toBe('- [ ] Gross');
  });

  it('behandelt * als Aufzaehlungszeichen', () => {
    expect(toggleCheckboxLine('* [ ] Stern')).toBe('* [x] Stern');
  });

  it('behandelt + als Aufzaehlungszeichen', () => {
    expect(toggleCheckboxLine('+ [ ] Plus')).toBe('+ [x] Plus');
  });

  it('erhaelt Einrueckung', () => {
    expect(toggleCheckboxLine('  - [ ] Eingerueckt')).toBe('  - [x] Eingerueckt');
    expect(toggleCheckboxLine('    - [x] Tief')).toBe('    - [ ] Tief');
  });

  it('erhaelt tiefe Einrueckung (4 Ebenen)', () => {
    expect(toggleCheckboxLine('        - [ ] Sehr tief')).toBe('        - [x] Sehr tief');
  });

  it('aendert Zeile ohne Checkbox nicht', () => {
    expect(toggleCheckboxLine('- Normaler Eintrag')).toBe('- Normaler Eintrag');
  });

  it('aendert leere Zeile nicht', () => {
    expect(toggleCheckboxLine('')).toBe('');
  });

  it('aendert Text ohne Liste nicht', () => {
    expect(toggleCheckboxLine('Normaler Text')).toBe('Normaler Text');
  });

  it('erhaelt Text nach der Checkbox', () => {
    expect(toggleCheckboxLine('- [ ] Aufgabe mit **fettem** Text')).toBe('- [x] Aufgabe mit **fettem** Text');
  });
});

describe('toggleCheckboxInDocument', () => {
  const doc = '- [ ] Eins\n- [x] Zwei\n- [ ] Drei';

  it('schaltet Zeile 0 um', () => {
    const result = toggleCheckboxInDocument(doc, 0);
    expect(result.startsWith('- [x] Eins')).toBe(true);
  });

  it('schaltet Zeile 1 um', () => {
    const result = toggleCheckboxInDocument(doc, 1);
    expect(result).toContain('- [ ] Zwei');
  });

  it('ignoriert ungueltige Zeile (negativ)', () => {
    expect(toggleCheckboxInDocument(doc, -1)).toBe(doc);
  });

  it('ignoriert ungueltige Zeile (zu gross)', () => {
    expect(toggleCheckboxInDocument(doc, 100)).toBe(doc);
  });

  it('behandelt verschachtelte Listen', () => {
    const nested = '- [ ] Eltern\n  - [ ] Kind\n    - [x] Enkel';
    const result = toggleCheckboxInDocument(nested, 1);
    expect(result).toContain('  - [x] Kind');
  });

  it('aendert nur die angegebene Zeile', () => {
    const result = toggleCheckboxInDocument(doc, 0);
    const lines = result.split('\n');
    expect(lines[0]).toBe('- [x] Eins');
    expect(lines[1]).toBe('- [x] Zwei');
    expect(lines[2]).toBe('- [ ] Drei');
  });
});
