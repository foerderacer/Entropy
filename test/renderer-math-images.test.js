import { describe, it, expect } from 'vitest';
import { renderMarkdown, validateLink } from '../src/modules/renderer.js';
import { bigDataStore } from '../src/logic/image-paths.js';

// Zaehlt Display-Formeln: Bloecke (div.math-block) plus Formeln im Absatz
// KaTeX markiert Formelfehler rot (#cc0000) bzw. mit katex-error
const ERR = /katex-error|#cc0000/;
const displays = (html) => (html.match(/math-block|math-display-inline/g) || []).length;

describe('Display-Math: Paarung', () => {
  it('einzeilige Formel wird Block', () => {
    const html = renderMarkdown('$$a = b + c$$');
    expect(displays(html)).toBe(1);
    expect(html).not.toMatch(ERR);
  });

  it('einzeilig mit Leerzeichen innen', () => {
    const html = renderMarkdown('$$   a = b   $$');
    expect(displays(html)).toBe(1);
    expect(html).not.toMatch(ERR);
  });

  it('mehrzeilig gleich wie einzeilig', () => {
    const one = renderMarkdown('$$g = h \\cdot i$$');
    const multi = renderMarkdown('$$\ng = h \\cdot i\n$$');
    const strip = (h) => h.replace(/ data-line-(start|end)="\d+"/g, '');
    expect(strip(multi)).toBe(strip(one));
  });

  it('Referenzfall: einzeilig, Zwischentext, einzeilig, mehrzeilig', () => {
    const md = [
      'Formel einzeilig:', '',
      '$$a = b + c$$', '',
      'Zwischentext, normaler Absatz mit $x_0$ inline.', '',
      '$$d = \\frac{e}{f}$$', '',
      'Noch ein Absatz.', '',
      'Formel mehrzeilig:', '',
      '$$', 'g = h \\cdot i', '$$',
    ].join('\n');
    const html = renderMarkdown(md);
    expect(displays(html)).toBe(3);
    expect(html).not.toMatch(ERR);
    expect(html).toMatch(/<p[^>]*>Zwischentext, normaler Absatz mit <span class="katex">/);
    expect(html).toContain('Noch ein Absatz.');
    // Zwischentext steht nicht innerhalb eines Display-Blocks
    expect(html).not.toMatch(/katex-display[^>]*>(?:(?!<\/div>).)*Zwischentext/s);
  });

  it('Pfad-Formel aus dem Gutachten (\\bar, {,})', () => {
    const html = renderMarkdown('$$P_{max} = 0{,}25\\cdot v_0 \\cdot \\bar F_0$$');
    expect(displays(html)).toBe(1);
    expect(html).not.toMatch(ERR);
  });

  it('mehrere Bloecke direkt hintereinander', () => {
    const html = renderMarkdown('$$a=1$$\n$$b=2$$\n$$c=3$$');
    expect(displays(html)).toBe(3);
    expect(html).not.toMatch(ERR);
  });

  it('mehrzeiliger Block gefolgt von einzeiligem', () => {
    const html = renderMarkdown('$$\na=1\n$$\n\n$$b=2$$');
    expect(displays(html)).toBe(2);
  });

  it('Block unterbricht einen Absatz', () => {
    const html = renderMarkdown('Text davor\n$$a=1$$\nText danach');
    expect(displays(html)).toBe(1);
    expect(html).toContain('Text davor');
    expect(html).toContain('Text danach');
  });

  it('$$ ... $$ mitten im Absatz', () => {
    const html = renderMarkdown('Vorher $$a=1$$ nachher.');
    expect(displays(html)).toBe(1);
    expect(html).toContain('Vorher');
    expect(html).toContain('nachher.');
  });

  it('Block mit Text dahinter: Absatz mit Display-Formel, nichts geht verloren', () => {
    const html = renderMarkdown('$$a=1$$ und weiter');
    expect(displays(html)).toBe(1);
    expect(html).toContain('und weiter');
  });

  it('data-line-Attribute passen zu den Quellzeilen', () => {
    const html = renderMarkdown('Text\n\n$$\na\n$$\n\n$$b$$');
    expect(html).toContain('data-line-start="2" data-line-end="5"');
    expect(html).toContain('data-line-start="6" data-line-end="7"');
  });

  it('Formel in einer Liste und einem Zitat', () => {
    expect(displays(renderMarkdown('- Punkt\n\n  $$a=1$$'))).toBe(1);
    expect(displays(renderMarkdown('> $$a=1$$'))).toBe(1);
  });

  it('$$ in Codebloecken bleibt Code', () => {
    const html = renderMarkdown('```\n$$a$$\n```');
    expect(html).not.toContain('katex');
  });

  it('Inline-Mathe bleibt unveraendert', () => {
    const html = renderMarkdown('Text $x_0$ und $y$.');
    expect((html.match(/class="katex"/g) || []).length).toBe(2);
  });
});

