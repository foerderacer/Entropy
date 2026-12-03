import { describe, it, expect } from 'vitest';

function generateTable(numRows, numCols, align) {
  const sep = align === 'center' ? ':---:' : align === 'right' ? '---:' : '---';
  const header = '| ' + Array.from({ length: numCols }, (_, i) => `Spalte ${i + 1}`).join(' | ') + ' |';
  const divider = '| ' + Array.from({ length: numCols }, () => sep).join(' | ') + ' |';
  const dataRows = Array.from({ length: numRows - 1 }, () =>
    '| ' + Array.from({ length: numCols }, () => '   ').join(' | ') + ' |'
  );
  return '\n' + [header, divider, ...dataRows].join('\n') + '\n';
}

describe('table-wizard', () => {
  it('erzeugt 3x3 Tabelle mit Ueberschrift und Trennlinie', () => {
    const table = generateTable(3, 3, 'left');
    const lines = table.trim().split('\n');
    expect(lines).toHaveLength(4);
    expect(lines[0]).toContain('Spalte 1');
    expect(lines[0]).toContain('Spalte 3');
    expect(lines[1]).toContain('---');
  });

  it('erzeugt zentrierte Ausrichtung', () => {
    const table = generateTable(2, 2, 'center');
    expect(table).toContain(':---:');
  });

  it('erzeugt rechtsbuendige Ausrichtung', () => {
    const table = generateTable(2, 2, 'right');
    expect(table).toContain('---:');
    expect(table).not.toContain(':---:');
  });

  it('erzeugt korrekte Anzahl Datenzeilen', () => {
    const table = generateTable(5, 2, 'left');
    const lines = table.trim().split('\n');
    expect(lines).toHaveLength(6);
  });

  it('1x1 Tabelle hat keine Datenzeilen', () => {
    const table = generateTable(1, 1, 'left');
    const lines = table.trim().split('\n');
    expect(lines).toHaveLength(2);
  });

  it('10x10 Tabelle hat korrekte Dimensionen', () => {
    const table = generateTable(10, 10, 'left');
    const lines = table.trim().split('\n');
    expect(lines).toHaveLength(11);
    const cols = lines[0].split('|').filter(s => s.trim().length > 0);
    expect(cols).toHaveLength(10);
  });
});
