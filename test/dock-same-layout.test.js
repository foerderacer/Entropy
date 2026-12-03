import { describe, it, expect } from 'vitest';
import { leaf, insertAt, sameLayout, sameStructure } from '../src/logic/dock-model.js';

describe('dock-model: gleiche Anordnung (ein Vorschlag je Zone)', () => {
  it('ein Bereich: Rand des Bereichs und Rand des Layouts ergeben dasselbe', () => {
    const t = leaf('a');
    for (const edge of ['left', 'right', 'top', 'bottom']) {
      expect(sameLayout(t, '__neu__', { targetId: 'a', edge }, { targetId: null, edge })).toBe(true);
    }
  });

  it('linker Bereich, linker Rand: gleich', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right'); // a | b
    expect(sameLayout(t, '__neu__', { targetId: 'a', edge: 'left' }, { targetId: null, edge: 'left' })).toBe(true);
  });

  it('rechter Bereich, linker Rand: verschieden', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    expect(sameLayout(t, '__neu__', { targetId: 'b', edge: 'left' }, { targetId: null, edge: 'left' })).toBe(false);
  });

  it('unten am linken Bereich ist etwas anderes als unten am Layout', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    expect(sameLayout(t, '__neu__', { targetId: 'a', edge: 'bottom' }, { targetId: null, edge: 'bottom' })).toBe(false);
  });

  it('einen vorhandenen Bereich verschieben', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    // b nach rechts an a oder an den Rand: b steht schon rechts, beides gleich
    expect(sameLayout(t, 'b', { targetId: 'a', edge: 'right' }, { targetId: null, edge: 'right' })).toBe(true);
  });

  it('sameStructure ignoriert die Groessen', () => {
    const a = insertAt(leaf('a'), 'a', 'b', 'right');
    const b = { ...a, sizes: [3, 1] };
    expect(sameStructure(a, b)).toBe(true);
  });

  it('sameStructure erkennt andere Reihenfolge', () => {
    const a = insertAt(leaf('a'), 'a', 'b', 'right');
    const b = insertAt(leaf('a'), 'a', 'b', 'left');
    expect(sameStructure(a, b)).toBe(false);
  });
});
