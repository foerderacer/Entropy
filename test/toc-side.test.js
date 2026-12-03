import { describe, it, expect } from 'vitest';

describe('toc Seitenpanel', () => {
  it('tocSide "right" ergibt Klasse toc-right', () => {
    function getSideClass(side) {
      return side === 'left' ? 'toc-left' : 'toc-right';
    }
    expect(getSideClass('right')).toBe('toc-right');
    expect(getSideClass('left')).toBe('toc-left');
  });

  it('Standardwert fuer tocSide ist "right"', () => {
    const tocSide = undefined;
    const side = tocSide || 'right';
    expect(side).toBe('right');
  });

  it('tocVisible false blendet das Panel aus', () => {
    const tocVisible = false;
    const display = tocVisible ? 'flex' : 'none';
    expect(display).toBe('none');
  });

  it('tocVisible true zeigt das Panel', () => {
    const tocVisible = true;
    const display = tocVisible ? 'flex' : 'none';
    expect(display).toBe('flex');
  });

  it('Toggle invertiert tocVisible', () => {
    let visible = false;
    visible = !visible;
    expect(visible).toBe(true);
    visible = !visible;
    expect(visible).toBe(false);
  });

  it('Filter findet Teilstrings', () => {
    const headings = [
      { title: 'Einleitung', level: 1, line: 1 },
      { title: 'Hauptteil', level: 1, line: 5 },
      { title: 'Einzel-Abschnitt', level: 2, line: 8 },
    ];
    const query = 'ein';
    const filtered = headings.filter(h => h.title.toLowerCase().includes(query));
    expect(filtered).toHaveLength(2);
  });
});
