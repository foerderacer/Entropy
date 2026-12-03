// Verzeichnis der Datei-Bereiche (Areas). Importiert nichts, damit alle Module
// es ohne Kreisbezug nutzen koennen.
//
// Ein Bereich: { id, el, tabs: [], activeTabId, selection, anchor, zoom, viewMode, split, ... }
// Ein Reiter:  { id, name, content, meta, areaId, pinned, group, dirty, disk, state }

const areas = new Map();
let activeId = null;

// Schnittstelle des Andock-Systems; dock.js traegt sie beim Start ein.
export const dockApi = {};

export function registerArea(area) {
  areas.set(area.id, area);
  if (!activeId) activeId = area.id;
}

export function unregisterArea(id) {
  areas.delete(id);
  if (activeId === id) activeId = areas.keys().next().value ?? null;
}

export function getArea(id) {
  return areas.get(id) || null;
}

export function allAreas() {
  return [...areas.values()];
}

export function getActiveArea() {
  return areas.get(activeId) || null;
}

export function setActiveArea(areaOrId) {
  const id = typeof areaOrId === 'string' ? areaOrId : areaOrId?.id;
  if (!areas.has(id)) return;
  const changed = id !== activeId;
  activeId = id;
  for (const a of areas.values()) a.el.classList.toggle('area-active', a.id === id);
  if (changed) document.dispatchEvent(new CustomEvent('entropy:area-active', { detail: { areaId: id } }));
}

export function areaOfElement(el) {
  const a = el?.closest?.('.area');
  return a ? areas.get(a.dataset.areaId) || null : null;
}

export function activeTabOf(area) {
  return area?.tabs.find(t => t.id === area.activeTabId) || null;
}

export function activeTab() {
  return activeTabOf(getActiveArea());
}

export function areaOfTab(tabId) {
  for (const a of areas.values()) if (a.tabs.some(t => t.id === tabId)) return a;
  return null;
}

export function findTab(tabId) {
  for (const a of areas.values()) {
    const t = a.tabs.find(x => x.id === tabId);
    if (t) return t;
  }
  return null;
}

export function allTabs() {
  return [...areas.values()].flatMap(a => a.tabs);
}

export function isViewerTab(tab) {
  return !!tab?.meta?.viewer;
}

export function emit(name, detail) {
  document.dispatchEvent(new CustomEvent(name, { detail }));
}

/** Aktueller Text eines Markdown-Reiters (auch wenn er gerade nicht angezeigt wird). */
export function getTabText(tab) {
  const area = areaOfTab(tab.id);
  if (area && area.activeTabId === tab.id && !isViewerTab(tab) && area.view) {
    return area.view.state.doc.toString();
  }
  if (tab.state) return tab.state.doc.toString();
  return tab.content ?? '';
}
