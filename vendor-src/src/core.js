// Bruecke zwischen der Rust-Oberflaeche (WASM) und den Fremdbibliotheken.
// Enthaelt KEINE App-Logik: nur Aufrufe in CodeMirror, KaTeX und highlight.js.
// Die gesamte Logik von Entropy liegt in Rust (crates/core, crates/ui).
import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection, Decoration, WidgetType } from '@codemirror/view';
import { EditorState, StateField } from '@codemirror/state';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { defaultKeymap, history, historyKeymap, indentWithTab, moveLineUp, moveLineDown, undo, redo } from '@codemirror/commands';
import { searchKeymap, highlightSelectionMatches, openSearchPanel, closeSearchPanel, searchPanelOpen } from '@codemirror/search';
import { syntaxHighlighting, defaultHighlightStyle, bracketMatching } from '@codemirror/language';
import katex from 'katex';
import hljs from 'highlight.js/lib/core';
import javascript from 'highlight.js/lib/languages/javascript';
import python from 'highlight.js/lib/languages/python';
import css from 'highlight.js/lib/languages/css';
import xml from 'highlight.js/lib/languages/xml';
import json from 'highlight.js/lib/languages/json';
import bash from 'highlight.js/lib/languages/bash';
import typescript from 'highlight.js/lib/languages/typescript';
import markdownLang from 'highlight.js/lib/languages/markdown';
import rust from 'highlight.js/lib/languages/rust';
import sql from 'highlight.js/lib/languages/sql';
import yaml from 'highlight.js/lib/languages/yaml';
import java from 'highlight.js/lib/languages/java';
import csharp from 'highlight.js/lib/languages/csharp';
import cpp from 'highlight.js/lib/languages/cpp';
import go from 'highlight.js/lib/languages/go';

// ---------- highlight.js (gleiche Sprachen wie Entropy 1.0.4) ----------
for (const [names, lang] of [
  [['javascript', 'js'], javascript], [['python', 'py'], python], [['css'], css],
  [['html', 'xml'], xml], [['json'], json], [['bash', 'sh'], bash],
  [['typescript', 'ts'], typescript], [['markdown', 'md'], markdownLang],
  [['rust', 'rs'], rust], [['sql'], sql], [['yaml', 'yml'], yaml], [['java'], java],
  [['csharp', 'cs'], csharp], [['cpp', 'c'], cpp], [['go'], go],
]) for (const n of names) hljs.registerLanguage(n, lang);

/** Wie renderer.js: highlight(str, lang) oder '' (dann escaped der Renderer selbst). */
function highlight(str, lang) {
  if (lang && hljs.getLanguage(lang)) {
    try { return hljs.highlight(str, { language: lang }).value; } catch { /* fallback */ }
  }
  return '';
}

// ---------- KaTeX ----------
function katexRender(tex, displayMode) {
  return katex.renderToString(tex, { displayMode: !!displayMode, throwOnError: false });
}

// ---------- CodeMirror ----------
// data-uri-fold: Dekoration (CodeMirror-intern). Die Beschriftung kommt aus Rust
// (logic::image_paths::short_data_label), eingetragen ueber setShortDataLabel.
let shortDataLabel = (head, len) => `${head},…(${len})`;
const MIN_PAYLOAD = 512;
const DATA_RE = new RegExp(
  `data:[A-Za-z0-9.+-]+/[A-Za-z0-9.+-]+(?:;[A-Za-z0-9=.+-]+)*;base64,[A-Za-z0-9+/=]{${MIN_PAYLOAD},}`, 'g');
class DataUriWidget extends WidgetType {
  constructor(label) { super(); this.label = label; }
  eq(other) { return other.label === this.label; }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-data-uri';
    el.textContent = this.label;
    el.title = 'Eingebettete Bilddaten (im Editor gekuerzt, die Datei bleibt unveraendert)';
    return el;
  }
  ignoreEvent() { return false; }
}
function scan(doc, from, to) {
  const out = [];
  let pos = from;
  while (pos <= to) {
    const line = doc.lineAt(pos);
    if (line.length >= MIN_PAYLOAD) {
      DATA_RE.lastIndex = 0;
      let m;
      while ((m = DATA_RE.exec(line.text))) {
        const comma = m[0].indexOf(',');
        const label = shortDataLabel(m[0].slice(0, comma), m[0].length - comma - 1);
        out.push(Decoration.replace({ widget: new DataUriWidget(label) })
          .range(line.from + m.index, line.from + m.index + m[0].length));
      }
    }
    if (line.to >= to) break;
    pos = line.to + 1;
  }
  return out;
}
const dataUriField = StateField.define({
  create(state) { return Decoration.set(scan(state.doc, 0, state.doc.length), true); },
  update(deco, tr) {
    if (!tr.docChanged) return deco;
    deco = deco.map(tr.changes);
    tr.changes.iterChangedRanges((_fa, _ta, fromB, toB) => {
      const doc = tr.state.doc;
      const from = doc.lineAt(fromB).from;
      const to = doc.lineAt(toB).to;
      deco = deco.update({ filter: (f, t) => t <= from || f >= to, add: scan(doc, from, to), sort: true });
    });
    return deco;
  },
  provide: f => [EditorView.decorations.from(f), EditorView.atomicRanges.of(view => view.state.field(f))],
});

