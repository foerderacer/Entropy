import { register } from '../command-bus.js';

let editorView;
let previewEl;
let scrolling = false;
let scrollTimeout;

export function initSyncScroll(editor, preview) {
  editorView = editor;
  previewEl = preview;

  editorView.scrollDOM.addEventListener('scroll', onEditorScroll, { passive: true });
  previewEl.addEventListener('scroll', onPreviewScroll, { passive: true });

  register('sync-scroll:editor-to-preview', async () => {
    syncEditorToPreview();
  });
}

function onEditorScroll() {
  if (scrolling) return;
  scrolling = true;
  clearTimeout(scrollTimeout);
  scrollTimeout = setTimeout(() => { scrolling = false; }, 50);
  syncEditorToPreview();
}

function onPreviewScroll() {
  // Nur Editor -> Vorschau synchronisieren, nicht umgekehrt.
  // Verhindert Rueckkopplungsschleifen.
}

function syncEditorToPreview() {
  if (!editorView || !previewEl) return;

  const scrollTop = editorView.scrollDOM.scrollTop;
  const scrollHeight = editorView.scrollDOM.scrollHeight - editorView.scrollDOM.clientHeight;

  if (scrollHeight <= 0) {
    previewEl.scrollTop = 0;
    return;
  }

  const fraction = scrollTop / scrollHeight;

  const topLine = getEditorTopLine();
  const mapped = findPreviewElementForLine(topLine);

  if (mapped) {
    const previewScrollHeight = previewEl.scrollHeight - previewEl.clientHeight;
    if (previewScrollHeight <= 0) return;

    const elementTop = mapped.offsetTop - previewEl.offsetTop;
    const targetScroll = Math.min(elementTop, previewScrollHeight);
    previewEl.scrollTop = targetScroll;
  } else {
    const previewScrollHeight = previewEl.scrollHeight - previewEl.clientHeight;
    previewEl.scrollTop = fraction * previewScrollHeight;
  }
}

function getEditorTopLine() {
  if (!editorView) return 0;
  const topBlock = editorView.lineBlockAtHeight(editorView.scrollDOM.scrollTop);
  return editorView.state.doc.lineAt(topBlock.from).number - 1;
}

function findPreviewElementForLine(targetLine) {
  if (!previewEl) return null;

  const elements = previewEl.querySelectorAll('[data-line-start]');
  let best = null;
  let bestDist = Infinity;

  for (const el of elements) {
    const start = parseInt(el.getAttribute('data-line-start'), 10);
    const end = parseInt(el.getAttribute('data-line-end') || start, 10);

    if (start <= targetLine && targetLine < end) {
      return el;
    }

    const dist = Math.abs(start - targetLine);
    if (dist < bestDist) {
      bestDist = dist;
      best = el;
    }
  }

  return best;
}

export function scrollPreviewToLine(line) {
  const el = findPreviewElementForLine(line);
  if (el) {
    el.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
}
