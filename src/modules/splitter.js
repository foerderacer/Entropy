import { register } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import { getActiveArea } from './area-registry.js';

const MIN = 15;
const MAX = 85;

// Trenner zwischen Editor und Vorschau, je Datei-Bereich.
export function createSplitter(area) {
  let isDragging = false;

  area.setSplit = (pct, persist = true) => {
    const clamped = Math.max(MIN, Math.min(MAX, pct));
    area.split = clamped;
    area.editorPane.style.flex = String(clamped);
    area.previewPane.style.flex = String(100 - clamped);
    if (persist) {
      setSetting('splitPosition', Math.round(clamped));
      document.dispatchEvent(new CustomEvent('entropy:layout-changed'));
    }
  };
  area.setSplit(area.split ?? getSetting('splitPosition') ?? 50, false);

  area.divider.addEventListener('mousedown', (e) => {
    isDragging = true;
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
    e.preventDefault();
  });

  const onMove = (e) => {
    if (!isDragging) return;
    const rect = area.workspace.getBoundingClientRect();
    const pct = ((e.clientX - rect.left) / rect.width) * 100;
    area.setSplit(pct, false);
  };
  const onUp = () => {
    if (!isDragging) return;
    isDragging = false;
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    area.setSplit(area.split, true);
  };
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
  area.cleanup.push(() => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
  });
}

export function registerSplitterCommands() {
  register('splitter:set', async (pct) => getActiveArea()?.setSplit(pct));
}
