// Andock-System: ordnet Datei-Bereiche (Baum), Notebooks und Content an.
//
//   #body
//     #col-left | #center (#area-tree) | #col-right
//
// - Datei-Bereiche liegen im Baum #area-tree (dock-model.js), beliebig teilbar.
// - Notebooks und Content (frueher Inhaltsverzeichnis) liegen nur links oder rechts, ganz
//   aussen. Am selben Rand stehen sie untereinander: Notebooks oben, Content unten.
//   Die Seite wird per Ziehen der Kopfzeile oder in den Einstellungen gewaehlt.
// - Datei-Bereiche verschiebt man per Symbol (Reiterleiste) oder per Maus.
// - Dateien lassen sich aus dem Notebook und von aussen (Dateimanager) in alle vier
//   Richtungen ziehen.
// - Der letzte Stand (alle Reiter, Layout) wird laufend gespeichert und beim Start
//   wiederhergestellt.

import { execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import {
  allAreas, allTabs, getArea, getActiveArea, setActiveArea, activeTabOf, isViewerTab, dockApi, emit,
} from './area-registry.js';
import { buildArea, destroyArea, newAreaId } from './areas.js';
import { moveTabs, moveTabsToNewArea, snapshotTabs } from './tabs.js';
import {
  leaf, leaves, removeLeaf, insertAt, insertAtRoot, moveLeaf, setSizesAt, sameLayout,
} from '../logic/dock-model.js';
import { normalizeSession, SESSION_VERSION } from '../logic/session-model.js';
import { fileKind, isEditorKind, baseName } from '../logic/file-types.js';
import { drafts } from './drafts.js';

const EDGE_TITLES = { left: 'Nach links', right: 'Nach rechts', top: 'Nach oben', bottom: 'Nach unten' };
const ARROWS = {
  left: 'M10 12h10M10 12l4 4M10 12l4-4M4 4v16',
  right: 'M14 12H4M14 12l-4 4M14 12l-4-4M20 4v16',
  top: 'M12 14V4M12 4l-4 4M12 4l4 4M4 20h16',
  bottom: 'M12 10v10M12 20l4-4M12 20l-4-4M4 4h16',
};
const svg = (d) => '<svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true" fill="none" stroke="currentColor" '
  + `stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`;

let tree = null;
const units = { notebooks: null, toc: null };
let nbBtn = null;
let tocBtn = null;
let saveTimer = null;
let dragFlag = false;

const $ = (id) => document.getElementById(id);

// ---------- Hilfen ----------

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Scrollpositionen merken, weil ein umgehaengtes Element sie verliert. */
function captureScroll(root) {
  const saved = [];
  for (const node of root.querySelectorAll('*')) {
    if (node.scrollTop || node.scrollLeft) saved.push([node, node.scrollTop, node.scrollLeft]);
  }
  return saved;
}

function restoreScroll(saved) {
  for (const [node, top, left] of saved) {
    node.scrollTop = top;
    node.scrollLeft = left;
  }
}

function clamp(v, lo, hi) {
  return Math.max(lo, Math.min(hi, v));
}

// ---------- Kopfzeilen-Symbole (Verschieben, Schliessen) ----------

/**
 * Symbole links, rechts, oben, unten und × fuer eine Einheit.
 * opts: { onMove(edge), onClose(), disabled, closeDisabled, closeTitle }
 */
export function buildUnitControls(opts) {
  const box = el('div', 'unit-controls');
  for (const edge of ['left', 'right', 'top', 'bottom']) {
    const b = el('button', 'unit-btn');
    b.type = 'button';
    b.innerHTML = svg(ARROWS[edge]);
    b.title = EDGE_TITLES[edge];
    b.dataset.edge = edge;
    b.disabled = !!opts.disabled;
    b.addEventListener('mousedown', (e) => e.stopPropagation());
    b.addEventListener('click', (e) => { e.stopPropagation(); opts.onMove?.(edge); });
    box.appendChild(b);
  }
  const x = el('button', 'unit-btn unit-close');
  x.type = 'button';
  x.textContent = '×';
  x.title = opts.closeTitle || 'Schliessen';
  x.disabled = !!opts.closeDisabled;
  x.addEventListener('mousedown', (e) => e.stopPropagation());
  x.addEventListener('click', (e) => { e.stopPropagation(); opts.onClose?.(); });
  box.appendChild(x);
  return box;
}

/** Nur das × (Content und Notebooks haben keine Pfeil-Symbole). */
export function buildCloseButton(onClose, title = 'Schliessen') {
  const x = el('button', 'unit-btn unit-close');
  x.type = 'button';
  x.textContent = '×';
  x.title = title;
  x.addEventListener('mousedown', (e) => e.stopPropagation());
  x.addEventListener('click', (e) => { e.stopPropagation(); onClose?.(); });
  return x;
}

function updateAreaControls() {
  const many = allAreas().length > 1;
  for (const area of allAreas()) {
    const box = area.tabbar.controls;
    box.textContent = '';
    box.appendChild(buildUnitControls({
      disabled: !many,
      closeDisabled: !many,
      closeTitle: many ? 'Bereich schliessen (Dateien wandern in den anderen Bereich)' : 'Der letzte Datei-Bereich laesst sich nicht schliessen',
      onMove: (edge) => moveArea(area.id, null, edge),
      onClose: () => closeArea(area.id),
    }));
  }
}

// ---------- Baum der Datei-Bereiche ----------

function buildNode(node, path) {
  if (node.type === 'leaf') {
    const area = getArea(node.id);
    return area.el;
  }
  const box = el('div', `dock-split dock-dir-${node.dir}`);
  node.children.forEach((child, i) => {
    const cell = el('div', 'dock-cell');
    cell.style.flex = `${node.sizes[i] ?? 1} 1 0`;
    cell.appendChild(buildNode(child, [...path, i]));
    box.appendChild(cell);
    if (i < node.children.length - 1) box.appendChild(buildResizer(node, path, i, box));
  });
  return box;
}

function buildResizer(node, path, i, box) {
  const grip = el('div', `dock-resizer dock-resizer-${node.dir}`);
  grip.addEventListener('mousedown', (e) => {
    e.preventDefault();
    const cells = [...box.children].filter(c => c.classList.contains('dock-cell'));
    const a = cells[i];
    const b = cells[i + 1];
    const rectA = a.getBoundingClientRect();
    const rectB = b.getBoundingClientRect();
    const row = node.dir === 'row';
    const total = row ? rectA.width + rectB.width : rectA.height + rectB.height;
    const start = row ? rectA.left : rectA.top;
    const sizes = [...node.sizes];
    const share = sizes[i] + sizes[i + 1];
    document.body.style.cursor = row ? 'col-resize' : 'row-resize';
    document.body.style.userSelect = 'none';
    const onMove = (ev) => {
      const pos = (row ? ev.clientX : ev.clientY) - start;
      const frac = clamp(pos / total, 0.1, 0.9);
      sizes[i] = share * frac;
      sizes[i + 1] = share * (1 - frac);
      a.style.flex = `${sizes[i]} 1 0`;
      b.style.flex = `${sizes[i + 1]} 1 0`;
    };
    const onUp = () => {
      document.removeEventListener('mousemove', onMove);
      document.removeEventListener('mouseup', onUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      tree = setSizesAt(tree, path, sizes);
      node.sizes = sizes;
      scheduleSave();
    };
    document.addEventListener('mousemove', onMove);
    document.addEventListener('mouseup', onUp);
  });
  return grip;
}

function renderTree() {
  const root = $('area-tree');
  if (!root || !tree) return;
  const saved = captureScroll(root);
  root.replaceChildren(buildNode(tree, []));
  restoreScroll(saved);
  for (const area of allAreas()) area.view?.requestMeasure();
  updateAreaControls();
  mountToggleButtons();
  execute('theme:apply-panels').catch(() => {});
  scheduleSave();
}

// ---------- Bereiche anlegen, verschieben, schliessen ----------

function createAreaAt(targetId, edge) {
  const active = getActiveArea();
  const area = buildArea({ split: active?.split });
  tree = targetId && getArea(targetId) && leaves(tree).includes(targetId)
    ? insertAt(tree, targetId, area.id, edge)
    : insertAtRoot(tree, area.id, edge);
  renderTree();
  return area;
}

function moveArea(id, targetId, edge) {
  if (allAreas().length < 2 || id === targetId) return;
  tree = moveLeaf(tree, id, targetId, edge);
  renderTree();
}

function removeArea(id) {
  const area = getArea(id);
  if (!area || allAreas().length < 2) return;
  const wasActive = getActiveArea() === area;
  tree = removeLeaf(tree, id);
  destroyArea(area);
  renderTree();
  if (wasActive) setActiveArea(leaves(tree)[0]);
  emit('entropy:tabs-changed');
}

/** × am Bereich: die Dateien wandern in den benachbarten Bereich, nichts geht verloren. */
async function closeArea(id) {
  const area = getArea(id);
  if (!area || allAreas().length < 2) return;
  const order = leaves(tree);
  const idx = order.indexOf(id);
  const target = getArea(order[idx + 1] ?? order[idx - 1]);
  if (area.tabs.length && target) await moveTabs(area.tabs.map(t => t.id), target);
  else removeArea(id);
}

// ---------- Einheiten am Rand (Notebooks, Content) ----------

const colWidth = (side) => clamp(Number(getSetting(side === 'left' ? 'colWidthLeft' : 'colWidthRight')) || 260, 160, 700);

/** Content liegt nur links oder rechts; Altwerte (oben, unten) werden zu rechts. */
function tocEdge() {
  return getSetting('tocSide') === 'left' ? 'left' : 'right';
}

function notebookSide() {
  return getSetting('notebookSide') === 'right' ? 'right' : 'left';
}

function layoutUnits() {
  const saved = [captureScroll($('body'))];
  for (const side of ['left', 'right']) {
    const members = [];
    if (units.notebooks && notebookSide() === side) members.push(['notebooks', units.notebooks]);
    if (units.toc && tocEdge() === side) members.push(['toc', units.toc]);
    fillColumn($(`col-${side}`), side, members);
  }
  restoreScroll(saved[0]);
  for (const area of allAreas()) area.view?.requestMeasure();
}

function fillColumn(col, side, members) {
  col.textContent = '';
  if (!members.length) {
    col.style.display = 'none';
    return;
  }
  col.style.display = 'flex';
  col.style.width = colWidth(side) + 'px';
  const split = clamp(Number(getSetting('stackSplit')) || 0.6, 0.15, 0.85);
  members.forEach(([, unit], i) => {
    const wrap = el('div', 'dock-unit');
    wrap.style.flex = members.length === 1 ? '1 1 0' : `${i === 0 ? split : 1 - split} 1 0`;
    wrap.appendChild(unit);
    col.appendChild(wrap);
    if (i === 0 && members.length > 1) {
      const grip = el('div', 'stack-resizer');
      grip.addEventListener('mousedown', (e) => startStackResize(e, col));
      col.appendChild(grip);
    }
  });
  const grip = el('div', `panel-resizer panel-resizer-${side === 'left' ? 'left' : 'right'}`);
  grip.title = 'Breite ziehen';
  grip.addEventListener('mousedown', (e) => startColResize(e, col, side));
  col.appendChild(grip);
}

function startColResize(e, col, side) {
  e.preventDefault();
  document.body.style.cursor = 'col-resize';
  document.body.style.userSelect = 'none';
  const onMove = (ev) => {
    const rect = col.getBoundingClientRect();
    const w = side === 'left' ? ev.clientX - rect.left : rect.right - ev.clientX;
    col.style.width = clamp(Math.round(w), 160, 700) + 'px';
  };
  const onUp = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    setSetting(side === 'left' ? 'colWidthLeft' : 'colWidthRight', parseInt(col.style.width, 10));
    for (const a of allAreas()) a.view?.requestMeasure();
  };
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
}

function startStackResize(e, col) {
  e.preventDefault();
  document.body.style.cursor = 'row-resize';
  document.body.style.userSelect = 'none';
  const wraps = [...col.querySelectorAll(':scope > .dock-unit')];
  const onMove = (ev) => {
    const rect = col.getBoundingClientRect();
    const frac = clamp((ev.clientY - rect.top) / rect.height, 0.15, 0.85);
    wraps[0].style.flex = `${frac} 1 0`;
    wraps[1].style.flex = `${1 - frac} 1 0`;
    col.dataset.split = String(frac);
  };
  const onUp = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    if (col.dataset.split) setSetting('stackSplit', Number(col.dataset.split));
  };
  document.addEventListener('mousemove', onMove);
  document.addEventListener('mouseup', onUp);
}

