// Datei-Bereiche (Areas): Aufbau eines Bereichs mit eigener Reiterleiste, Kopfzeile,
// Editor, Vorschau, Viewer und Fussleiste. Das Andock-System (dock.js) ordnet die
// Bereiche an; hier entsteht nur ein einzelner Bereich.

import { register } from '../command-bus.js';
import { getSetting } from './settings.js';
import { registerArea, unregisterArea, setActiveArea, getActiveArea, emit } from './area-registry.js';
import { createEditor } from './editor.js';
import { createPreview } from './renderer.js';
import { createSyncScroll } from './sync-scroll.js';
import { createSplitter } from './splitter.js';
import { createViewer } from './viewer.js';
import { createMdHeader } from './md-header.js';
import { createIconToolbar } from './icon-toolbar.js';
import { createFooter } from './status-bar.js';
import { createZoom } from './zoom.js';
import { createTabStrip } from './tabs.js';

let counter = 0;

export function newAreaId() {
  return 'a' + (++counter);
}

/** Nach dem Wiederherstellen eines Layouts: neue Ids duerfen nicht kollidieren. */
export function reserveAreaId(id) {
  const n = parseInt(String(id).replace(/^a/, ''), 10);
  if (Number.isFinite(n) && n > counter) counter = n;
}

function div(cls) {
  const d = document.createElement('div');
  if (cls) d.className = cls;
  return d;
}

export function buildArea({ id, zoom, viewMode, split } = {}) {
  id = id || newAreaId();
  reserveAreaId(id);

  const el = div('area');
  el.dataset.areaId = id;

  const tabbarEl = div('area-tabbar');
  const actions = div('tab-bar-actions');
  const list = div('tab-list');
  const controls = div('area-controls');
  tabbarEl.append(actions, list, controls);

  const banner = div('viewer-banner area-banner');
  banner.style.display = 'none';
  const header = div('md-header');
  const iconbar = div('icon-toolbar');
  const workspace = div('workspace');
  const editorPane = div('editor-pane');
  const divider = div('divider');
  const previewPane = div('preview-pane');
  const viewerPane = div('viewer-pane');
  workspace.append(editorPane, divider, previewPane, viewerPane);
  const foot = div('area-foot');
  el.append(tabbarEl, banner, header, iconbar, workspace, foot);

  const area = {
    id, el,
    tabbar: { el: tabbarEl, actions, list, controls },
    banner, header, iconbar, workspace, editorPane, divider, previewPane, viewerPane, foot,
    tabs: [], activeTabId: null, selection: [], anchor: null,
    zoom: zoom ?? getSetting('zoom') ?? 100,
    viewMode: viewMode || 'split',
    split,
    viewerShown: false,
    cleanup: [],
  };
  registerArea(area);

  createEditor(area);
  createPreview(area);
  createSyncScroll(area);
  createSplitter(area);
  createViewer(area);
  createMdHeader(area);
  createIconToolbar(area);
  createFooter(area);
  createZoom(area);
  createTabStrip(area);

  area.setViewMode = (mode) => {
    area.viewMode = mode === 'editor' || mode === 'preview' ? mode : 'split';
    el.classList.toggle('mode-editor', area.viewMode === 'editor');
    el.classList.toggle('mode-preview', area.viewMode === 'preview');
    area.footer.setMode(area.viewMode);
    if (area.viewMode === 'split') area.setSplit(area.split ?? 50, false);
    area.syncScroll?.();
    emit('entropy:layout-changed');
  };
  area.setViewMode(area.viewMode);

  const activate = () => setActiveArea(area);
  el.addEventListener('mousedown', activate, true);
  el.addEventListener('focusin', activate);
  emit('entropy:area-created', { areaId: id });
  return area;
}

export function destroyArea(area) {
  for (const fn of area.cleanup) fn();
  area.view?.destroy();
  area.el.remove();
  unregisterArea(area.id);
}

/** Ansichtsmodus (Text, Vorschau, Geteilt) wirkt auf den aktiven Bereich. */
export function registerViewCommands() {
  register('view:get-mode', async () => getActiveArea()?.viewMode || 'split');
  register('view:set-mode', async (mode) => getActiveArea()?.setViewMode(mode));
  register('view:cycle-mode', async () => {
    const area = getActiveArea();
    if (!area) return 'split';
    const modes = ['split', 'editor', 'preview'];
    const next = modes[(modes.indexOf(area.viewMode) + 1) % modes.length];
    area.setViewMode(next);
    return next;
  });
  register('view:set-split', async (ratio) => {
    const [left] = String(ratio).split('-').map(Number);
    if (Number.isFinite(left)) getActiveArea()?.setSplit(left);
  });
}
