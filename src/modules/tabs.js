import { register, execute, has } from '../command-bus.js';
import {
  allAreas, getActiveArea, getArea, setActiveArea, activeTabOf, areaOfTab, findTab, allTabs,
  isViewerTab, emit, dockApi, getTabText,
} from './area-registry.js';
import {
  orderTabs, selectRange, toggleId, closeTargets, nextActive, groupColor, GROUP_COLORS,
} from '../logic/tab-model.js';
import { showMenu } from './popup-menu.js';
import { trackTab, untrackTab, saveTab, renderBanner, dropDraft } from './file-sync.js';
import { getSetting } from './settings.js';
import { persistFileZoom } from './zoom.js';
import { recallZoom } from '../logic/zoom-store.js';
import { shouldPersistTab, specFromTab } from '../logic/session-model.js';

const PIN_SVG = '<svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true" fill="none" stroke="currentColor" '
  + 'stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4h6l-1 6 3 3H7l3-3z"/><path d="M12 13v7"/></svg>';

const HISTORY_MAX = 50;
const REFRESH_DELAY = 500; // Tipp-Pause in ms, danach Vorschau, Zaehler und Content

let tabCounter = 0;
let history = [];
let historyIndex = -1;

// ---------- Aufbau der Reiterleiste eines Bereichs ----------

/** Reiterleiste und Aenderungs-Pfad (Tipp-Pause) eines Datei-Bereichs. */
export function createTabStrip(area) {
  const bar = area.tabbar.el;
  bar.addEventListener('contextmenu', (e) => {
    // Kein Browser-Menue (Zurueck, Vorwaerts, Stop) in der Reiterleiste
    e.preventDefault();
    e.stopPropagation();
  });

  area.onDocChanged = () => {
    if (area.suppressChange) return;
    const tab = activeTabOf(area);
    if (!tab || isViewerTab(tab)) return;
    if (!tab.dirty) {
      tab.dirty = true;
      emit('entropy:tab-dirty', { tabId: tab.id, dirty: true });
    }
    emit('entropy:tab-edited', { tabId: tab.id });
    clearTimeout(area.refreshTimer);
    area.refreshTimer = setTimeout(() => refreshNow(area), REFRESH_DELAY);
  };

  area.refreshNow = () => refreshNow(area);
  area.selection = [];
  area.anchor = null;
}

/** Vorschau, Zaehler und Content sofort aktualisieren. */
function refreshNow(area) {
  clearTimeout(area.refreshTimer);
  const tab = activeTabOf(area);
  if (!tab || isViewerTab(tab) || !area.view) return;
  const content = area.view.state.doc.toString();
  tab.content = content;
  area.footer?.setContent(content);
  area.renderPreview(content, tab).then(() => area.syncScroll?.()).catch(console.error);
  emit('entropy:doc-changed', { areaId: area.id, tabId: tab.id, content });
}

function emptyArea(area) {
  area.viewer.hide();
  area.suppressChange = true;
  area.view.setState(area.makeEditorState(''));
  area.suppressChange = false;
  area.mdHeader.update(null);
  area.previewPane.innerHTML = '';
  area.anchors = [];
  area.footer?.setContent('');
  area.applyZoom?.(100);
}

// ---------- Reiter oeffnen, aktivieren, schliessen ----------

function leaveTab(area, tab) {
  if (isViewerTab(tab)) return;
  tab.state = area.view.state;
  tab.scrollTop = area.view.scrollDOM.scrollTop;
}

async function activateTab(areaOrId, id, fromHistory) {
  const area = typeof areaOrId === 'string' ? getArea(areaOrId) : areaOrId;
  const tab = area?.tabs.find(t => t.id === id);
  if (!tab) return;
  setActiveArea(area);
  const current = activeTabOf(area);
  if (current && current !== tab) leaveTab(area, current);
  area.activeTabId = id;
  area.setZoom(tab.zoom ?? 100, false);

  if (isViewerTab(tab)) {
    area.viewer.show(tab);
    area.mdHeader.update(null);
  } else {
    area.viewer.hide();
    area.suppressChange = true;
    area.view.setState(tab.state || area.makeEditorState(tab.content ?? ''));
    area.suppressChange = false;
    tab.state = area.view.state;
    const top = tab.scrollTop || 0;
    requestAnimationFrame(() => { area.view.scrollDOM.scrollTop = top; });
    area.mdHeader.update(tab);
    refreshNow(area);
  }
  if (!fromHistory) recordHistory(id);
  renderTabs(area);
  renderBanner(area);
  emit('entropy:tab-activated', { areaId: area.id, tabId: id });
}