/** Notebooks oder Content ein- (Element) oder ausblenden (null). */
export function setUnit(name, element) {
  units[name] = element || null;
  layoutUnits();
  emit('entropy:unit-visibility', { unit: name, visible: !!element });
  updateToggleButtons();
}

export function refreshUnits() {
  layoutUnits();
}

/** Die Seite, an der Content haengt (links oder rechts), hat sich geaendert. */
export function setTocEdge(edge) {
  if (edge !== 'left' && edge !== 'right') return;
  setSetting('tocSide', edge);
  layoutUnits();
  emit('entropy:unit-visibility', { unit: 'toc', visible: !!units.toc });
}

// ---------- Knoepfe fuer Notebooks und Content (Reiterleiste) ----------

const NOTEBOOK_ICON = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">'
  + '<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h4.6l2 2h8.4A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" '
  + 'fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>'
  + '<path d="M3 10h18" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>';
const TOC_ICON = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" fill="none" stroke="currentColor" '
  + 'stroke-width="1.6" stroke-linecap="round"><path d="M4 6h2M9 6h11M4 12h2M9 12h11M4 18h2M9 18h11"/></svg>';

function createToggleButtons() {
  nbBtn = el('button', 'tab-bar-btn');
  nbBtn.title = 'Notebooks ein-/ausblenden';
  nbBtn.innerHTML = NOTEBOOK_ICON;
  nbBtn.addEventListener('click', () => execute('notebooks:toggle'));

  tocBtn = el('button', 'tab-bar-btn');
  tocBtn.title = 'Content ein-/ausblenden';
  tocBtn.innerHTML = TOC_ICON;
  tocBtn.addEventListener('click', () => {
    if (tocBtn.classList.contains('unavailable')) return;
    execute('toc:toggle');
  });
}

