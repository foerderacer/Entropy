import { describe, it, expect } from 'vitest';
import { buildPluginItems, PLUGIN_MENU_LABEL } from '../src/logic/menus.js';

const groups = [
  { label: 'Erweiterung A', items: [{ label: 'Eintrag 1', cmd: 'a' }, { type: 'separator' }, { label: 'Einstellungen', cmd: 'b' }] },
  { label: 'Erweiterung B', items: [{ label: 'Eintrag 3', cmd: 'c' }] },
];

describe('Menue Plugins', () => {
  it('heisst Plugins', () => {
    expect(PLUGIN_MENU_LABEL).toBe('Plugins');
  });

  it('bleibt ohne Erweiterungen leer', () => {
    expect(buildPluginItems([], 'flat')).toEqual([]);
    expect(buildPluginItems([], 'submenu')).toEqual([]);
  });

  it('flache Liste: Ueberschrift, eingerueckte Eintraege, Trennlinie zwischen Erweiterungen', () => {
    const items = buildPluginItems(groups, 'flat');
    expect(items[0]).toEqual({ type: 'heading', label: 'Erweiterung A' });
    expect(items[1]).toMatchObject({ label: 'Eintrag 1', cmd: 'a', indent: true });
    expect(items[2]).toEqual({ type: 'separator' });
    expect(items[4]).toEqual({ type: 'separator' });
    expect(items[5]).toEqual({ type: 'heading', label: 'Erweiterung B' });
  });

  it('Standard (ohne Einstellung) ist die flache Liste', () => {
    expect(buildPluginItems(groups, undefined)[0].type).toBe('heading');
  });

  it('Untermenues: je Erweiterung ein Eintrag mit Untermenue', () => {
    const items = buildPluginItems(groups, 'submenu');
    expect(items.map(i => i.label)).toEqual(['Erweiterung A', 'Erweiterung B']);
    expect(items[0].submenu).toBe(groups[0].items);
  });
});