/**
 * Oeffnet einen Reiter. opts (beim Wiederherstellen des letzten Standes):
 * { pinned, group, zoom, cursor, scroll, dirty, disk, draftId, conflict }
 */
async function openTab(name, content, meta = {}, areaId, opts = {}) {
  const path = meta?.path;
  if (path) {
    const existing = allTabs().find(t => t.meta?.path === path);
    if (existing) {
      await activateTab(areaOfTab(existing.id), existing.id);
      return existing.id;
    }
  }
  const area = (areaId && getArea(areaId)) || getActiveArea();
  const viewer = isViewerTab({ meta });
  const tab = {
    id: ++tabCounter,
    name,
    content: content ?? '',
    meta: meta || {},
    areaId: area.id,
    pinned: !!opts.pinned,
    group: opts.group ?? null,
    dirty: !!opts.dirty,
    conflict: !!opts.conflict,
    draftId: opts.draftId ?? null,
    // Neuer Reiter 100 %; je Datei (Pfad) gemerkt. Ohne Pfad immer 100 %.
    zoom: path ? (opts.zoom ?? recallZoom(getSetting('fileZoom'), path)) : 100,
    // Inhalt, den die Platte beim Oeffnen hatte (Grundlage fuer "von aussen geaendert")
    disk: opts.disk !== undefined ? opts.disk : (path && content != null && !viewer ? content : null),
    scrollTop: opts.scroll ?? 0,
  };
  if (!viewer && opts.cursor != null) {
    const state = area.makeEditorState(tab.content);
    tab.state = state.update({ selection: { anchor: Math.min(opts.cursor, state.doc.length) } }).state;
  }
  area.tabs.push(tab);
  setOrder(area);
  await activateTab(area, tab.id);
  trackTab(tab);
  emit('entropy:layout-changed');
  return tab.id;
}

function setOrder(area) {
  const ordered = orderTabs(area.tabs);
  area.tabs.splice(0, area.tabs.length, ...ordered);
}

/** Schliesst Reiter (alle im selben Bereich). Ungespeicherte Dateien werden vorher gespeichert. */
async function closeTabs(ids) {
  const byArea = new Map();
  for (const id of ids) {
    const area = areaOfTab(id);
    if (!area) continue;
    if (!byArea.has(area)) byArea.set(area, []);
    byArea.get(area).push(id);
  }
  for (const [area, list] of byArea) {
    const closing = [];
    for (const id of list) {
      const tab = area.tabs.find(t => t.id === id);
      if (!tab) continue;
      if (isViewerTab(tab) && has('viewer:can-close')) {
        if (!(await execute('viewer:can-close', id))) continue;
      } else if (!isViewerTab(tab) && tab.dirty && tab.meta?.path) {
        // Ungespeichert: erst sichern. Klappt das nicht (z. B. Datei wurde von aussen geaendert),
        // bleibt der Reiter offen, damit nichts verloren geht.
        const saved = await saveTab(tab);
        if (!saved && tab.dirty) {
          await activateTab(area, id);
          continue;
        }
      }
      closing.push(id);
    }
    if (!closing.length) continue;
    const next = nextActive(area.tabs, closing, area.activeTabId);
    const wasActive = closing.includes(area.activeTabId);
    for (const id of closing) {
      const tab = area.tabs.find(t => t.id === id);
      if (isViewerTab(tab) && has('viewer:close')) await execute('viewer:close', id);
      untrackTab(id);
      dropDraft(tab);
      area.tabs.splice(area.tabs.findIndex(t => t.id === id), 1);
    }
    area.selection = area.selection.filter(x => !closing.includes(x));
    if (!area.tabs.length) {
      area.activeTabId = null;
      if (allAreas().length > 1) dockApi.removeArea?.(area.id);
      else { emptyArea(area); renderTabs(area); renderBanner(area); }
    } else if (wasActive) {
      area.activeTabId = null;
      await activateTab(area, next);
    } else {
      renderTabs(area);
    }
  }
  emit('entropy:layout-changed');
  emit('entropy:tabs-changed');
}