const viewCallbacks = new WeakMap();
const updateListener = EditorView.updateListener.of((update) => {
  if (update.docChanged) viewCallbacks.get(update.view)?.(update.view);
});
const theme = EditorView.theme({
  '&': { height: '100%' },
  '.cm-scroller': { overflow: 'auto', fontFamily: "'JetBrains Mono', 'Fira Code', Consolas, monospace", fontSize: '0.9333em' },
  '.cm-content': { padding: '8px 0' },
  '.cm-line': { padding: '0 16px' },
});
const extensions = [
  lineNumbers(), highlightActiveLine(), drawSelection(), history(), bracketMatching(),
  highlightSelectionMatches(), syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
  markdown({ base: markdownLanguage }), EditorView.lineWrapping, [dataUriField],
  keymap.of([
    ...defaultKeymap, ...historyKeymap,
    ...searchKeymap.filter(k => k.key !== 'Mod-f'),
    indentWithTab,
    { key: 'Alt-Shift-ArrowUp', run: moveLineUp },
    { key: 'Alt-Shift-ArrowDown', run: moveLineDown },
  ]),
  updateListener, theme,
];

const target = (x) => x.state ? x.state : x; // View oder State
const cm = {
  makeState(doc, cursor) {
    const s = EditorState.create({ doc: doc ?? '', extensions });
    if (cursor == null) return s;
    return s.update({ selection: { anchor: Math.min(cursor, s.doc.length) } }).state;
  },
  createView(parent, onDocChanged) {
    const view = new EditorView({ state: cm.makeState(''), parent });
    if (onDocChanged) viewCallbacks.set(view, onDocChanged);
    return view;
  },
  setState(view, state) { view.setState(state); },
  getState(view) { return view.state; },
  docString(x) { return target(x).doc.toString(); },
  docLength(x) { return target(x).doc.length; },
  docLines(x) { return target(x).doc.lines; },
  sliceString(x, from, to) { return target(x).doc.sliceString(from, to); },
  /** { from, to, head, anchor } der Hauptauswahl */
  selection(x) { const m = target(x).selection.main; return { from: m.from, to: m.to, head: m.head, anchor: m.anchor }; },
  lineAt(x, pos) { const l = target(x).doc.lineAt(pos); return { number: l.number, from: l.from, to: l.to, text: l.text }; },
  line(x, n) { const l = target(x).doc.line(n); return { number: l.number, from: l.from, to: l.to, text: l.text }; },
  /**
   * spec: { changes?: {from,to?,insert}, selection?: {anchor, head?},
   *         scrollIntoView?: bool, scrollTo?: {pos, y, yMargin?} }
   */
  dispatch(view, spec) {
    const tr = {};
    if (spec.changes) tr.changes = spec.changes;
    if (spec.selection) tr.selection = spec.selection;
    if (spec.scrollIntoView) tr.scrollIntoView = true;
    if (spec.scrollTo) {
      const o = { y: spec.scrollTo.y || 'nearest' };
      if (spec.scrollTo.yMargin != null) o.yMargin = spec.scrollTo.yMargin;
      tr.effects = EditorView.scrollIntoView(spec.scrollTo.pos, o);
    }
    view.dispatch(tr);
  },
  undo(view) { return undo(view); },
  redo(view) { return redo(view); },
  moveLineUp(view) { return moveLineUp({ state: view.state, dispatch: view.dispatch.bind(view) }); },
  moveLineDown(view) { return moveLineDown({ state: view.state, dispatch: view.dispatch.bind(view) }); },
  /** Suche oeffnen bzw. schliessen (Strg+F) */
  searchToggle(view) {
    if (searchPanelOpen(view.state)) { closeSearchPanel(view); view.focus(); return false; }
    openSearchPanel(view); view.focus(); return true;
  },
  coordsAtPos(view, pos) { const c = view.coordsAtPos(pos); return c ? { top: c.top, bottom: c.bottom, left: c.left, right: c.right } : null; },
  lineBlockAtHeight(view, h) { const b = view.lineBlockAtHeight(h); return { from: b.from, to: b.to, top: b.top, height: b.height, bottom: b.bottom }; },
  lineBlockAt(view, pos) { const b = view.lineBlockAt(pos); return { from: b.from, to: b.to, top: b.top, height: b.height, bottom: b.bottom }; },
  scrollDOM(view) { return view.scrollDOM; },
  contentDOM(view) { return view.contentDOM; },
  dom(view) { return view.dom; },
  focus(view) { view.focus(); },
  hasFocus(view) { return view.hasFocus; },
  destroy(view) { view.destroy(); },
  requestMeasure(view) { view.requestMeasure(); },
  setShortDataLabel(fn) { shortDataLabel = fn; },
};

// ---------- Nachladen (Mermaid, pdf.js) ----------
const lazy = {};
function loadScript(name) {
  if (!lazy[name]) {
    lazy[name] = new Promise((resolve, reject) => {
      const s = document.createElement('script');
      s.src = `vendor/${name}.js`;
      s.onload = () => resolve(window.EntropyVendor[name]);
      s.onerror = () => { lazy[name] = null; reject(new Error(`${name} nicht ladbar`)); };
      document.head.appendChild(s);
    });
  }
  return lazy[name];
}

window.EntropyVendor = Object.assign(window.EntropyVendor || {}, {
  cm, highlight, katexRender,
  /** Promise auf das Mermaid-Modul (Lazy wie in renderer.js) */
  loadMermaid: () => loadScript('mermaid'),
  /** Promise auf das pdf.js-Modul */
  loadPdfjs: () => loadScript('pdfjs'),
});
