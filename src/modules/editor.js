import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection } from '@codemirror/view';
import { EditorState } from '@codemirror/state';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { defaultKeymap, history, historyKeymap, indentWithTab, moveLineUp, moveLineDown, undo, redo } from '@codemirror/commands';
import { searchKeymap, highlightSelectionMatches, openSearchPanel, closeSearchPanel, searchPanelOpen } from '@codemirror/search';
import { syntaxHighlighting, defaultHighlightStyle, bracketMatching } from '@codemirror/language';
import { register } from '../command-bus.js';
import { dataUriFold } from './data-uri-fold.js';
import { getActiveArea } from './area-registry.js';
import { alignPreviewToLine } from './sync-scroll.js';

// ---------- Editor eines Datei-Bereichs ----------

// Jeder Bereich hat einen EditorView, jeder Reiter einen eigenen EditorState
// (Rueckgaengig-Verlauf, Auswahl). Die Erweiterungen sind fuer alle gleich und
// kennen keinen Bereich: der Listener findet ihn ueber den View. So kann ein Reiter
// samt State in einen anderen Bereich wandern.
const viewToArea = new WeakMap();

const updateListener = EditorView.updateListener.of((update) => {
  if (update.docChanged) viewToArea.get(update.view)?.onDocChanged?.(update);
});

const theme = EditorView.theme({
  '&': { height: '100%' },
  '.cm-scroller': { overflow: 'auto', fontFamily: "'JetBrains Mono', 'Fira Code', Consolas, monospace", fontSize: '0.9333em' },
  '.cm-content': { padding: '8px 0' },
  '.cm-line': { padding: '0 16px' },
});

const extensions = [
  lineNumbers(),
  highlightActiveLine(),
  drawSelection(),
  history(),
  bracketMatching(),
  highlightSelectionMatches(),
  syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
  markdown({ base: markdownLanguage }),
  EditorView.lineWrapping,
  dataUriFold,
  keymap.of([
    ...defaultKeymap,
    ...historyKeymap,
    // Strg+F schaltet ueber den Befehl search:toggle um (oeffnen und schliessen); der
    // Editor selbst soll es nicht noch einmal oeffnen.
    ...searchKeymap.filter(k => k.key !== 'Mod-f'),
    indentWithTab,
    { key: 'Alt-Shift-ArrowUp', run: moveLineUp },
    { key: 'Alt-Shift-ArrowDown', run: moveLineDown },
  ]),
  updateListener,
  theme,
];

const makeState = (doc = '') => EditorState.create({ doc, extensions });

/**
 * Legt den Editor in area.editorPane an. area.onDocChanged wird bei jeder
 * Aenderung des Textes aufgerufen (nicht bei setState).
 */
export function createEditor(area) {
  const view = new EditorView({ state: makeState(''), parent: area.editorPane });
  viewToArea.set(view, area);
  area.view = view;
  area.makeEditorState = makeState;
  area.toggleCheckbox = (line) => toggleCheckboxIn(view, line);
  // Klick in die Vorschau: Cursor an den Anfang der Zeile, Editor bekommt den Fokus.
  // Es wird nicht gescrollt (die Vorschau bewegt den Editor nicht).
  area.placeCursorAtLine = (line) => {
    const doc = view.state.doc;
    const pos = doc.line(Math.max(1, Math.min(line + 1, doc.lines))).from;
    // Liegt die Stelle ausserhalb des sichtbaren Editors, wird sie in die Mitte geholt.
    // Die Vorschau bleibt dabei stehen (sonst springt sie unter dem Mauszeiger weg).
    const coords = view.coordsAtPos(pos);
    const box = view.scrollDOM.getBoundingClientRect();
    const hidden = !coords || coords.top < box.top || coords.bottom > box.bottom;
    if (hidden) area.holdSyncUntil = Date.now() + 600;
    view.dispatch({
      selection: { anchor: pos },
      effects: hidden ? EditorView.scrollIntoView(pos, { y: 'center' }) : [],
    });
    if (view.dom.offsetParent) view.focus();
  };
  return view;
}

// ---------- Befehle (wirken auf den aktiven Bereich) ----------

const V = () => {
  const v = getActiveArea()?.view;
  if (!v) throw new Error('Kein Editor aktiv');
  return v;
};

export function toggleCheckboxIn(view, line) {
  const doc = view.state.doc;
  if (line < 0 || line >= doc.lines) return;
  const lineObj = doc.line(line + 1);
  const text = lineObj.text;

  let newText;
  if (/^\s*[-*+]\s+\[x\]/i.test(text)) {
    newText = text.replace(/\[x\]/i, '[ ]');
  } else if (/^\s*[-*+]\s+\[ \]/.test(text)) {
    newText = text.replace('[ ]', '[x]');
  } else {
    return;
  }
  view.dispatch({ changes: { from: lineObj.from, to: lineObj.to, insert: newText } });
}