/** Verschiebt Reiter in einen anderen (oder denselben) Bereich, an Position index. */
async function moveTabs(tabIds, targetArea, index) {
  const moving = [];
  for (const id of tabIds) {
    const src = areaOfTab(id);
    const tab = src?.tabs.find(t => t.id === id);
    if (tab) moving.push({ tab, src });
  }
  if (!moving.length || !targetArea) return;

  const sources = new Set(moving.map(m => m.src));
  for (const src of sources) {
    const cur = activeTabOf(src);
    // Zustand des gerade angezeigten Reiters sichern (auch beim blossen Umsortieren im selben Bereich)
    if (cur && moving.some(m => m.tab === cur)) leaveTab(src, cur);
  }
  const movedIds = moving.map(m => m.tab.id);
  const nextForSource = new Map();
  for (const src of sources) {
    if (src !== targetArea) nextForSource.set(src, nextActive(src.tabs, movedIds, src.activeTabId));
  }

  for (const { tab, src } of moving) {
    src.tabs.splice(src.tabs.findIndex(t => t.id === tab.id), 1);
    src.selection = src.selection.filter(x => x !== tab.id);
  }
  let at = index == null ? targetArea.tabs.length : Math.min(index, targetArea.tabs.length);
  for (const { tab, src } of moving) {
    tab.areaId = targetArea.id;
    targetArea.tabs.splice(at++, 0, tab);
    if (isViewerTab(tab) && src !== targetArea) targetArea.viewer.adopt(tab.id);
  }
  setOrder(targetArea);

  for (const src of sources) {
    if (src === targetArea) continue;
    if (!src.tabs.length) {
      src.activeTabId = null;
      if (allAreas().length > 1) dockApi.removeArea?.(src.id);
    } else if (movedIds.includes(src.activeTabId)) {
      src.activeTabId = null;
      await activateTab(src, nextForSource.get(src));
    } else {
      renderTabs(src);
    }
  }
  targetArea.activeTabId = targetArea.activeTabId && !movedIds.includes(targetArea.activeTabId)
    ? targetArea.activeTabId : null;
  await activateTab(targetArea, movedIds[0]);
  emit('entropy:layout-changed');
  emit('entropy:tabs-changed');
}

async function moveTabsToNewArea(tabIds, targetAreaId, edge) {
  const src = areaOfTab(tabIds[0]);
  if (!src) return;
  const all = tabIds.length === src.tabs.length;
  if (all) {
    // Alle Reiter des Bereichs: den ganzen Bereich verschieben statt zu leeren
    if (allAreas().length > 1) dockApi.moveArea?.(src.id, targetAreaId === src.id ? null : targetAreaId, edge);
    return;
  }
  const area = dockApi.createAreaAt?.(targetAreaId, edge);
  if (area) await moveTabs(tabIds, area);
}

function recordHistory(tabId) {
  if (history[historyIndex] === tabId) return;
  history = history.slice(0, historyIndex + 1);
  history.push(tabId);
  if (history.length > HISTORY_MAX) history.shift();
  historyIndex = history.length - 1;
}

// ---------- Anheften und Gruppieren ----------

function setPinned(ids, pinned) {
  const areas = new Set();
  for (const id of ids) {
    const tab = findTab(id);
    if (!tab) continue;
    tab.pinned = pinned;
    areas.add(areaOfTab(id));
  }
  for (const a of areas) { if (a) { setOrder(a); renderTabs(a); } }
  emit('entropy:layout-changed');
}

function setGroup(ids, color) {
  const areas = new Set();
  for (const id of ids) {
    const tab = findTab(id);
    if (!tab) continue;
    tab.group = color;
    areas.add(areaOfTab(id));
  }
  for (const a of areas) { if (a) { setOrder(a); renderTabs(a); } }
}

// ---------- Darstellung ----------

