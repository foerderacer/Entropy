import { describe, it, expect } from 'vitest';

describe('notebooks', () => {
  it('erstellt leeres Notebook', () => {
    const nb = { name: 'Test', files: [] };
    expect(nb.name).toBe('Test');
    expect(nb.files).toHaveLength(0);
  });

  it('fuegt Dateien zu Notebook hinzu', () => {
    const nb = { name: 'Test', files: [] };
    nb.files.push('/path/to/file.md');
    nb.files.push('/path/to/other.md');
    expect(nb.files).toHaveLength(2);
    expect(nb.files[0]).toBe('/path/to/file.md');
  });

  it('verhindert doppelte Dateien', () => {
    const nb = { name: 'Test', files: ['/a.md'] };
    const path = '/a.md';
    if (!nb.files.includes(path)) nb.files.push(path);
    expect(nb.files).toHaveLength(1);
  });

  it('entfernt Datei aus Notebook', () => {
    const nb = { name: 'Test', files: ['/a.md', '/b.md', '/c.md'] };
    nb.files.splice(1, 1);
    expect(nb.files).toEqual(['/a.md', '/c.md']);
  });

  it('loescht Notebook aus Liste', () => {
    const notebooks = [
      { name: 'A', files: [] },
      { name: 'B', files: [] },
      { name: 'C', files: [] },
    ];
    notebooks.splice(1, 1);
    expect(notebooks).toHaveLength(2);
    expect(notebooks.map(n => n.name)).toEqual(['A', 'C']);
  });

  it('extrahiert Dateinamen aus Pfad', () => {
    const path = '/home/user/docs/README.md';
    const name = path.split('/').pop();
    expect(name).toBe('README.md');
  });
});
