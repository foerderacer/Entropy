import { describe, it, expect } from 'vitest';
import {
  orderTabs, selectRange, toggleId, closeTargets, nextActive, shortName, groupColor, GROUP_COLORS,
} from '../src/logic/tab-model.js';

const T = (id, extra = {}) => ({ id, ...extra });

describe('tab-model', () => {
  it('fuenf Gruppenfarben', () => {
    expect(GROUP_COLORS.length).toBe(5);
    expect(groupColor('red')).toMatch(/^#/);
    expect(groupColor('nix')).toBe(null);
  });

  it('Angeheftete stehen links', () => {
    const tabs = [T(1), T(2, { pinned: true }), T(3), T(4, { pinned: true })];
    expect(orderTabs(tabs).map(t => t.id)).toEqual([2, 4, 1, 3]);
  });

  it('Gruppen stehen nebeneinander', () => {
    const tabs = [T(1, { group: 'red' }), T(2), T(3, { group: 'red' }), T(4)];
    expect(orderTabs(tabs).map(t => t.id)).toEqual([1, 3, 2, 4]);
  });

  it('Auswahl von bis in beide Richtungen', () => {
    const tabs = [T(1), T(2), T(3), T(4)];
    expect(selectRange(tabs, 2, 4)).toEqual([2, 3, 4]);
    expect(selectRange(tabs, 4, 2)).toEqual([2, 3, 4]);
    expect(selectRange(tabs, 9, 3)).toEqual([3]);
  });

  it('Strg-Klick schaltet um', () => {
    expect(toggleId([1], 2)).toEqual([1, 2]);
    expect(toggleId([1, 2], 1)).toEqual([2]);
  });

  it('Schliessen: Angeheftete bleiben bei Andere und Alle', () => {
    const tabs = [T(1, { pinned: true }), T(2), T(3), T(4)];
    expect(closeTargets(tabs, 'others', 2)).toEqual([3, 4]);
    expect(closeTargets(tabs, 'all', 2)).toEqual([2, 3, 4]);
    expect(closeTargets(tabs, 'self', 1)).toEqual([1]);
  });

  it('Schliessen wirkt auf die ganze Auswahl', () => {
    const tabs = [T(1), T(2), T(3), T(4)];
    expect(closeTargets(tabs, 'self', 2, [2, 3])).toEqual([2, 3]);
    expect(closeTargets(tabs, 'others', 2, [2, 3])).toEqual([1, 4]);
    expect(closeTargets(tabs, 'self', 1, [2, 3])).toEqual([1]);
  });

  it('naechster aktiver Reiter', () => {
    const tabs = [T(1), T(2), T(3)];
    expect(nextActive(tabs, [2], 2)).toBe(3);
    expect(nextActive(tabs, [3], 3)).toBe(2);
    expect(nextActive(tabs, [1], 2)).toBe(2);
    expect(nextActive(tabs, [1, 2, 3], 2)).toBe(null);
  });

  it('gekuerzter Name fuer angeheftete Reiter', () => {
    expect(shortName('Bericht.md')).toBe('Bericht…');
    expect(shortName('a.md')).toBe('a.md');
  });
});
