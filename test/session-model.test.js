import { describe, it, expect } from 'vitest';
import { leaf, insertAt } from '../src/logic/dock-model.js';
import { normalizeSession, sanitizeTab, shouldPersistTab, specFromTab, SESSION_VERSION } from '../src/logic/session-model.js';

const tree2 = insertAt(leaf('a1'), 'a1', 'a2', 'right');

describe('session-model: letzter Stand', () => {
  it('sanitizeTab: Datei mit Pfad', () => {
    const t = sanitizeTab({ path: '/x/a.md', name: 'a.md', pinned: true, group: 'blue', zoom: 120, cursor: 14, scroll: 300 });
    expect(t).toEqual({
      path: '/x/a.md', viewer: null, name: 'a.md', draftId: null, pinned: true, group: 'blue', zoom: 120, cursor: 14, scroll: 300,
    });
  });

  it('sanitizeTab: ohne Pfad nur mit Entwurf', () => {
    expect(sanitizeTab({ name: 'Unbenannt.md' })).toBe(null);
    expect(sanitizeTab({ name: 'Unbenannt.md', draftId: 'd1' })?.draftId).toBe('d1');
    expect(sanitizeTab({ viewer: 'pdf', draftId: 'd1' })).toBe(null);
  });

  it('sanitizeTab: unbekannte Gruppe, kaputter Zoom, negative Position', () => {
    const t = sanitizeTab({ path: '/x', group: 'pink', zoom: 999, cursor: -3, scroll: 'x' });
    expect(t.group).toBe(null);
    expect(t.zoom).toBe(200);
    expect(t.cursor).toBe(null);
    expect(t.scroll).toBe(null);
  });

  it('normalizeSession: Version 2', () => {
    const saved = {
      v: 2, tree: tree2, active: 'a2',
      areas: {
        a1: { viewMode: 'editor', split: 40, active: 1, tabs: [{ path: '/a.md' }, { path: '/b.md', pinned: true }] },
        a2: { viewMode: 'preview', tabs: [{ path: '/c.pdf', viewer: 'pdf' }] },
      },
    };
    const s = normalizeSession(saved);
    expect(s.v).toBe(SESSION_VERSION);
    expect(s.active).toBe('a2');
    expect(s.areas.a1.tabs.map(t => t.path)).toEqual(['/a.md', '/b.md']);
    expect(s.areas.a1.active).toBe(1);
    expect(s.areas.a1.viewMode).toBe('editor');
    expect(s.areas.a1.split).toBe(40);
    expect(s.areas.a2.active).toBe(-1);
    expect(s.areas.a2.tabs[0].viewer).toBe('pdf');
  });

  it('normalizeSession: Version 1 (nur Angeheftete) wird umgesetzt', () => {
    const saved = {
      v: 1, tree: tree2, active: 'a1',
      areas: { a1: { zoom: 120, pinned: ['/a.md'], pinnedViewers: ['/t.xlsx'] }, a2: { pinned: [], pinnedViewers: [] } },
    };
    const s = normalizeSession(saved);
    expect(s.areas.a1.tabs.map(t => [t.path, t.pinned])).toEqual([['/a.md', true], ['/t.xlsx', true]]);
    expect(s.areas.a2.tabs).toEqual([]);
  });

  it('normalizeSession: ungueltige Eingaben', () => {
    expect(normalizeSession(null)).toBe(null);
    expect(normalizeSession({ v: 3, tree: leaf('a'), areas: {} })).toBe(null);
    expect(normalizeSession({ v: 2, tree: { type: 'x' }, areas: {} })).toBe(null);
    expect(normalizeSession({ v: 2, tree: leaf('a') })).toBe(null);
  });

  it('normalizeSession: unbekannter aktiver Bereich faellt auf den ersten', () => {
    const s = normalizeSession({ v: 2, tree: tree2, active: 'zz', areas: {} });
    expect(s.active).toBe('a1');
    expect(s.areas.a1.tabs).toEqual([]);
  });

  it('normalizeSession: aktiver Index ausserhalb der Liste', () => {
    const s = normalizeSession({ v: 2, tree: leaf('a1'), areas: { a1: { active: 5, tabs: [{ path: '/a' }] } } });
    expect(s.areas.a1.active).toBe(-1);
  });

  it('shouldPersistTab', () => {
    expect(shouldPersistTab({ meta: { path: '/a.md' } })).toBe(true);
    expect(shouldPersistTab({ meta: {}, dirty: true, draftId: 'd1' })).toBe(true);
    expect(shouldPersistTab({ meta: {}, dirty: false, draftId: 'd1' })).toBe(false);
    expect(shouldPersistTab({ meta: { viewer: 'sheet' }, dirty: true, draftId: 'd1' })).toBe(false);
    expect(shouldPersistTab(null)).toBe(false);
  });

  it('specFromTab uebernimmt alle Felder', () => {
    const spec = specFromTab(
      { name: 'a.md', meta: { path: '/a.md' }, pinned: true, group: 'red', zoom: 90, draftId: 'd9' },
      { cursor: 7, scroll: 120 },
    );
    expect(spec).toEqual({
      path: '/a.md', viewer: null, name: 'a.md', draftId: 'd9', pinned: true, group: 'red', zoom: 90, cursor: 7, scroll: 120,
    });
    expect(sanitizeTab(spec)).toEqual(spec);
  });
});