export function initEditorCommands() {
  register('editor:set-content', async (content) => {
    const view = V();
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: content } });
  });

  register('editor:get-content', async () => V().state.doc.toString());

  register('editor:toggle-checkbox', async (line) => toggleCheckboxIn(V(), line));

  // atTop: die Zeile steht danach am oberen Rand von Editor und Vorschau (Klick im Content)
  register('editor:goto-line', async (line, atTop = false) => {
    const area = getActiveArea();
    const view = V();
    const doc = view.state.doc;
    const lineNum = Math.max(1, Math.min(line + 1, doc.lines));
    const lineObj = doc.line(lineNum);
    if (atTop) {
      view.dispatch({
        selection: { anchor: lineObj.from },
        effects: EditorView.scrollIntoView(lineObj.from, { y: 'start', yMargin: 0 }),
      });
      view.focus();
      // Vorschau gleich mitstellen (sie folgt dem Editor sonst erst nach dessen Scroll-Ereignis)
      alignPreviewToLine(area, line);
      return;
    }
    view.dispatch({ selection: { anchor: lineObj.from }, scrollIntoView: true });
    view.focus();
  });

  register('editor:insert-at-cursor', async (text) => {
    const view = V();
    const cursor = view.state.selection.main.head;
    view.dispatch({ changes: { from: cursor, insert: text }, selection: { anchor: cursor + text.length } });
    view.focus();
  });

  register('editor:replace-selection', async (text) => {
    const view = V();
    const { from, to } = view.state.selection.main;
    view.dispatch({ changes: { from, to, insert: text }, selection: { anchor: from + text.length } });
    view.focus();
  });

  register('editor:get-selection', async () => {
    const view = V();
    const { from, to } = view.state.selection.main;
    return view.state.doc.sliceString(from, to);
  });

  register('editor:focus', async () => V().focus());

  register('editor:undo', async () => { const v = V(); undo(v); v.focus(); });
  register('editor:redo', async () => { const v = V(); redo(v); v.focus(); });
  // Strg+F: Suche oeffnen, bei erneutem Druck schliessen
  register('search:toggle', async () => {
    const v = V();
    if (searchPanelOpen(v.state)) { closeSearchPanel(v); v.focus(); return; }
    openSearchPanel(v);
    v.focus();
  });

  register('editor:wrap-selection', async (before, after) => {
    const view = V();
    const { from, to } = view.state.selection.main;
    if (from === to) {
      view.dispatch({ changes: { from, insert: before + after }, selection: { anchor: from + before.length } });
    } else {
      const sel = view.state.doc.sliceString(from, to);
      view.dispatch({
        changes: { from, to, insert: before + sel + after },
        selection: { anchor: from + before.length, head: from + before.length + sel.length },
      });
    }
    view.focus();
  });

  register('editor:toggle-line-prefix', async (prefix) => {
    const view = V();
    const pos = view.state.selection.main.head;
    const line = view.state.doc.lineAt(pos);
    if (line.text.startsWith(prefix)) {
      view.dispatch({ changes: { from: line.from, to: line.from + prefix.length, insert: '' } });
    } else {
      view.dispatch({ changes: { from: line.from, insert: prefix } });
    }
    view.focus();
  });

  register('editor:prefix-line', async (prefix) => {
    const view = V();
    const pos = view.state.selection.main.head;
    const line = view.state.doc.lineAt(pos);
    view.dispatch({ changes: { from: line.from, insert: prefix } });
    view.focus();
  });

  register('editor:move-line-up', async () => {
    const view = V();
    moveLineUp({ state: view.state, dispatch: view.dispatch.bind(view) });
    view.focus();
  });

  register('editor:move-line-down', async () => {
    const view = V();
    moveLineDown({ state: view.state, dispatch: view.dispatch.bind(view) });
    view.focus();
  });
}

export function getEditorView() {
  return getActiveArea()?.view || null;
}

export function getVisibleLineRange() {
  const view = getEditorView();
  if (!view) return { from: 0, to: 0 };
  const rect = view.dom.getBoundingClientRect();
  const topBlock = view.lineBlockAtHeight(view.scrollDOM.scrollTop);
  const bottomBlock = view.lineBlockAtHeight(view.scrollDOM.scrollTop + rect.height);
  const fromLine = view.state.doc.lineAt(topBlock.from).number - 1;
  const toLine = view.state.doc.lineAt(bottomBlock.to).number - 1;
  return { from: fromLine, to: toLine };
}

export function getScrollFraction() {
  const view = getEditorView();
  if (!view) return 0;
  const scrollTop = view.scrollDOM.scrollTop;
  const scrollHeight = view.scrollDOM.scrollHeight - view.scrollDOM.clientHeight;
  if (scrollHeight <= 0) return 0;
  return scrollTop / scrollHeight;
}
