import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection } from '@codemirror/view';
import { EditorState } from '@codemirror/state';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { defaultKeymap, history, historyKeymap, indentWithTab, moveLineUp, moveLineDown } from '@codemirror/commands';
import { searchKeymap, highlightSelectionMatches } from '@codemirror/search';
import { syntaxHighlighting, defaultHighlightStyle, bracketMatching } from '@codemirror/language';
import { register } from '../command-bus.js';
import { dataUriFold } from './data-uri-fold.js';

let view;
let onChange;
let container;

export function initEditor(el, changeCallback) {
  container = el;
  onChange = changeCallback;

  const updateListener = EditorView.updateListener.of((update) => {
    if (update.docChanged && onChange) {
      onChange(update.state.doc.toString());
    }
  });

  const theme = EditorView.theme({
    '&': { height: '100%' },
    '.cm-scroller': { overflow: 'auto', fontFamily: "'JetBrains Mono', 'Fira Code', Consolas, monospace", fontSize: '0.9333em' },
    '.cm-content': { padding: '8px 0' },
    '.cm-line': { padding: '0 16px' },
  });

  view = new EditorView({
    state: EditorState.create({
      doc: '',
      extensions: [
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
          ...searchKeymap,
          indentWithTab,
          { key: 'Alt-Shift-ArrowUp', run: moveLineUp },
          { key: 'Alt-Shift-ArrowDown', run: moveLineDown },
        ]),
        updateListener,
        theme,
      ],
    }),
    parent: el,
  });

  register('editor:set-content', async (content) => {
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: content },
    });
  });

  register('editor:get-content', async () => {
    return view.state.doc.toString();
  });

  register('editor:toggle-checkbox', async (line) => {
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

    view.dispatch({
      changes: { from: lineObj.from, to: lineObj.to, insert: newText },
    });
  });

  register('editor:goto-line', async (line) => {
    const doc = view.state.doc;
    const lineNum = Math.max(1, Math.min(line + 1, doc.lines));
    const lineObj = doc.line(lineNum);
    view.dispatch({
      selection: { anchor: lineObj.from },
      scrollIntoView: true,
    });
    view.focus();
  });

  register('editor:insert-at-cursor', async (text) => {
    const cursor = view.state.selection.main.head;
    view.dispatch({
      changes: { from: cursor, insert: text },
      selection: { anchor: cursor + text.length },
    });
    view.focus();
  });

  register('editor:replace-selection', async (text) => {
    const { from, to } = view.state.selection.main;
    view.dispatch({
      changes: { from, to, insert: text },
      selection: { anchor: from + text.length },
    });
    view.focus();
  });

  register('editor:get-selection', async () => {
    const { from, to } = view.state.selection.main;
    return view.state.doc.sliceString(from, to);
  });

  register('editor:focus', async () => {
    view.focus();
  });

  register('editor:wrap-selection', async (before, after) => {
    const { from, to } = view.state.selection.main;
    if (from === to) {
      view.dispatch({
        changes: { from, insert: before + after },
        selection: { anchor: from + before.length },
      });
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
    const pos = view.state.selection.main.head;
    const line = view.state.doc.lineAt(pos);
    view.dispatch({ changes: { from: line.from, insert: prefix } });
    view.focus();
  });

  register('editor:move-line-up', async () => {
    moveLineUp({ state: view.state, dispatch: view.dispatch.bind(view) });
    view.focus();
  });

  register('editor:move-line-down', async () => {
    moveLineDown({ state: view.state, dispatch: view.dispatch.bind(view) });
    view.focus();
  });

  return view;
}

export function getEditorView() {
  return view;
}

export function getVisibleLineRange() {
  if (!view) return { from: 0, to: 0 };
  const rect = view.dom.getBoundingClientRect();
  const topBlock = view.lineBlockAtHeight(view.scrollDOM.scrollTop);
  const bottomBlock = view.lineBlockAtHeight(view.scrollDOM.scrollTop + rect.height);
  const fromLine = view.state.doc.lineAt(topBlock.from).number - 1;
  const toLine = view.state.doc.lineAt(bottomBlock.to).number - 1;
  return { from: fromLine, to: toLine };
}

export function getScrollFraction() {
  if (!view) return 0;
  const scrollTop = view.scrollDOM.scrollTop;
  const scrollHeight = view.scrollDOM.scrollHeight - view.scrollDOM.clientHeight;
  if (scrollHeight <= 0) return 0;
  return scrollTop / scrollHeight;
}
