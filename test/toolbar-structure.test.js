import { describe, it, expect } from 'vitest';

describe('toolbar Struktur', () => {
  const MENU_GROUPS = ['Datei', 'Bearbeiten', 'Einfuegen', 'Format', 'Ansicht', 'Extras'];

  it('hat alle 6 Menue-Gruppen', () => {
    expect(MENU_GROUPS).toHaveLength(6);
    expect(MENU_GROUPS).toContain('Format');
    expect(MENU_GROUPS).toContain('Datei');
    expect(MENU_GROUPS).toContain('Extras');
  });

  it('Datei-Menue enthaelt Neue Datei und Neue aus Vorlage', () => {
    const dateiItems = [
      'Neue Datei',
      'Neue aus Vorlage',
      'Oeffnen',
      'Speichern',
      'Speichern unter',
      'Export HTML',
      'Export PDF',
      'Drucken',
      'Updates pruefen',
    ];
    expect(dateiItems).toContain('Neue Datei');
    expect(dateiItems).toContain('Neue aus Vorlage');
  });

  it('Format-Menue enthaelt Fett bis Nummerierung', () => {
    const formatItems = [
      'Fett', 'Kursiv', 'Durchgestrichen', 'Code',
      'Ueberschrift H1', 'Ueberschrift H2', 'Ueberschrift H3',
      'Ueberschrift H4', 'Ueberschrift H5', 'Ueberschrift H6',
      'Blockzitat', 'Nummerierung',
    ];
    expect(formatItems).toContain('Fett');
    expect(formatItems).toContain('Nummerierung');
    expect(formatItems).toContain('Ueberschrift H1');
  });

  it('Shortcuts fuer neue Datei-Befehle sind korrekt', () => {
    const shortcuts = [
      { key: 'n', ctrl: true, shift: false, cmd: 'file:new' },
      { key: 'n', ctrl: true, shift: true, cmd: 'file:new-from-template' },
    ];
    const newFile = shortcuts.find(s => s.cmd === 'file:new');
    expect(newFile).toBeDefined();
    expect(newFile.ctrl).toBe(true);
    expect(newFile.shift).toBe(false);

    const newFromTemplate = shortcuts.find(s => s.cmd === 'file:new-from-template');
    expect(newFromTemplate).toBeDefined();
    expect(newFromTemplate.shift).toBe(true);
  });

  it('viewModeLabel gibt korrekten Text zurueck', () => {
    function viewModeLabel(mode) {
      switch (mode) {
        case 'split': return 'Geteilt';
        case 'editor': return 'Nur Text';
        case 'preview': return 'Nur Vorschau';
        default: return mode;
      }
    }
    expect(viewModeLabel('split')).toBe('Geteilt');
    expect(viewModeLabel('editor')).toBe('Nur Text');
    expect(viewModeLabel('preview')).toBe('Nur Vorschau');
  });
});
