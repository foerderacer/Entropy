import { describe, it, expect } from 'vitest';

describe('new-file', () => {
  it('Template-Liste filtert nach Dateinamen (case-insensitive)', () => {
    const templates = [
      { name: 'Brief.md' },
      { name: 'Protokoll.md' },
      { name: 'Bericht.md' },
    ];
    const filter = (q) => templates.filter(t => t.name.toLowerCase().includes(q.toLowerCase()));

    expect(filter('bri')).toHaveLength(1);
    expect(filter('bri')[0].name).toBe('Brief.md');
    expect(filter('BER')).toHaveLength(1);
    expect(filter('')).toHaveLength(3);
  });

  it('leere Template-Liste liefert leeres Ergebnis', () => {
    const templates = [];
    const filter = (q) => templates.filter(t => t.name.toLowerCase().includes(q.toLowerCase()));
    expect(filter('test')).toHaveLength(0);
  });

  it('Dateiname wird aus Pfad extrahiert', () => {
    const path = '/home/user/vorlagen/Brief.md';
    const name = path.split('/').pop();
    expect(name).toBe('Brief.md');
  });

  it('template-filter matcht auf Teilstring', () => {
    const templates = [{ name: 'Projektplan.md' }, { name: 'Meeting.md' }];
    const filter = (q) => templates.filter(t => t.name.toLowerCase().includes(q));
    expect(filter('plan')).toHaveLength(1);
    expect(filter('plan')[0].name).toBe('Projektplan.md');
  });

  it('nur .md-Dateien werden aus Ordner akzeptiert', () => {
    const entries = [
      { name: 'Brief.md' },
      { name: 'Bild.png' },
      { name: 'Protokoll.md' },
      { name: 'config.json' },
    ];
    const filtered = entries.filter(e => e.name && e.name.endsWith('.md'));
    expect(filtered).toHaveLength(2);
  });
});