function mountToggleButtons() {
  const first = getArea(leaves(tree || leaf(''))[0]);
  if (!first || !nbBtn) return;
  first.tabbar.actions.append(nbBtn, tocBtn);
  updateToggleButtons();
}

export function updateToggleButtons() {
  if (!nbBtn) return;
  nbBtn.classList.toggle('active', !!units.notebooks);
  const tab = activeTabOf(getActiveArea());
  const mdActive = !tab || !isViewerTab(tab);
  tocBtn.classList.toggle('unavailable', !mdActive);
  tocBtn.classList.toggle('active', !!units.toc && mdActive);
  tocBtn.title = mdActive
    ? 'Content ein-/ausblenden'
    : 'Content gibt es nur fuer Markdown-Dateien';
}

// ---------- Ziehen ----------

dockApi.consumeDragFlag = () => {
  const f = dragFlag;
  dragFlag = false;
  return f;
};

function tabIndexAt(area, x) {
  const tabEls = [...area.tabbar.list.querySelectorAll('.tab')];
  for (let i = 0; i < tabEls.length; i++) {
    const r = tabEls[i].getBoundingClientRect();
    if (x < r.left + r.width / 2) return i;
  }
  return tabEls.length;
}

/** Reiter, Dateien aus dem Notebook und Dateien von aussen werden gleich behandelt. */
const isTabLike = (payload) => payload.kind === 'tabs' || payload.kind === 'file' || payload.kind === 'external';

