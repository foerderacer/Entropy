import { describe, it, expect } from 'vitest';
import { renderMarkdown } from '../src/modules/renderer.js';

describe('HTML-Export Inhalt', () => {
  it('renderMarkdown erzeugt valides HTML mit data-line', () => {
    const html = renderMarkdown('# Test\n\nAbsatz');
    expect(html).toContain('<h1');
    expect(html).toContain('data-line-start');
    expect(html).toContain('Test');
    expect(html).toContain('Absatz');
  });

  it('rendert Kontrollkaestchen als input', () => {
    const html = renderMarkdown('- [ ] offen\n- [x] erledigt');
    expect(html).toContain('type="checkbox"');
    expect(html).toContain('checked');
  });

  it('rendert inline KaTeX in Ausgabe', () => {
    const html = renderMarkdown('$x^2$');
    expect(html).toContain('katex');
  });

  it('rendert Code mit Highlighting in Ausgabe', () => {
    const html = renderMarkdown('```js\nconst x = 1;\n```');
    expect(html).toContain('hljs-');
  });
});
