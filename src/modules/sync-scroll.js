import { register } from '../command-bus.js';
import { getActiveArea } from './area-registry.js';
import { findAnchor } from '../logic/scroll-anchors.js';

// Scroll-Abgleich Editor -> Vorschau, je Datei-Bereich. Ein Ereignis pro
// Bild (requestAnimationFrame), das letzte geht nie verloren. Die Elementliste
// der Vorschau (area.anchors) baut der Renderer nach jedem Rendern einmal auf.

export function createSyncScroll(area) {
  let pending = false;

  const run = () => {
    pending = false;
    if (Date.now() < (area.holdSyncUntil || 0)) return;
    syncArea(area);
  };

  area.view.scrollDOM.addEventListener('scroll', () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(run);
  }, { passive: true });

  area.syncScroll = () => syncArea(area);
}

export function syncArea(area) {
  const view = area.view;
  const previewEl = area.previewPane;
  if (!view || !previewEl || area.viewerShown) return;
  if (!previewEl.offsetParent) return; // Vorschau ausgeblendet

  const scroller = view.scrollDOM;
  const scrollHeight = scroller.scrollHeight - scroller.clientHeight;
  const previewScrollHeight = previewEl.scrollHeight - previewEl.clientHeight;

  if (scrollHeight <= 0) {
    previewEl.scrollTop = 0;
    return;
  }
  if (previewScrollHeight <= 0) return;

  const topBlock = view.lineBlockAtHeight(scroller.scrollTop);
  const topLine = view.state.doc.lineAt(topBlock.from).number - 1;
  const anchor = findAnchor(area.anchors || [], topLine);

  if (anchor?.el?.isConnected) {
    const top = anchor.el.getBoundingClientRect().top - previewEl.getBoundingClientRect().top + previewEl.scrollTop;
    previewEl.scrollTop = Math.min(Math.max(0, top), previewScrollHeight);
  } else {
    previewEl.scrollTop = (scroller.scrollTop / scrollHeight) * previewScrollHeight;
  }
}

/** Stellt die Vorschau sofort so, dass das Element der Zeile am oberen Rand steht. */
export function alignPreviewToLine(area, line) {
  const previewEl = area?.previewPane;
  if (!previewEl || !previewEl.offsetParent) return;
  const anchor = findAnchor(area.anchors || [], line);
  if (!anchor?.el?.isConnected) return;
  const max = Math.max(0, previewEl.scrollHeight - previewEl.clientHeight);
  const top = anchor.el.getBoundingClientRect().top - previewEl.getBoundingClientRect().top + previewEl.scrollTop;
  previewEl.scrollTop = Math.min(Math.max(0, top), max);
}

export function scrollPreviewToLine(line, area = getActiveArea()) {
  const anchor = findAnchor(area?.anchors || [], line);
  anchor?.el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

export function registerSyncScrollCommands() {
  register('sync-scroll:editor-to-preview', async () => {
    const area = getActiveArea();
    if (area) syncArea(area);
  });
}