/** Welche Kennung bekommt der Bereich, der beim Ablegen entsteht oder wandert? */
function movingIdOf(payload) {
  if (payload.kind === 'area') return payload.areaId;
  if (payload.kind === 'tabs') {
    const src = getArea(payload.areaId);
    if (src && payload.tabIds.length === src.tabs.length) return src.id;
  }
  return '__neu__';
}

/** Ablegen am Rand eines Bereichs (aeussere Viertel); sonst null. */
function areaEdgeAt(area, x, y, payload) {
  if (payload.kind === 'area' && payload.areaId === area.id) return null;
  const rect = area.el.getBoundingClientRect();
  const fx = (x - rect.left) / rect.width;
  const fy = (y - rect.top) / rect.height;
  const edge = fx < 0.25 ? 'left' : fx > 0.75 ? 'right' : fy < 0.25 ? 'top' : fy > 0.75 ? 'bottom' : null;
  return edge ? { type: 'edge', area, edge, rect } : null;
}

function computeTarget(x, y, payload) {
  const body = $('body').getBoundingClientRect();

  // Notebooks und Content: linker oder rechter Rand (stehen dort untereinander)
  if (payload.kind === 'toc' || payload.kind === 'notebooks') {
    const fx = (x - body.left) / body.width;
    const edge = fx < 0.35 ? 'left' : fx > 0.65 ? 'right' : null;
    return edge ? { type: 'unit-edge', edge } : null;
  }

  const treeRect = $('area-tree').getBoundingClientRect();
  const inTree = x >= treeRect.left && x <= treeRect.right && y >= treeRect.top && y <= treeRect.bottom;
  if (!inTree) return null;

  const hit = document.elementFromPoint(x, y)?.closest('.area');
  const area = hit ? getArea(hit.dataset.areaId) : null;
  if (!area) return null;
  const rect = area.el.getBoundingClientRect();
  const bar = area.tabbar.el.getBoundingClientRect();

  // Reiterleiste eines Bereichs hat Vorrang (einsortieren)
  if (isTabLike(payload) && y >= bar.top && y <= bar.bottom) {
    return { type: 'tabs', area, index: tabIndexAt(area, x), rect: bar };
  }

  // Schmale Randstreifen: an den Rand des ganzen Baums andocken (oben ist die Reiterleiste)
  const m = 22;
  if (allAreas().length > 1 || isTabLike(payload)) {
    const rootEdge = x - treeRect.left < m ? 'left' : treeRect.right - x < m ? 'right' : treeRect.bottom - y < m ? 'bottom' : null;
    if (rootEdge) {
      // Gleiches Ergebnis wie am Rand des Bereichs: nur den Vorschlag am Bereich zeigen
      if (!(payload.kind === 'area' && payload.areaId === area.id)
        && sameLayout(tree, movingIdOf(payload), { targetId: area.id, edge: rootEdge }, { targetId: null, edge: rootEdge })) {
        return { type: 'edge', area, edge: rootEdge, rect };
      }
      return { type: 'root', edge: rootEdge };
    }
  }

  const edgeTarget = areaEdgeAt(area, x, y, payload);
  if (edgeTarget) return edgeTarget;
  if (isTabLike(payload)) return { type: 'merge', area, rect };
  return null;
}

