import { describe, it, expect } from 'vitest';
import { createDraftStore, newDraftId } from '../src/logic/draft-store.js';

function fakeStorage(limit = Infinity) {
  const data = new Map();
  return {
    get length() { return data.size; },
    key: (i) => [...data.keys()][i] ?? null,
    getItem: (k) => (data.has(k) ? data.get(k) : null),
    setItem: (k, v) => {
      if ([...data.values()].join('').length + v.length > limit) throw new Error('Quota');
      data.set(k, v);
    },
    removeItem: (k) => { data.delete(k); },
  };
}

describe('draft-store (Entwuerfe)', () => {
  it('speichert und liest einen Entwurf', () => {
    const s = createDraftStore(fakeStorage());
    expect(s.save('d1', { name: 'a.md', path: '/a.md', text: 'Hallo', base: 'Hall' })).toBe(true);
    const d = s.load('d1');
    expect(d.text).toBe('Hallo');
    expect(d.base).toBe('Hall');
    expect(d.path).toBe('/a.md');
    expect(d.name).toBe('a.md');
  });

  it('unbekannter oder leerer Schluessel', () => {
    const s = createDraftStore(fakeStorage());
    expect(s.load('nix')).toBe(null);
    expect(s.load('')).toBe(null);
    expect(s.save('', { text: 'x' })).toBe(false);
  });

  it('entfernt einen Entwurf', () => {
    const s = createDraftStore(fakeStorage());
    s.save('d1', { text: 'x' });
    s.remove('d1');
    expect(s.load('d1')).toBe(null);
  });

  it('ids listet nur Entwuerfe, nicht fremde Schluessel', () => {
    const st = fakeStorage();
    st.setItem('entropy-settings', '{}');
    const s = createDraftStore(st);
    s.save('d1', { text: '1' });
    s.save('d2', { text: '2' });
    expect(s.ids().sort()).toEqual(['d1', 'd2']);
  });

  it('prune behaelt nur die genannten', () => {
    const st = fakeStorage();
    st.setItem('entropy-settings', '{}');
    const s = createDraftStore(st);
    s.save('d1', { text: '1' });
    s.save('d2', { text: '2' });
    s.save('d3', { text: '3' });
    s.prune(['d2']);
    expect(s.ids()).toEqual(['d2']);
    expect(st.getItem('entropy-settings')).toBe('{}');
  });

  it('voller Speicher: save meldet false, nichts geht kaputt', () => {
    const s = createDraftStore(fakeStorage(20));
    expect(s.save('d1', { text: 'x'.repeat(500) })).toBe(false);
    expect(s.load('d1')).toBe(null);
  });

  it('ohne Speicher passiert nichts', () => {
    const s = createDraftStore(null);
    expect(s.save('d1', { text: 'x' })).toBe(false);
    expect(s.load('d1')).toBe(null);
    expect(s.ids()).toEqual([]);
  });

  it('beschaedigter Eintrag wird als fehlend behandelt', () => {
    const st = fakeStorage();
    st.setItem('entropy-draft:d1', '{kaputt');
    expect(createDraftStore(st).load('d1')).toBe(null);
  });

  it('newDraftId ist eindeutig', () => {
    const ids = new Set(Array.from({ length: 50 }, () => newDraftId()));
    expect(ids.size).toBe(50);
  });
});