export function renderTabs(area) {
  const list = area.tabbar.list;
  if (!list) return;
  list.textContent = '';
  for (const tab of area.tabs) {
    const el = document.createElement('div');
    el.className = 'tab'
      + (tab.id === area.activeTabId ? ' active' : '')
      + (area.selection.includes(tab.id) ? ' selected' : '')
      + (tab.pinned ? ' pinned' : '')
      + (tab.dirty ? ' dirty' : '');
    el.dataset.tabId = String(tab.id);
    el.title = tab.meta?.path || tab.name;
    const color = groupColor(tab.group);
    if (color) {
      el.dataset.group = tab.group;
      el.style.setProperty('--tab-group', color);
    }

    const label = document.createElement('span');
    label.className = 'tab-label';
    label.textContent = tab.name;
    el.appendChild(label);

    // Punkt "ungespeichert": eigenes rundes Element, auch bei schmalen (angehefteten) Reitern sichtbar
    const dot = document.createElement('span');
    dot.className = 'tab-dot';
    dot.title = 'Ungespeichert';
    el.appendChild(dot);

    if (tab.pinned) {
      const pin = document.createElement('span');
      pin.className = 'tab-pin';
      pin.title = 'Loesen';
      pin.innerHTML = PIN_SVG;
      pin.addEventListener('mousedown', (e) => e.stopPropagation());
      pin.addEventListener('click', (e) => {
        e.stopPropagation();
        setPinned([tab.id], false);
      });
      el.appendChild(pin);
    }

    const close = document.createElement('span');
    close.className = 'tab-close';
    close.textContent = '×';
    close.title = 'Schliessen';
    close.addEventListener('mousedown', (e) => e.stopPropagation());
    close.addEventListener('click', (e) => {
      e.stopPropagation();
      closeTabs([tab.id]);
    });
    el.appendChild(close);

    el.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      const ids = area.selection.includes(tab.id) ? [...area.selection] : [tab.id];
      dockApi.beginTabDrag?.(e, area, ids, el);
    });
    el.addEventListener('click', (e) => {
      if (dockApi.consumeDragFlag?.()) return;
      if (e.ctrlKey || e.metaKey) {
        const base = area.selection.length ? area.selection : (area.activeTabId != null ? [area.activeTabId] : []);
        area.selection = toggleId(base, tab.id);
        area.anchor = tab.id;
        renderTabs(area);
        return;
      }
      if (e.shiftKey) {
        area.selection = selectRange(area.tabs, area.anchor ?? area.activeTabId, tab.id);
        renderTabs(area);
        return;
      }
      area.selection = [];
      area.anchor = tab.id;
      activateTab(area, tab.id);
    });
    el.addEventListener('auxclick', (e) => {
      if (e.button === 1 && !tab.pinned) { e.preventDefault(); closeTabs([tab.id]); }
    });
    el.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      e.stopPropagation();
      showTabMenu(e, area, tab);
    });
    list.appendChild(el);
  }
}

function showTabMenu(e, area, tab) {
  if (!area.selection.includes(tab.id)) { area.selection = []; renderTabs(area); }
  const targets = area.selection.includes(tab.id) ? [...area.selection] : [tab.id];
  const many = targets.length > 1;
  const tabs = targets.map(id => findTab(id)).filter(Boolean);
  const allPinned = tabs.length > 0 && tabs.every(t => t.pinned);
  const single = tabs[0];
  const onlyArea = allAreas().length === 1;
  const wholeArea = targets.length === area.tabs.length;
  const noMove = onlyArea && wholeArea;
  const path = many ? null : single?.meta?.path;

  const move = (label, edge) => ({
    label, disabled: noMove,
    action: () => moveTabsToNewArea(targets, area.id, edge),
  });

  const items = [
    { label: many ? `Schliessen (${targets.length})` : 'Schliessen', action: () => closeTabs(closeTargets(area.tabs, 'self', tab.id, area.selection)) },
    { label: 'Andere schliessen', action: () => closeTabs(closeTargets(area.tabs, 'others', tab.id, area.selection)) },
    { label: 'Alle schliessen', action: () => closeTabs(closeTargets(area.tabs, 'all', tab.id, area.selection)) },
    '-',
    { label: allPinned ? 'Loesen' : 'Anheften', action: () => setPinned(targets, !allPinned) },
    {
      label: 'Gruppieren',
      submenu: [
        ...GROUP_COLORS.map(g => ({ label: g.label, color: g.color, action: () => setGroup(targets, g.id) })),
        '-',
        { label: 'Gruppe aufheben', disabled: !tabs.some(t => t.group), action: () => setGroup(targets, null) },
      ],
    },
    '-',
    move('Nach links verschieben', 'left'),
    move('Nach rechts verschieben', 'right'),
    move('Nach oben verschieben', 'top'),
    move('Nach unten verschieben', 'bottom'),
    '-',
    {
      label: 'Pfad kopieren',
      disabled: !path,
      action: () => navigator.clipboard?.writeText(path).catch(() => {}),
    },
    {
      label: 'Im Ordner zeigen',
      disabled: !path || !has('files:reveal'),
      action: () => execute('files:reveal', path),
    },
  ];
  showMenu(items, e.clientX, e.clientY);
}