function overlayRect(target) {
  if (target.type === 'unit-edge') {
    const body = $('body').getBoundingClientRect();
    const w = body.width * 0.3;
    return target.edge === 'left'
      ? { l: body.left, t: body.top, w, h: body.height }
      : { l: body.right - w, t: body.top, w, h: body.height };
  }
  if (target.type === 'root') {
    const t = $('area-tree').getBoundingClientRect();
    const w = t.width * 0.3;
    const h = t.height * 0.3;
    return {
      left: { l: t.left, t: t.top, w, h: t.height },
      right: { l: t.right - w, t: t.top, w, h: t.height },
      top: { l: t.left, t: t.top, w: t.width, h },
      bottom: { l: t.left, t: t.bottom - h, w: t.width, h },
    }[target.edge];
  }
  const r = target.rect;
  if (target.type === 'edge') {
    const w = r.width / 2;
    const h = r.height / 2;
    return {
      left: { l: r.left, t: r.top, w, h: r.height },
      right: { l: r.left + w, t: r.top, w, h: r.height },
      top: { l: r.left, t: r.top, w: r.width, h },
      bottom: { l: r.left, t: r.top + h, w: r.width, h },
    }[target.edge];
  }
  if (target.type === 'tabs') {
    const tabEls = [...target.area.tabbar.list.querySelectorAll('.tab')];
    let x = target.rect.left + 4;
    if (tabEls.length) {
      const ref = tabEls[Math.min(target.index, tabEls.length - 1)].getBoundingClientRect();
      x = target.index >= tabEls.length ? ref.right : ref.left;
    }
    return { l: x - 1, t: target.rect.top, w: 3, h: target.rect.height };
  }
  return { l: r.left, t: r.top, w: r.width, h: r.height };
}

// Vorschau der Zielzone (beim Ziehen mit der Maus und beim Ziehen von aussen)
let overlayEl = null;

function showOverlay(target) {
  if (!target) { hideOverlay(); return; }
  if (!overlayEl) {
    overlayEl = el('div', 'dock-overlay');
    document.body.appendChild(overlayEl);
  }
  const r = overlayRect(target);
  overlayEl.style.display = 'block';
  overlayEl.style.left = r.l + 'px';
  overlayEl.style.top = r.t + 'px';
  overlayEl.style.width = r.w + 'px';
  overlayEl.style.height = r.h + 'px';
  overlayEl.classList.toggle('dock-overlay-line', target.type === 'tabs');
}

function hideOverlay() {
  overlayEl?.remove();
  overlayEl = null;
}

