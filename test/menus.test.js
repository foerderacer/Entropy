import { describe, it, expect } from 'vitest';
import { GLOBAL_MENUS, MD_MENUS, isMdOnlyCommand } from '../src/logic/menus.js';

const cmds = (groups) => groups.flatMap(g => g.items.filter(i => i.cmd).map(i => i.cmd));

describe('Menueaufteilung', () => {
  it('oben bleiben Datei, Ansicht und Extras', () => {
    expect(GLOBAL_MENUS.map(g => g.label)).toEqual(['Datei', 'Ansicht', 'Extras']);
  });

  it('Markdown-Kopfzeile hat Bearbeiten, Einfuegen, Format, Ansicht und Dokument', () => {
    expect(MD_MENUS.map(g => g.label)).toEqual(['Bearbeiten', 'Einfuegen', 'Format', 'Ansicht', 'Dokument']);
  });

  it('kein Befehl steht in beiden Menues', () => {
    const global = new Set(cmds(GLOBAL_MENUS));
    expect(cmds(MD_MENUS).filter(c => global.has(c))).toEqual([]);
  });

  it('alle bisherigen Menuebefehle sind weiter erreichbar', () => {
    const all = new Set([...cmds(GLOBAL_MENUS), ...cmds(MD_MENUS)]);
    for (const c of [
      'file:new', 'file:new-from-template', 'file:open', 'file:save', 'file:save-as', 'export:html', 'export:pdf',
      'file:print', 'update:check', 'editor:undo', 'editor:redo', 'search:toggle', 'table:wizard', 'formula:open',
      'footnote:insert', 'format:bold', 'format:heading-h6', 'view:cycle-mode', 'theme:open-settings', 'zoom:in', 'toc:toggle',
      'history:back', 'doc:go-up', 'settings:open-window', 'notebooks:toggle', 'excel:import',
      'tutorial:open',
    ]) expect(all.has(c), c).toBe(true);
  });

  it('Dateiliste ist entfernt, Speichern unter steht unter Datei', () => {
    const all = [...cmds(GLOBAL_MENUS), ...cmds(MD_MENUS)];
    expect(all).not.toContain('file-tree:toggle');
    expect(cmds([GLOBAL_MENUS[0]])).toContain('file:save-as');
    expect(cmds(MD_MENUS)).not.toContain('file:save-as');
  });

  it('erkennt Markdown-Befehle fuer die Kuerzel-Sperre', () => {
    expect(isMdOnlyCommand('format:bold')).toBe(true);
    expect(isMdOnlyCommand('export:pdf')).toBe(true);
    expect(isMdOnlyCommand('zoom:panel-in')).toBe(true);
    expect(isMdOnlyCommand('file:save')).toBe(false);
    expect(isMdOnlyCommand('theme:open-settings')).toBe(false);
  });
});
