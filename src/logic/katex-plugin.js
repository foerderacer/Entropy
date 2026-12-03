// KaTeX-Plugin fuer markdown-it: Inline-Formeln ($...$) und Display-Formeln ($$...$$).
//
// Display-Formeln, wie in Pandoc, GitHub, Obsidian und Typora:
//   $$ a = b $$            einzeilig, ganze Zeile ist der Block
//   $$\n a = b\n$$         mehrzeilig, Block endet am naechsten $$
//   Text $$ a = b $$ Text  mitten im Absatz (als Display-Formel in eigener Zeile)
//
// Regeln zur Paarung:
//  - Ein Block endet am naechsten $$. Text ausserhalb eines Blocks ist nie Mathe.
//  - Ein mehrzeiliger Block endet spaetestens an einer Leerzeile. Fehlt bis dahin
//    das schliessende $$, wird nur dieser eine Block als Fehler angezeigt; alles
//    danach wird normal gelesen.

import katex from 'katex';

const DOLLAR = 0x24;

/** Index des naechsten unmaskierten `$$` ab `from`, sonst -1. `\$` zaehlt nicht. */
export function findDisplayClose(text, from = 0) {
  for (let i = from; i < text.length - 1; i++) {
    const c = text[i];
    if (c === '\\') { i++; continue; }
    if (c === '$' && text[i + 1] === '$') return i;
  }
  return -1;
}

/**
 * Sucht ab startLine einen Display-Block.
 * Gibt null zurueck, wenn dort keiner beginnt, sonst
 *  { content, last, error }  last = letzte belegte Zeile, error = Text bei Fehler.
 */
export function matchMathBlock(state, startLine, endLine) {
  if (state.sCount[startLine] - state.blkIndent >= 4) return null;
  const first = state.bMarks[startLine] + state.tShift[startLine];
  const firstMax = state.eMarks[startLine];
  if (state.src.charCodeAt(first) !== DOLLAR || state.src.charCodeAt(first + 1) !== DOLLAR) return null;

  const firstText = state.src.slice(first + 2, firstMax);

  // einzeilig: $$ ... $$
  const sameLine = findDisplayClose(firstText);
  if (sameLine >= 0) {
    if (firstText.slice(sameLine + 2).trim()) return null; // Text dahinter: Absatz mit Inline-Formel
    const content = firstText.slice(0, sameLine).trim();
    if (!content) return null;
    return { content, last: startLine };
  }

  // mehrzeilig: bis zum naechsten $$, hoechstens bis zur Leerzeile
  const parts = [firstText];
  let last = startLine;
  for (let line = startLine + 1; line < endLine; line++) {
    if (state.isEmpty(line) || state.sCount[line] < state.blkIndent) break;
    const from = state.bMarks[line] + state.tShift[line];
    const text = state.src.slice(from, state.eMarks[line]);
    const close = findDisplayClose(text);
    if (close >= 0) {
      if (text.slice(close + 2).trim()) return null; // Text hinter dem Schluss: Absatz-Regel uebernimmt
      parts.push(text.slice(0, close));
      return { content: parts.join('\n').trim(), last: line };
    }
    parts.push(text);
    last = line;
  }
  return { content: parts.join('\n').trim(), last, error: 'Display-Formel ohne schliessendes $$' };
}

function renderDisplay(content) {
  return katex.renderToString(content, { displayMode: true, throwOnError: false });
}

export function katexPlugin(md) {
  const esc = md.utils.escapeHtml;

  // $$ ... $$ innerhalb eines Absatzes (auch ueber Zeilen des Absatzes hinweg)
  md.inline.ruler.after('escape', 'math_display_inline', (state, silent) => {
    if (state.src.charCodeAt(state.pos) !== DOLLAR || state.src.charCodeAt(state.pos + 1) !== DOLLAR) return false;
    const start = state.pos + 2;
    const close = findDisplayClose(state.src.slice(start, state.posMax));
    const content = close >= 0 ? state.src.slice(start, start + close).trim() : '';
    if (close < 0 || !content) {
      // unpaariges $$ bleibt Text und paart sich nicht mit einem spaeteren einzelnen $
      if (!silent) state.pending += '$$';
      state.pos += 2;
      return true;
    }
    if (!silent) {
      const token = state.push('math_display_inline', 'math', 0);
      token.content = content;
      token.markup = '$$';
    }
    state.pos = start + close + 2;
    return true;
  });

  md.inline.ruler.after('math_display_inline', 'math_inline', (state, silent) => {
    if (state.src[state.pos] !== '$') return false;
    if (state.src[state.pos + 1] === '$') return false;

    const start = state.pos + 1;
    let end = start;
    while (end < state.posMax) {
      if (state.src[end] === '$' && state.src[end - 1] !== '\\') break;
      end++;
    }
    if (end >= state.posMax) return false;

    if (!silent) {
      const token = state.push('math_inline', 'math', 0);
      token.content = state.src.slice(start, end);
      token.markup = '$';
    }
    state.pos = end + 1;
    return true;
  });

  md.block.ruler.after('blockquote', 'math_block', (state, startLine, endLine, silent) => {
    const m = matchMathBlock(state, startLine, endLine);
    if (!m) return false;
    // Ein Absatz darf nur von einem vollstaendigen Block unterbrochen werden
    if (silent) return !m.error;

    const token = state.push(m.error ? 'math_block_error' : 'math_block', 'math', 0);
    token.content = m.content;
    token.map = [startLine, m.last + 1];
    token.markup = '$$';
    if (m.error) token.info = m.error;
    state.line = m.last + 1;
    return true;
  }, { alt: ['paragraph', 'reference', 'blockquote', 'list'] });

  md.renderer.rules.math_inline = (tokens, idx) => {
    try {
      return katex.renderToString(tokens[idx].content, { throwOnError: false });
    } catch {
      return `<code>${esc(tokens[idx].content)}</code>`;
    }
  };

  md.renderer.rules.math_display_inline = (tokens, idx) => {
    try {
      return `<span class="math-display-inline">${renderDisplay(tokens[idx].content)}</span>`;
    } catch {
      return `<code>${esc(tokens[idx].content)}</code>`;
    }
  };

  const lineAttrs = (token) => (token.map
    ? ` data-line-start="${token.map[0]}" data-line-end="${token.map[1]}"`
    : '');

  md.renderer.rules.math_block = (tokens, idx) => {
    const token = tokens[idx];
    try {
      return `<div class="katex-display math-block"${lineAttrs(token)}>${katex.renderToString(token.content, { displayMode: true, throwOnError: false })}</div>\n`;
    } catch {
      return `<pre${lineAttrs(token)}><code>${esc(token.content)}</code></pre>\n`;
    }
  };

  md.renderer.rules.math_block_error = (tokens, idx) => {
    const token = tokens[idx];
    return `<div class="math-error"${lineAttrs(token)}><span class="katex-error">${esc(token.info)}</span><pre><code>$$${esc(token.content)}</code></pre></div>\n`;
  };
}