function beginDrag(e, payload, label) {
  if (e.button !== 0) return;
  // Keine Textmarkierung beim Ziehen: schon beim Druecken unterdruecken, bei Ziehbeginn loeschen
  e.preventDefault();
  document.body.classList.add('dock-pressing');
  const startX = e.clientX;
  const startY = e.clientY;
  let started = false;
  let ghost = null;
  let target = null;

  const cleanup = () => {
    document.removeEventListener('mousemove', onMove, true);
    document.removeEventListener('mouseup', onUp, true);
    document.removeEventListener('keydown', onKey, true);
    document.body.classList.remove('dock-dragging', 'dock-pressing');
    ghost?.remove();
    hideOverlay();
  };

  const onMove = (ev) => {
    if (!started) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 6) return;
      started = true;
      window.getSelection()?.removeAllRanges();
      document.body.classList.add('dock-dragging');
      ghost = el('div', 'dock-ghost', label);
      document.body.appendChild(ghost);
    }
    ev.preventDefault();
    ghost.style.left = ev.clientX + 12 + 'px';
    ghost.style.top = ev.clientY + 8 + 'px';
    target = computeTarget(ev.clientX, ev.clientY, payload);
    showOverlay(target);
  };

  const onUp = async () => {
    const drop = started ? target : null;
    const wasStarted = started;
    cleanup();
    if (!wasStarted) return;
    dragFlag = true;
    setTimeout(() => { dragFlag = false; }, 60);
    if (drop) await applyDrop(payload, drop);
  };

  const onKey = (ev) => {
    if (ev.key === 'Escape') { target = null; started = true; cleanup(); }
  };

  document.addEventListener('mousemove', onMove, true);
  document.addEventListener('mouseup', onUp, true);
  document.addEventListener('keydown', onKey, true);
}

async function applyDrop(payload, t) {
  if (payload.kind === 'toc') {
    setTocEdge(t.edge);
    return;
  }
  if (payload.kind === 'notebooks') {
    await execute('notebooks:set-side', t.edge);
    return;
  }
  if (payload.kind === 'area') {
    if (t.type === 'edge') moveArea(payload.areaId, t.area.id, t.edge);
    else if (t.type === 'root') moveArea(payload.areaId, null, t.edge);
    return;
  }
  if (payload.kind === 'file' || payload.kind === 'external') {
    await dropPaths(payload.paths, t);
    return;
  }
  const ids = payload.tabIds;
  if (t.type === 'tabs') await moveTabs(ids, t.area, t.index);
  else if (t.type === 'merge') await moveTabs(ids, t.area);
  else if (t.type === 'edge') await moveTabsToNewArea(ids, t.area.id, t.edge);
  else if (t.type === 'root') await moveTabsToNewArea(ids, null, t.edge);
}

/**
 * Oeffnet Dateien an der Zielzone (Reiterleiste, Mitte eines Bereichs oder Rand = neuer Bereich).
 * Ist eine Datei schon offen, wird ihr Reiter dorthin verschoben.
 */
async function dropPaths(paths, t) {
  const open = (path) => allTabs().find(x => x.meta?.path === path);
  const usable = paths.filter(p => open(p) || fileKind(p) !== 'external');
  if (!usable.length) return;

  let area = t.area;
  let newArea = null;
  if (t.type === 'edge' || t.type === 'root') {
    newArea = dockApi.createAreaAt(t.type === 'edge' ? t.area.id : null, t.edge);
    area = newArea;
  }
  let index = t.type === 'tabs' ? t.index : null;
  let opened = 0;
  for (const path of usable) {
    const existing = open(path);
    let id = null;
    if (existing) {
      id = existing.id;
      await moveTabs([id], area, index ?? undefined);
    } else {
      id = await execute('files:open', path, area.id).catch(() => null);
      if (typeof id === 'number' && index != null) await moveTabs([id], area, index);
    }
    if (typeof id === 'number') {
      opened++;
      if (index != null) index++;
    }
  }
  if (newArea && !opened && !newArea.tabs.length) removeArea(newArea.id);
}
dockApi.dropPaths = (paths, area) => dropPaths(paths, { type: 'merge', area });

/** Reiter ziehen (aus tabs.js). */
dockApi.beginTabDrag = (e, area, ids) => {
  const tab = area.tabs.find(t => t.id === ids[0]);
  const label = ids.length > 1 ? `${ids.length} Reiter` : (tab?.name || '');
  beginDrag(e, { kind: 'tabs', areaId: area.id, tabIds: ids }, label);
};

/** Datei aus dem Notebook ziehen (aus notebooks.js). */
export function beginFileDrag(e, path) {
  beginDrag(e, { kind: 'file', paths: [path] }, baseName(path));
}

