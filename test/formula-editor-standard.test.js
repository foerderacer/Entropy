import { describe, it, expect } from 'vitest';
import { STANDARD_FORMULAS } from '../src/modules/formula-editor.js';

describe('formula-editor STANDARD_FORMULAS', () => {
  it('exportiert ein Objekt', () => {
    expect(typeof STANDARD_FORMULAS).toBe('object');
    expect(STANDARD_FORMULAS).not.toBeNull();
  });

  it('enthaelt alle sieben Kategorien', () => {
    const keys = Object.keys(STANDARD_FORMULAS);
    expect(keys).toContain('Mathematik');
    expect(keys).toContain('Physik');
    expect(keys).toContain('Mechanik');
    expect(keys).toContain('Stroemungsmechanik');
    expect(keys).toContain('Ingenieur');
    expect(keys).toContain('Schiffbau');
    expect(keys).toContain('Biomechanik');
  });

  it('jede Kategorie hat mindestens 5 Formeln', () => {
    for (const [cat, formulas] of Object.entries(STANDARD_FORMULAS)) {
      expect(formulas.length, `Kategorie ${cat}`).toBeGreaterThanOrEqual(5);
    }
  });

  it('jede Formel hat name, latex und description', () => {
    for (const formulas of Object.values(STANDARD_FORMULAS)) {
      for (const f of formulas) {
        expect(typeof f.name).toBe('string');
        expect(f.name.length).toBeGreaterThan(0);
        expect(typeof f.latex).toBe('string');
        expect(f.latex.length).toBeGreaterThan(0);
        expect(typeof f.description).toBe('string');
      }
    }
  });

  it('Mathematik enthaelt quadratische Formel', () => {
    const math = STANDARD_FORMULAS.Mathematik;
    const found = math.some(f => f.latex.includes('frac{-b'));
    expect(found).toBe(true);
  });

  it('Physik enthaelt E=mc^2', () => {
    const phys = STANDARD_FORMULAS.Physik;
    const found = phys.some(f => f.latex.includes('mc^2'));
    expect(found).toBe(true);
  });

  it('Schiffbau enthaelt Froude-Zahl', () => {
    const ship = STANDARD_FORMULAS.Schiffbau;
    const found = ship.some(f => f.name.toLowerCase().includes('froude'));
    expect(found).toBe(true);
  });

  it('Biomechanik enthaelt Hill-Gleichung', () => {
    const bio = STANDARD_FORMULAS.Biomechanik;
    const found = bio.some(f => f.name.toLowerCase().includes('hill'));
    expect(found).toBe(true);
  });
});
