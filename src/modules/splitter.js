import { register } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';

export function initSplitter() {
  const divider = document.getElementById('divider');
  const workspace = document.getElementById('workspace');
  const editorPane = document.getElementById('editor-pane');
  const previewPane = document.getElementById('preview-pane');
  if (!divider || !workspace) return;

  let isDragging = false;

  const saved = getSetting('splitPosition');
  if (saved != null) {
    editorPane.style.flex = String(saved);
    previewPane.style.flex = String(100 - saved);
  }

  divider.addEventListener('mousedown', (e) => {
    isDragging = true;
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
    e.preventDefault();
  });

  document.addEventListener('mousemove', (e) => {
    if (!isDragging) return;
    const rect = workspace.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const pct = Math.max(15, Math.min(85, (x / rect.width) * 100));
    editorPane.style.flex = String(pct);
    previewPane.style.flex = String(100 - pct);
  });

  document.addEventListener('mouseup', () => {
    if (!isDragging) return;
    isDragging = false;
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    const pct = parseFloat(editorPane.style.flex) || 50;
    setSetting('splitPosition', Math.round(pct));
  });

  register('splitter:set', async (pct) => {
    const clamped = Math.max(15, Math.min(85, pct));
    editorPane.style.flex = String(clamped);
    previewPane.style.flex = String(100 - clamped);
    setSetting('splitPosition', Math.round(clamped));
  });
}