/** Kopfzeile von Content ziehen (aus toc.js). */
export function beginTocDrag(e) {
  beginDrag(e, { kind: 'toc' }, 'Content');
}

/** Kopfzeile der Notebooks ziehen (aus notebooks.js). */
export function beginNotebooksDrag(e) {
  beginDrag(e, { kind: 'notebooks' }, 'Notebooks');
}

function attachAreaDrag(area) {
  const bar = area.tabbar.el;
  bar.addEventListener('mousedown', (e) => {
    if (e.target !== bar && e.target !== area.tabbar.list && e.target !== area.tabbar.controls) return;
    beginDrag(e, { kind: 'area', areaId: area.id }, 'Datei-Bereich');
  });
}

// ---------- Dateien von aussen (Dateimanager) ----------
// Tauri faengt Datei-Drops ab; das Fenster bekommt eigene Ereignisse mit Pfaden und Position.

async function initExternalDrop() {
  if (!window.__TAURI_INTERNALS__) return;
  try {
    const { getCurrentWebview } = await import(/* @vite-ignore */ '@tauri-apps/api/webview');
    let paths = [];
    const point = (p) => {
      const k = window.devicePixelRatio || 1;
      return p.position ? { x: p.position.x / k, y: p.position.y / k } : null;
    };
    await getCurrentWebview().onDragDropEvent(async (event) => {
      const p = event.payload;
      if (p.type === 'leave') { hideOverlay(); return; }
      if (p.type === 'enter') paths = p.paths || [];
      const pt = point(p);
      if (p.type === 'enter' || p.type === 'over') {
        showOverlay(pt ? computeTarget(pt.x, pt.y, { kind: 'external', paths }) : null);
        return;
      }
      if (p.type !== 'drop') return;
      hideOverlay();
      const dropped = p.paths?.length ? p.paths : paths;
      paths = [];
      const t = pt ? computeTarget(pt.x, pt.y, { kind: 'external', paths: dropped }) : null;
      if (!t || !dropped.length) return;
      // Mitte eines Bereichs mit offener Markdown-Datei: erst fragen (Oeffnen oder Einfuegen)
      const tab = t.type === 'merge' ? activeTabOf(t.area) : null;
      if (tab && !isViewerTab(tab)) {
        setActiveArea(t.area);
        await execute('drop:choose', dropped, t.area.id);
      } else {
        await dropPaths(dropped, t);
      }
    });
  } catch (err) {
    console.warn('Ziehen von Dateien von aussen nicht verfuegbar:', err);
  }
}

// ---------- Speichern und Wiederherstellen des letzten Standes ----------

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveLayout, 300);
}

/** Speichert sofort (beim Beenden). */
export function saveLayoutNow() {
  clearTimeout(saveTimer);
  saveLayout();
}

function saveLayout() {
  // Solange der letzte Stand noch wiederhergestellt wird, darf er nicht ueberschrieben werden
  if (!tree || restoring) return;
  const areas = {};
  for (const a of allAreas()) {
    const { tabs, active } = snapshotTabs(a);
    areas[a.id] = { viewMode: a.viewMode, split: a.split, active, tabs };
  }
  setSetting('dockLayout', { v: SESSION_VERSION, tree, areas, active: getActiveArea()?.id });
}

let restored = null;
let restoring = false;

/** Baut die Datei-Bereiche aus dem gespeicherten Stand (oder einen einzelnen Bereich). */
export function initDock() {
  const session = normalizeSession(getSetting('dockLayout'));
  if (session) {
    for (const id of leaves(session.tree)) {
      const s = session.areas[id];
      buildArea({ id, viewMode: s.viewMode, split: s.split });
    }
    tree = session.tree;
    restored = session;
    restoring = true;
  } else {
    const area = buildArea({ id: newAreaId() });
    tree = leaf(area.id);
  }
  for (const area of allAreas()) attachAreaDrag(area);

  dockApi.createAreaAt = (targetId, edge) => {
    const a = createAreaAt(targetId, edge);
    attachAreaDrag(a);
    return a;
  };
  dockApi.moveArea = moveArea;
  dockApi.removeArea = removeArea;
  dockApi.closeArea = closeArea;

  createToggleButtons();
  renderTree();
  setActiveArea(restored && getArea(restored.active) ? restored.active : leaves(tree)[0]);

  document.addEventListener('entropy:layout-changed', scheduleSave);
  document.addEventListener('entropy:area-active', () => { updateToggleButtons(); scheduleSave(); });
  document.addEventListener('entropy:tab-activated', () => { updateToggleButtons(); scheduleSave(); });
  document.addEventListener('entropy:tab-edited', scheduleSave);
  document.addEventListener('entropy:tabs-changed', scheduleSave);
  window.addEventListener('resize', () => { for (const a of allAreas()) a.view?.requestMeasure(); });
  window.addEventListener('blur', saveLayoutNow);
  window.addEventListener('pagehide', saveLayoutNow);
  initExternalDrop();
}