// ---------- Anfangszustand und Befehle ----------

function listAll() {
  const activeArea = getActiveArea();
  return allAreas().flatMap(a => a.tabs.map(t => ({
    id: t.id,
    name: t.name,
    active: a === activeArea && t.id === a.activeTabId,
    meta: t.meta,
    areaId: a.id,
  })));
}

export function initTabs() {
  register('tabs:open', async (name, content, meta, areaId, opts) => openTab(name, content, meta, areaId, opts));

  register('tabs:close', async (id) => closeTabs([id]));

  register('tabs:activate', async (id) => {
    const area = areaOfTab(id);
    if (area) await activateTab(area, id);
  });

  register('tabs:rename', async (id, name, path) => {
    const tab = findTab(id);
    const area = areaOfTab(id);
    if (!tab || !area) return;
    tab.name = name;
    if (path) {
      tab.meta.path = path;
      untrackTab(id);
      trackTab(tab);
      persistFileZoom(tab);
    }
    if (id === area.activeTabId && !isViewerTab(tab)) area.mdHeader.update(tab);
    renderTabs(area);
    emit('entropy:layout-changed');
  });

  register('tabs:get-active', async () => activeTabOf(getActiveArea()));

  register('tabs:save-content', async (content) => {
    const tab = activeTabOf(getActiveArea());
    if (tab) tab.content = content;
  });

  register('tabs:list', async () => listAll());

  register('tabs:pin', async (id, pinned = true) => setPinned([id], !!pinned));

  register('history:back', async () => {
    if (historyIndex <= 0) return;
    historyIndex--;
    const tab = findTab(history[historyIndex]);
    if (tab) await activateTab(areaOfTab(tab.id), tab.id, true);
  });

  register('history:forward', async () => {
    if (historyIndex >= history.length - 1) return;
    historyIndex++;
    const tab = findTab(history[historyIndex]);
    if (tab) await activateTab(areaOfTab(tab.id), tab.id, true);
  });

  // Angezeigte Markierung "ungespeichert" am Reiter und in der Kopfzeile
  document.addEventListener('entropy:tab-dirty', (e) => {
    const area = areaOfTab(e.detail.tabId);
    if (!area) return;
    const el = area.tabbar.list.querySelector(`[data-tab-id="${e.detail.tabId}"]`);
    el?.classList.toggle('dirty', e.detail.dirty);
    if (e.detail.tabId === area.activeTabId) area.mdHeader.setDirty(e.detail.dirty);
  });
}

/** Cursor und Scrollposition eines Reiters (beim aktiven Reiter live, sonst vom letzten Verlassen). */
function tabViewState(tab) {
  if (isViewerTab(tab)) return { cursor: null, scroll: null };
  const area = areaOfTab(tab.id);
  if (area && area.activeTabId === tab.id && area.view) {
    return { cursor: area.view.state.selection.main.head, scroll: area.view.scrollDOM.scrollTop };
  }
  return { cursor: tab.state?.selection.main.head ?? null, scroll: tab.scrollTop ?? null };
}

/** Reiter eines Bereichs fuer den gespeicherten Stand: { tabs, active (Index in tabs oder -1) }. */
export function snapshotTabs(area) {
  const list = area.tabs.filter(shouldPersistTab);
  return {
    tabs: list.map(t => specFromTab(t, tabViewState(t))),
    active: list.findIndex(t => t.id === area.activeTabId),
  };
}

export { activateTab, closeTabs, moveTabs, moveTabsToNewArea, setPinned, getTabText };
