import { describe, it, expect, vi } from 'vitest';

vi.mock('../src/command-bus.js', () => ({
  execute: vi.fn(),
  has: vi.fn(() => true),
  register: vi.fn(),
}));

vi.mock('../src/modules/insert-helpers.js', () => ({
  openImageWizard: vi.fn(),
  openLinkWizard: vi.fn(),
}));

import { detectContext, buildMenuItems } from '../src/modules/context-menu.js';

function makeTarget(tag, attrs = {}, parentTag = null) {
  const el = { tagName: tag.toUpperCase(), ...attrs };
  el.closest = (selector) => {
    const tagMatch = selector.match(/^([a-z]+)/i)?.[1]?.toUpperCase();
    const attrMatch = selector.match(/\[([^\]]+)\]/)?.[1];
    if (attrMatch) {
      const [attrName, attrVal] = attrMatch.split('=').map(s => s.replace(/"/g, ''));
      if (el.tagName === tagMatch || !tagMatch) {
        if (attrVal ? el[attrName] === attrVal : el[attrName] !== undefined) return el;
      }
      if (el.type && selector.includes(`type="${el.type}"`)) return el;
    }
    if (tagMatch && el.tagName === tagMatch) return el;
    if (parentTag && tagMatch === parentTag.toUpperCase()) return { tagName: parentTag.toUpperCase() };
    return null;
  };
  return el;
}

describe('detectContext', () => {
  it('gibt editor zurueck wenn nicht in Preview', () => {
    expect(detectContext({}, false)).toEqual({ type: 'editor' });
  });

  it('gibt preview zurueck fuer unbekanntes Element in Preview', () => {
    const el = makeTarget('p');
    const ctx = detectContext(el, true);
    expect(ctx.type).toBe('preview');
  });

  it('erkennt checkbox (unchecked)', () => {
    const el = { tagName: 'INPUT', type: 'checkbox', checked: false };
    el.closest = (sel) => sel.includes('checkbox') ? el : null;
    const ctx = detectContext(el, true);
    expect(ctx.type).toBe('checkbox');
    expect(ctx.checked).toBe(false);
  });

  it('erkennt checkbox (checked)', () => {
    const el = { tagName: 'INPUT', type: 'checkbox', checked: true };
    el.closest = (sel) => sel.includes('checkbox') ? el : null;
    const ctx = detectContext(el, true);
    expect(ctx.checked).toBe(true);
  });

  it('erkennt Link mit href', () => {
    const el = { tagName: 'A', textContent: 'Test' };
    el.getAttribute = (k) => k === 'href' ? 'https://example.com' : null;
    el.closest = (sel) => sel === 'a' ? el : null;
    const ctx = detectContext(el, true);
    expect(ctx.type).toBe('link');
    expect(ctx.href).toBe('https://example.com');
  });

  it('erkennt Code-Block (pre)', () => {
    const pre = { tagName: 'PRE' };
    const el = { tagName: 'CODE' };
    el.closest = (sel) => sel === 'pre' ? pre : null;
    const ctx = detectContext(el, true);
    expect(ctx.type).toBe('code');
    expect(ctx.el).toBe(pre);
  });

  it('erkennt Tabelle', () => {
    const table = { tagName: 'TABLE' };
    const el = { tagName: 'TD' };
    el.closest = (sel) => {
      if (sel === 'pre') return null;
      if (sel === 'table') return table;
      if (sel.includes('checkbox') || sel === 'a') return null;
      return null;
    };
    const ctx = detectContext(el, true);
    expect(ctx.type).toBe('table');
  });
});

describe('buildMenuItems', () => {
  it('enthaelt Basis-Eintraege fuer editor-Kontext', () => {
    const items = buildMenuItems({ type: 'editor' });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Ausschneiden');
    expect(labels).toContain('Kopieren');
    expect(labels).toContain('Einfuegen');
    expect(labels).toContain('Bild einfuegen');
    expect(labels).toContain('Link einfuegen');
    expect(labels).toContain('Bild aus Zwischenablage');
  });

  it('enthaelt Trenner zwischen Basis und Insert', () => {
    const items = buildMenuItems({ type: 'editor' });
    const separators = items.filter(i => i.type === 'separator');
    expect(separators.length).toBeGreaterThanOrEqual(1);
  });

  it('fuegt Abhaken fuer unchecked Checkbox hinzu', () => {
    const items = buildMenuItems({ type: 'checkbox', checked: false, el: {} });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Abhaken');
    expect(labels).not.toContain('Abhaken rueckgaengig');
  });

  it('fuegt Abhaken rueckgaengig fuer checked Checkbox hinzu', () => {
    const items = buildMenuItems({ type: 'checkbox', checked: true, el: {} });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Abhaken rueckgaengig');
    expect(labels).not.toContain('Abhaken');
  });

  it('fuegt Link-Aktionen hinzu', () => {
    const items = buildMenuItems({ type: 'link', href: 'https://example.com', text: 'Test' });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Link oeffnen');
    expect(labels).toContain('Link kopieren');
  });

  it('fuegt Inhalt kopieren fuer Code-Block hinzu', () => {
    const items = buildMenuItems({ type: 'code', el: { textContent: 'code', querySelector: () => null } });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Inhalt kopieren');
  });

  it('fuegt Tabellen-Aktionen hinzu', () => {
    const items = buildMenuItems({ type: 'table', el: {} });
    const labels = items.filter(i => !i.type).map(i => i.label);
    expect(labels).toContain('Zeile einfuegen');
    expect(labels).toContain('Tabelle loeschen');
  });

  it('link-Kontext hat mindestens 2 Trenner', () => {
    const items = buildMenuItems({ type: 'link', href: '', text: '' });
    const separators = items.filter(i => i.type === 'separator');
    expect(separators.length).toBeGreaterThanOrEqual(2);
  });
});