/** Oeffnet einen gespeicherten Reiter wieder. Gibt die Reiter-Id zurueck oder null (Datei fehlt). */
async function restoreTab(spec, area) {
  const inTauri = !!window.__TAURI_INTERNALS__;
  const opts = { pinned: spec.pinned, group: spec.group, zoom: spec.zoom, cursor: spec.cursor, scroll: spec.scroll };
  const draft = spec.draftId ? drafts.load(spec.draftId) : null;
  try {
    if (spec.path) {
      const kind = fileKind(spec.path);
      const name = baseName(spec.path);
      if (kind === 'pdf' || kind === 'sheet') {
        if (!inTauri) return null;
        const { exists } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
        if (!(await exists(spec.path))) return null;
        return await execute('tabs:open', name, '', { path: spec.path, viewer: kind }, area.id, opts);
      }
      if (!isEditorKind(kind)) return null;
      let disk = null;
      if (inTauri) {
        const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
        disk = await readTextFile(spec.path).catch(() => null);
      }
      // Entwurf mit anderem Text als die Platte: ungespeicherte Aenderungen kehren zurueck
      if (draft && draft.text !== disk) {
        const known = draft.base ?? disk;
        return await execute('tabs:open', name, draft.text, { path: spec.path }, area.id, {
          ...opts, dirty: true, disk: known, draftId: spec.draftId,
          // Die Datei hat sich seit dem Entwurf von aussen geaendert: gelber Hinweis
          conflict: disk != null && known != null && disk !== known,
        });
      }
      if (spec.draftId) drafts.remove(spec.draftId);
      if (disk == null) return null; // Datei fehlt oder ist nicht lesbar
      return await execute('tabs:open', name, disk, { path: spec.path }, area.id, opts);
    }
    // Neue, nie gespeicherte Datei: nur als Entwurf
    if (!draft) return null;
    return await execute('tabs:open', spec.name || draft.name || 'Unbenannt.md', draft.text, {}, area.id, {
      ...opts, dirty: true, disk: null, draftId: spec.draftId,
    });
  } catch (err) {
    console.warn('Reiter konnte nicht wiederhergestellt werden:', spec.path || spec.name, err);
    return null;
  }
}

/**
 * Stellt den letzten Stand wieder her: alle Reiter in ihren Bereichen, Reihenfolge, aktiver
 * Reiter je Bereich, angeheftet, Gruppen, Zoom, Cursor und Scrollposition. Fehlende Dateien
 * werden uebersprungen; ungespeicherte Entwuerfe kommen zurueck.
 */
export async function restoreSession() {
  if (!restored) { restoring = false; return; }
  const session = restored;
  const original = getActiveArea();
  try {
    const activeIds = {};
    for (const id of leaves(tree)) {
      const spec = session.areas[id];
      const area = getArea(id);
      if (!spec || !area) continue;
      setActiveArea(area);
      const ids = [];
      for (const tabSpec of spec.tabs) ids.push(await restoreTab(tabSpec, area));
      if (spec.active >= 0 && typeof ids[spec.active] === 'number') activeIds[id] = ids[spec.active];
      else activeIds[id] = ids.filter(x => typeof x === 'number').pop();
    }
    for (const tabId of Object.values(activeIds)) {
      if (typeof tabId === 'number') await execute('tabs:activate', tabId);
    }
    // Bereiche ohne einen wiederhergestellten Reiter entfallen (der letzte bleibt)
    for (const id of leaves(tree)) {
      const area = getArea(id);
      if (area && !area.tabs.length && allAreas().length > 1) removeArea(id);
    }
  } finally {
    restoring = false;
  }
  setActiveArea(getArea(session.active) || original || leaves(tree)[0]);
  // Entwuerfe, die zu keinem Reiter mehr gehoeren, aufraeumen
  drafts.prune(allTabs().map(t => t.draftId).filter(Boolean));
  saveLayout();
}
