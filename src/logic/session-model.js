// Letzter Stand beim Beenden (reine Logik, ohne DOM): alle Reiter je Bereich mit
// Reihenfolge, aktivem Reiter, Anheften, Gruppe, Zoom, Cursor und Scrollposition,
// dazu das Layout der Bereiche.
//
// Gespeichert wird als Version 2:
//   { v: 2, tree, active: <Bereichs-Id>,
//     areas: { <id>: { viewMode, split, active: <Index des aktiven Reiters>, tabs: [Reiter] } } }
// Reiter: { path, viewer, name, draftId, pinned, group, zoom, cursor, scroll }
//
// Version 1 (erste Fassung von 1.0.4) kannte nur angeheftete Dateien je Bereich; sie
// wird beim Lesen in Version 2 umgesetzt.

import { isValidTree, leaves } from './dock-model.js';
import { GROUP_COLORS } from './tab-model.js';
import { clampZoom } from './zoom-model.js';

export const SESSION_VERSION = 2;

const VIEW_MODES = ['split', 'editor', 'preview'];
const VIEWERS = ['pdf', 'sheet'];

const num = (v) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : null);

/** Bringt einen aus den Einstellungen gelesenen Reiter in Form oder gibt null zurueck. */
export function sanitizeTab(raw) {
  if (!raw || typeof raw !== 'object') return null;
  const path = typeof raw.path === 'string' && raw.path ? raw.path : null;
  const draftId = typeof raw.draftId === 'string' && raw.draftId ? raw.draftId : null;
  const viewer = VIEWERS.includes(raw.viewer) ? raw.viewer : null;
  // Ohne Pfad gibt es den Reiter nur als Entwurf (nie als Viewer)
  if (!path && (!draftId || viewer)) return null;
  return {
    path,
    viewer,
    name: typeof raw.name === 'string' ? raw.name : '',
    draftId,
    pinned: !!raw.pinned,
    group: GROUP_COLORS.some(g => g.id === raw.group) ? raw.group : null,
    zoom: clampZoom(raw.zoom ?? 100),
    cursor: num(raw.cursor),
    scroll: num(raw.scroll),
  };
}

function sanitizeArea(raw, tabs) {
  const active = Number.isInteger(raw?.active) && raw.active >= 0 && raw.active < tabs.length ? raw.active : -1;
  return {
    viewMode: VIEW_MODES.includes(raw?.viewMode) ? raw.viewMode : 'split',
    split: typeof raw?.split === 'number' && raw.split > 0 && raw.split < 100 ? raw.split : undefined,
    active,
    tabs,
  };
}

/** Liest einen gespeicherten Stand (Version 1 oder 2). Ungueltig: null. */
export function normalizeSession(saved) {
  if (!saved || typeof saved !== 'object') return null;
  if (!isValidTree(saved.tree) || !saved.areas || typeof saved.areas !== 'object') return null;
  if (saved.v !== 1 && saved.v !== SESSION_VERSION) return null;

  const areas = {};
  for (const id of leaves(saved.tree)) {
    const raw = saved.areas[id] || {};
    let list;
    if (saved.v === 1) {
      const files = [
        ...(Array.isArray(raw.pinned) ? raw.pinned.map(path => ({ path })) : []),
        ...(Array.isArray(raw.pinnedViewers) ? raw.pinnedViewers.map(path => ({ path })) : []),
      ];
      list = files.map(f => sanitizeTab({ ...f, pinned: true })).filter(Boolean);
      // v1 hat die Art des Viewers nicht gespeichert; sie ergibt sich beim Oeffnen aus der Endung
    } else {
      list = (Array.isArray(raw.tabs) ? raw.tabs : []).map(sanitizeTab).filter(Boolean);
    }
    areas[id] = sanitizeArea(saved.v === 1 ? {} : raw, list);
  }
  const active = typeof saved.active === 'string' && areas[saved.active] ? saved.active : leaves(saved.tree)[0];
  return { v: SESSION_VERSION, tree: saved.tree, areas, active };
}

/** Muss dieser Reiter beim naechsten Start wiederkommen? */
export function shouldPersistTab(tab) {
  if (!tab) return false;
  if (tab.meta?.path) return true;
  // Ohne Pfad nur ungespeicherte Markdown-Entwuerfe
  return !tab.meta?.viewer && !!tab.dirty && !!tab.draftId;
}

/** Eintrag eines Reiters fuer den gespeicherten Stand. */
export function specFromTab(tab, { cursor = null, scroll = null } = {}) {
  return {
    path: tab.meta?.path || null,
    viewer: tab.meta?.viewer || null,
    name: tab.name || '',
    draftId: tab.draftId || null,
    pinned: !!tab.pinned,
    group: tab.group || null,
    zoom: clampZoom(tab.zoom ?? 100),
    cursor,
    scroll,
  };
}
