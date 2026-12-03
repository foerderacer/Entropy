import { register } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';

const MIN_ZOOM = 50;
const MAX_ZOOM = 200;
const STEP = 10;

let activePanel = null;

export function initZoom() {
  applyGlobalZoom(getSetting('zoom'));
  applyPanelZoom('editor', getSetting('editorZoom'));
  applyPanelZoom('preview', getSetting('previewZoom'));

  trackActivePanel();

  register('zoom:in', async () => {
    const next = Math.min(getSetting('zoom') + STEP, MAX_ZOOM);
    setSetting('zoom', next);
    applyGlobalZoom(next);
    return next;
  });

  register('zoom:out', async () => {
    const next = Math.max(getSetting('zoom') - STEP, MIN_ZOOM);
    setSetting('zoom', next);
    applyGlobalZoom(next);
    return next;
  });

  register('zoom:reset', async () => {
    setSetting('zoom', 100);
    applyGlobalZoom(100);
    return 100;
  });

  register('zoom:get', async () => getSetting('zoom'));

  register('zoom:set', async (value) => {
    const clamped = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, value));
    setSetting('zoom', clamped);
    applyGlobalZoom(clamped);
    return clamped;
  });

  register('zoom:panel-in', async () => {
    const panel = activePanel || 'editor';
    const key = panel === 'editor' ? 'editorZoom' : 'previewZoom';
    const next = Math.min(getSetting(key) + STEP, MAX_ZOOM);
    setSetting(key, next);
    applyPanelZoom(panel, next);
    return next;
  });

  register('zoom:panel-out', async () => {
    const panel = activePanel || 'editor';
    const key = panel === 'editor' ? 'editorZoom' : 'previewZoom';
    const next = Math.max(getSetting(key) - STEP, MIN_ZOOM);
    setSetting(key, next);
    applyPanelZoom(panel, next);
    return next;
  });

  register('zoom:set-editor', async (value) => {
    const clamped = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, value));
    setSetting('editorZoom', clamped);
    applyPanelZoom('editor', clamped);
    return clamped;
  });

  register('zoom:set-preview', async (value) => {
    const clamped = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, value));
    setSetting('previewZoom', clamped);
    applyPanelZoom('preview', clamped);
    return clamped;
  });
}

function trackActivePanel() {
  const editorPane = document.getElementById('editor-pane');
  const previewPane = document.getElementById('preview-pane');
  if (editorPane) editorPane.addEventListener('mouseover', () => { activePanel = 'editor'; });
  if (previewPane) previewPane.addEventListener('mouseover', () => { activePanel = 'preview'; });
}

function applyGlobalZoom(percent) {
  document.documentElement.style.fontSize = `${percent * 0.15}px`;
  // Panes tragen eine absolute Schriftgroesse und muessen den globalen Zoom mitnehmen
  applyPanelZoom('editor', getSetting('editorZoom'));
  applyPanelZoom('preview', getSetting('previewZoom'));
}

function applyPanelZoom(panel, percent) {
  const id = panel === 'editor' ? 'editor-pane' : 'preview-pane';
  const el = document.getElementById(id);
  if (!el) return;
  const scale = percent / 100;
  el.style.setProperty('--panel-zoom', String(scale));
  el.style.fontSize = `${getSetting('zoom') * 0.15 * scale}px`;
}
