// Andock-System: ordnet Datei-Bereiche (Baum), Notebooks und Inhaltsverzeichnis an.
//
//   #body
//     #col-left | #center (#row-top, #area-tree, #row-bottom) | #col-right
//
// - Datei-Bereiche liegen im Baum #area-tree (dock-model.js), beliebig teilbar.
// - Notebooks: fester Rand-Bereich, links oder rechts nach Einstellung, ganz aussen.
// - Inhaltsverzeichnis: an einem der vier Raender. Liegt es am selben Rand wie die
//   Notebooks, stehen beide untereinander in einer Spalte.
// - Verschieben per Symbol (Kopfzeile) oder per Maus ziehen (Reiter, Bereich, Verzeichnis).

import { execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import {
  allAreas, getArea, getActiveArea, setActiveArea, activeTabOf, areaOfTab, isViewerTab, dockApi, emit,
} from './area-registry.js';
import { buildArea, destroyArea, newAreaId } from './areas.js';
import { moveTabs, moveTabsToNewArea } from './tabs.js';
import {
  leaf, leaves, removeLeaf, insertAt, insertAtRoot, moveLeaf, isValidTree, setSizesAt,
} from '../logic/dock-model.js';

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
  const area = buildArea({ zoom: active?.zoom, split: active?.split });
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

// ---------- Einheiten am Rand (Notebooks, Inhaltsverzeichnis) ----------

const colWidth = (side) => clamp(Number(getSetting(side === 'left' ? 'colWidthLeft' : 'colWidthRight')) || 260, 160, 700);
const rowHeight = (side) => clamp(Number(getSetting(side === 'top' ? 'rowHeightTop' : 'rowHeightBottom')) || 160, 80, 600);

function tocEdge() {
  const e = getSetting('tocSide');
  return ['left', 'right', 'top', 'bottom'].includes(e) ? e : 'right';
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
  for (const side of ['top', 'bottom']) {
    const box = $(`row-${side}`);
    box.textContent = '';
    if (units.toc && tocEdge() === side) {
      box.style.display = 'flex';
      box.style.height = rowHeight(side) + 'px';
      const wrap = el('div', 'dock-unit');
      wrap.appendChild(units.toc);
      const grip = el('div', `row-resizer row-resizer-${side}`);
      grip.addEventListener('mousedown', (e) => startRowResize(e, box, side));
      if (side === 'top') box.append(wrap, grip); else box.append(grip, wrap);
    } else {
      box.style.display = 'none';
    }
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

function startRowResize(e, box, side) {
  e.preventDefault();
  document.body.style.cursor = 'row-resize';
  document.body.style.userSelect = 'none';
  const onMove = (ev) => {
    const rect = box.getBoundingClientRect();
    const h = side === 'top' ? ev.clientY - rect.top : rect.bottom - ev.clientY;
    box.style.height = clamp(Math.round(h), 80, 600) + 'px';
  };
  const onUp = () => {
    document.removeEventListener('mousemove', onMove);
    document.removeEventListener('mouseup', onUp);
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    setSetting(side === 'top' ? 'rowHeightTop' : 'rowHeightBottom', parseInt(box.style.height, 10));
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

/** Notebooks oder Inhaltsverzeichnis ein- (Element) oder ausblenden (null). */
export function setUnit(name, element) {
  units[name] = element || null;
  layoutUnits();
  emit('entropy:unit-visibility', { unit: name, visible: !!element });
  updateToggleButtons();
}

export function refreshUnits() {
  layoutUnits();
}

/** Der Rand, an dem das Inhaltsverzeichnis haengt, hat sich geaendert. */
export function setTocEdge(edge) {
  if (!['left', 'right', 'top', 'bottom'].includes(edge)) return;
  setSetting('tocSide', edge);
  layoutUnits();
  emit('entropy:unit-visibility', { unit: 'toc', visible: !!units.toc });
}

// ---------- Knoepfe fuer Notebooks und Inhaltsverzeichnis (Reiterleiste) ----------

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
  tocBtn.title = 'Inhaltsverzeichnis ein-/ausblenden';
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
    ? 'Inhaltsverzeichnis ein-/ausblenden'
    : 'Inhaltsverzeichnis gibt es nur fuer Markdown-Dateien';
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

function computeTarget(x, y, payload) {
  const body = $('body').getBoundingClientRect();

  if (payload.kind === 'toc') {
    const fx = (x - body.left) / body.width;
    const fy = (y - body.top) / body.height;
    const edge = fx < 0.25 ? 'left' : fx > 0.75 ? 'right' : fy < 0.35 ? 'top' : fy > 0.65 ? 'bottom' : null;
    return edge ? { type: 'toc-edge', edge } : null;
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
  if (payload.kind === 'tabs' && y >= bar.top && y <= bar.bottom) {
    return { type: 'tabs', area, index: tabIndexAt(area, x), rect: bar };
  }

  // Schmale Randstreifen: an den Rand des ganzen Baums andocken (oben ist die Reiterleiste)
  const m = 22;
  if (allAreas().length > 1 || payload.kind === 'tabs') {
    if (x - treeRect.left < m) return { type: 'root', edge: 'left' };
    if (treeRect.right - x < m) return { type: 'root', edge: 'right' };
    if (treeRect.bottom - y < m) return { type: 'root', edge: 'bottom' };
  }

  const fx = (x - rect.left) / rect.width;
  const fy = (y - rect.top) / rect.height;
  const edge = fx < 0.25 ? 'left' : fx > 0.75 ? 'right' : fy < 0.25 ? 'top' : fy > 0.75 ? 'bottom' : null;
  if (edge) {
    if (payload.kind === 'area' && payload.areaId === area.id) return null;
    return { type: 'edge', area, edge, rect };
  }
  if (payload.kind === 'tabs') return { type: 'merge', area, rect };
  return null;
}

function overlayRect(target) {
  const body = $('body').getBoundingClientRect();
  if (target.type === 'toc-edge') {
    const w = body.width * 0.3;
    const h = body.height * 0.3;
    return {
      left: { l: body.left, t: body.top, w, h: body.height },
      right: { l: body.right - w, t: body.top, w, h: body.height },
      top: { l: body.left, t: body.top, w: body.width, h },
      bottom: { l: body.left, t: body.bottom - h, w: body.width, h },
    }[target.edge];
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

function beginDrag(e, payload, label) {
  if (e.button !== 0) return;
  const startX = e.clientX;
  const startY = e.clientY;
  let started = false;
  let ghost = null;
  let overlay = null;
  let target = null;

  const cleanup = () => {
    document.removeEventListener('mousemove', onMove, true);
    document.removeEventListener('mouseup', onUp, true);
    document.removeEventListener('keydown', onKey, true);
    document.body.classList.remove('dock-dragging');
    ghost?.remove();
    overlay?.remove();
  };

  const onMove = (ev) => {
    if (!started) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 6) return;
      started = true;
      document.body.classList.add('dock-dragging');
      ghost = el('div', 'dock-ghost', label);
      overlay = el('div', 'dock-overlay');
      document.body.append(ghost, overlay);
    }
    ev.preventDefault();
    ghost.style.left = ev.clientX + 12 + 'px';
    ghost.style.top = ev.clientY + 8 + 'px';
    target = computeTarget(ev.clientX, ev.clientY, payload);
    if (!target) { overlay.style.display = 'none'; return; }
    const r = overlayRect(target);
    overlay.style.display = 'block';
    overlay.style.left = r.l + 'px';
    overlay.style.top = r.t + 'px';
    overlay.style.width = r.w + 'px';
    overlay.style.height = r.h + 'px';
    overlay.classList.toggle('dock-overlay-line', target.type === 'tabs');
  };

  const onUp = async () => {
    const drop = started ? target : null;
    cleanup();
    if (!started) return;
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
  if (payload.kind === 'area') {
    if (t.type === 'edge') moveArea(payload.areaId, t.area.id, t.edge);
    else if (t.type === 'root') moveArea(payload.areaId, null, t.edge);
    return;
  }
  const ids = payload.tabIds;
  if (t.type === 'tabs') await moveTabs(ids, t.area, t.index);
  else if (t.type === 'merge') await moveTabs(ids, t.area);
  else if (t.type === 'edge') await moveTabsToNewArea(ids, t.area.id, t.edge);
  else if (t.type === 'root') await moveTabsToNewArea(ids, null, t.edge);
}

/** Reiter ziehen (aus tabs.js). */
dockApi.beginTabDrag = (e, area, ids) => {
  const tab = area.tabs.find(t => t.id === ids[0]);
  const label = ids.length > 1 ? `${ids.length} Reiter` : (tab?.name || '');
  beginDrag(e, { kind: 'tabs', areaId: area.id, tabIds: ids }, label);
};

/** Kopfzeile des Inhaltsverzeichnisses ziehen (aus toc.js). */
export function beginTocDrag(e) {
  beginDrag(e, { kind: 'toc' }, 'Inhaltsverzeichnis');
}

function attachAreaDrag(area) {
  const bar = area.tabbar.el;
  bar.addEventListener('mousedown', (e) => {
    if (e.target !== bar && e.target !== area.tabbar.list && e.target !== area.tabbar.controls) return;
    beginDrag(e, { kind: 'area', areaId: area.id }, 'Datei-Bereich');
  });
}

// ---------- Speichern und Wiederherstellen ----------

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveLayout, 300);
}

function saveLayout() {
  if (!tree) return;
  const areas = {};
  for (const a of allAreas()) {
    areas[a.id] = {
      zoom: a.zoom,
      viewMode: a.viewMode,
      split: a.split,
      pinned: a.tabs.filter(t => t.pinned && t.meta?.path && !t.meta.viewer).map(t => t.meta.path),
      pinnedViewers: a.tabs.filter(t => t.pinned && t.meta?.path && t.meta.viewer).map(t => t.meta.path),
    };
  }
  setSetting('dockLayout', { v: 1, tree, areas, active: getActiveArea()?.id });
}

let restored = null;

/** Baut die Datei-Bereiche aus den Einstellungen (oder einen einzelnen Bereich). */
export function initDock() {
  const saved = getSetting('dockLayout');
  const valid = saved && saved.v === 1 && isValidTree(saved.tree) && saved.areas && typeof saved.areas === 'object';
  if (valid) {
    // Nur Bereiche mit angehefteten Dateien kehren zurueck (plus der erste); offene Reiter nicht.
    const ids = leaves(saved.tree);
    const hasPinned = (id) => (saved.areas[id]?.pinned?.length || 0) + (saved.areas[id]?.pinnedViewers?.length || 0) > 0;
    let kept = saved.tree;
    ids.forEach((id, i) => { if (i > 0 && !hasPinned(id)) kept = removeLeaf(kept, id); });
    for (const id of leaves(kept)) {
      const s = saved.areas[id] || {};
      buildArea({ id, zoom: s.zoom, viewMode: s.viewMode, split: s.split });
    }
    tree = kept;
    restored = saved;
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
  document.addEventListener('entropy:tab-activated', updateToggleButtons);
  window.addEventListener('resize', () => { for (const a of allAreas()) a.view?.requestMeasure(); });
}

/** Oeffnet die angehefteten Dateien wieder, jeweils im richtigen Bereich. */
export async function restorePinned() {
  if (!restored) return;
  const original = getActiveArea();
  for (const id of leaves(tree)) {
    const spec = restored.areas?.[id];
    const area = getArea(id);
    if (!spec || !area) continue;
    setActiveArea(area);
    for (const path of [...(spec.pinned || []), ...(spec.pinnedViewers || [])]) {
      try {
        const tabId = await execute('files:open', path);
        if (typeof tabId === 'number') await execute('tabs:pin', tabId, true);
      } catch { /* Datei nicht mehr vorhanden */ }
    }
  }
  const wanted = getArea(restored.active) || original;
  if (wanted) setActiveArea(wanted);
}

