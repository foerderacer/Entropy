import { describe, it, expect } from 'vitest';
import {
  leaf, leaves, removeLeaf, insertAt, insertAtRoot, moveLeaf, normalize, isValidTree, hasLeaf, setSizesAt,
} from '../src/logic/dock-model.js';

describe('dock-model', () => {
  it('einzelnes Blatt', () => {
    expect(leaves(leaf('a'))).toEqual(['a']);
    expect(hasLeaf(leaf('a'), 'a')).toBe(true);
  });

  it('insertAt rechts macht eine Zeile mit zwei Bereichen', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    expect(t.type).toBe('split');
    expect(t.dir).toBe('row');
    expect(leaves(t)).toEqual(['a', 'b']);
  });

  it('insertAt links setzt den neuen Bereich davor', () => {
    expect(leaves(insertAt(leaf('a'), 'a', 'b', 'left'))).toEqual(['b', 'a']);
  });

  it('insertAt unten macht eine Spalte', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'bottom');
    expect(t.dir).toBe('col');
    expect(leaves(t)).toEqual(['a', 'b']);
  });

  it('gleiche Richtung wird zusammengefasst, Anteil halbiert', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = insertAt(t, 'a', 'c', 'right');
    expect(t.children.length).toBe(3);
    expect(leaves(t)).toEqual(['a', 'c', 'b']);
    expect(t.sizes[0]).toBeCloseTo(0.5);
    expect(t.sizes[1]).toBeCloseTo(0.5);
    expect(t.sizes[2]).toBeCloseTo(1);
  });

  it('andere Richtung schachtelt', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = insertAt(t, 'b', 'c', 'bottom');
    expect(t.dir).toBe('row');
    expect(t.children[1].type).toBe('split');
    expect(t.children[1].dir).toBe('col');
    expect(leaves(t)).toEqual(['a', 'b', 'c']);
  });

  it('insertAtRoot setzt an den Rand des ganzen Baums', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = insertAtRoot(t, 'c', 'bottom');
    expect(t.dir).toBe('col');
    expect(leaves(t)).toEqual(['a', 'b', 'c']);
    t = insertAtRoot(leaf('x'), 'y', 'left');
    expect(leaves(t)).toEqual(['y', 'x']);
  });

  it('removeLeaf faltet Splits mit einem Kind zusammen', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    expect(removeLeaf(t, 'b')).toEqual(leaf('a'));
    expect(removeLeaf(leaf('a'), 'a')).toBe(null);
  });

  it('removeLeaf fasst verschachtelte gleiche Richtungen zusammen', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = insertAt(t, 'b', 'c', 'bottom');
    t = removeLeaf(t, 'c');
    expect(t.type).toBe('split');
    expect(t.children.every(c => c.type === 'leaf')).toBe(true);
  });

  it('moveLeaf verschiebt an die Kante eines anderen Bereichs', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = moveLeaf(t, 'a', 'b', 'bottom');
    expect(t.dir).toBe('col');
    expect(leaves(t)).toEqual(['b', 'a']);
  });

  it('moveLeaf ohne Ziel setzt an den Rand', () => {
    let t = insertAt(leaf('a'), 'a', 'b', 'right');
    t = moveLeaf(t, 'a', null, 'right');
    expect(leaves(t)).toEqual(['b', 'a']);
  });

  it('moveLeaf auf sich selbst aendert nichts', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    expect(moveLeaf(t, 'a', 'a', 'left')).toBe(t);
  });

  it('normalize entfernt Unbekannte und ergaenzt Fehlende', () => {
    let t = insertAt(leaf('a'), 'a', 'x', 'right');
    t = normalize(t, ['a', 'b']);
    expect(leaves(t).sort()).toEqual(['a', 'b']);
  });

  it('isValidTree', () => {
    expect(isValidTree(leaf('a'))).toBe(true);
    expect(isValidTree(insertAt(leaf('a'), 'a', 'b', 'right'))).toBe(true);
    expect(isValidTree({ type: 'split', dir: 'row', children: [leaf('a')], sizes: [1] })).toBe(false);
    expect(isValidTree(null)).toBe(false);
    expect(isValidTree({ type: 'split', dir: 'x', children: [leaf('a'), leaf('b')], sizes: [1, 1] })).toBe(false);
  });

  it('setSizesAt', () => {
    const t = insertAt(leaf('a'), 'a', 'b', 'right');
    const t2 = setSizesAt(t, [], [3, 1]);
    expect(t2.sizes).toEqual([3, 1]);
    expect(t.sizes).toEqual([1, 1]);
  });
});