describe('Display-Math: Fehler bleiben lokal', () => {
  it('ungueltige Formel erzeugt nur dort einen Fehler', () => {
    const html = renderMarkdown('$$a=1$$\n\n$$ \\foo $$\n\n$$c=3$$');
    expect(displays(html)).toBe(3);
    const blocks = html.split('<div class="katex-display math-block"').slice(1);
    expect(blocks.map(b => ERR.test(b))).toEqual([false, true, false]);
  });

  it('unpaariges $$ markiert nur diesen Block, der Rest bleibt Mathe/Text', () => {
    const md = '$$\nx = 1\n\nNormaler Absatz.\n\n$$b=2$$\n\n$$\nc=3\n$$\n\nSchluss.';
    const html = renderMarkdown(md);
    expect(html).toContain('math-error');
    expect((html.match(/math-error/g) || []).length).toBe(1);
    expect(displays(html)).toBe(2);
    expect(html).toContain('<p data-line-start="3" data-line-end="4">Normaler Absatz.</p>');
    expect(html).toContain('Schluss.');
  });

  it('unpaariges $$ am Dokumentende', () => {
    const html = renderMarkdown('Text\n\n$$\na = 1');
    expect(html).toContain('math-error');
    expect(html).toContain('Text');
  });

  it('Text zwischen zwei Formeln wird nie Mathe (Fehlerbild "um eins verschoben")', () => {
    const md = '$$a=1$$\n\nZwischentext mit Wörtern.\n\n$$b=2$$';
    const html = renderMarkdown(md);
    expect(html).not.toMatch(ERR);
    expect(html).toMatch(/<p[^>]*>Zwischentext mit Wörtern\.<\/p>/);
  });

  it('HTML im Fehlerblock wird escaped', () => {
    const html = renderMarkdown('$$\n<b>x</b>');
    expect(html).not.toContain('<b>x</b>');
  });
});

describe('Bilder in der Vorschau', () => {
  const prev = (md) => renderMarkdown(md, { preview: true });

  it('relativer Pfad wird zu data-entropy-src ohne src', () => {
    const html = prev('![a](test.png)');
    expect(html).toContain('data-entropy-src="test.png"');
    expect(html).not.toMatch(/\ssrc=/);
  });

  it('./ und absolut', () => {
    expect(prev('![b](./test.png)')).toContain('data-entropy-src="./test.png"');
    expect(prev('![c](/a/b/test.png)')).toContain('data-entropy-src="/a/b/test.png"');
  });

  it('file:// wird als Bild geparst (nicht als Text)', () => {
    const html = prev('![d](file:///a/b/test.png)');
    expect(html).toContain('<img');
    expect(html).toContain('data-entropy-src="file:///a/b/test.png"');
    expect(html).not.toContain('![d]');
  });

  it('Leerzeichen als %20 und in spitzen Klammern', () => {
    expect(prev('![a](my%20file.png)')).toContain('data-entropy-src="my%20file.png"');
    expect(prev('![a](<my file.png>)')).toContain('data-entropy-src="my%20file.png"');
  });

  it('Reference-Style mit Pfad', () => {
    const html = prev('5 Reference: ![e][t]\n\n[t]: test.png');
    expect(html).toContain('data-entropy-src="test.png"');
    expect(html).toContain('alt="e"');
  });

  it('Reference-Style mit data-URI', () => {
    const uri = 'data:image/png;base64,' + 'A'.repeat(4000);
    const html = prev('![e][t]\n\n[t]: ' + uri);
    expect(html).toContain('<img');
    expect(html).toMatch(/data-entropy-data="[a-z0-9-]+"/);
    expect(html.length).toBeLessThan(500);
  });

  it('kleine data-URI bleibt als src', () => {
    const html = prev('![x](data:image/png;base64,iVBORw0KGgo=)');
    expect(html).toContain('src="data:image/png;base64,iVBORw0KGgo="');
  });

  it('grosse data-URI landet im Store, nicht im HTML', () => {
    const uri = 'data:image/png;base64,' + 'B'.repeat(150000);
    const html = prev('Text ![x](' + uri + ') Ende');
    expect(html.length).toBeLessThan(500);
    const id = /data-entropy-data="([^"]+)"/.exec(html)[1];
    expect(bigDataStore.get(id)).toBe(uri);
  });

  it('http(s) bleibt src', () => {
    expect(prev('![x](https://a.de/b.png)')).toContain('src="https://a.de/b.png"');
  });

  it('ohne preview bleibt alles wie bisher (Export)', () => {
    const html = renderMarkdown('![x](test.png)');
    expect(html).toContain('src="test.png"');
    expect(html).not.toContain('data-entropy');
  });

  it('data-line-Attribute bleiben am Bild', () => {
    expect(prev('Text\n\n![x](t.png)')).toMatch(/data-line-start="2"/);
  });
});

describe('validateLink', () => {
  it('erlaubt file: und Bild-data, sperrt Skripte', () => {
    expect(validateLink('file:///a/b.png')).toBe(true);
    expect(validateLink('data:image/png;base64,AAAA')).toBe(true);
    expect(validateLink('javascript:alert(1)')).toBe(false);
    expect(validateLink('JavaScript:alert(1)')).toBe(false);
    expect(validateLink('data:text/html;base64,AAAA')).toBe(false);
    expect(validateLink('data:image/svg+xml;base64,AAAA')).toBe(false);
  });
});
