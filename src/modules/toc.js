import { register, execute } from '../command-bus.js';
import { extractHeadings } from '../logic/headings.js';
import { getSetting, setSetting } from './settings.js';
import { getActiveArea, activeTabOf, isViewerTab } from './area-registry.js';
import { setUnit, buildCloseButton, beginTocDrag, setTocEdge, updateToggleButtons } from './dock.js';

// Content (frueher Inhaltsverzeichnis): Einheit links oder rechts, per Ziehen der Kopfzeile
// verschiebbar. Zeigt die Ueberschriften der Markdown-Datei im aktiven Bereich und
// aktualisiert sich bei neuer Datei, Reiter- oder Bereichswechsel und geaenderten
// Ueberschriften. Bei PDF und Tabellen blendet es sich aus und kommt zurueck, wenn es
// vorher an war. Ein Klick auf einen Eintrag stellt die Ueberschrift an den oberen Rand
// von Editor und Vorschau.

let panel = null;
let tocList = null;
let tocFilter = null;
let refreshTimer = null;

/** Soll der Nutzer-Schalter "an" gelten und ist der aktive Reiter Markdown? */
function shouldShow() {
  if (!getSetting('tocVisible')) return false;
  const tab = activeTabOf(getActiveArea());
  return !tab || !isViewerTab(tab);
}

function buildPanel() {
  panel = document.createElement('div');
  panel.id = 'toc-panel';
  panel.className = 'toc-panel side-panel';

  const header = document.createElement('div');
  header.className = 'side-panel-header';
  header.addEventListener('mousedown', (e) => {
    if (e.target.closest('.unit-btn')) return;
    beginTocDrag(e);
  });
  const title = document.createElement('span');
  title.textContent = 'Content';
  header.appendChild(title);
  header.appendChild(buildCloseButton(() => execute('toc:toggle'), 'Content schliessen'));

  tocFilter = document.createElement('input');
  tocFilter.type = 'text';
  tocFilter.placeholder = 'Filtern...';
  tocFilter.className = 'side-panel-filter';
  tocFilter.addEventListener('input', () => filterList(tocFilter.value));

  tocList = document.createElement('ul');
  tocList.className = 'toc-list';

  panel.append(header, tocFilter, tocList);
}

function sync() {
  const show = shouldShow();
  if (show && !panel) {
    buildPanel();
    setUnit('toc', panel);
    refreshToc();
  } else if (!show && panel) {
    panel = null;
    tocList = null;
    tocFilter = null;
    setUnit('toc', null);
  } else if (show) {
    refreshToc();
  }
  updateToggleButtons();
}

function scheduleRefresh() {
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(sync, 80);
}

function currentContent() {
  const area = getActiveArea();
  const tab = activeTabOf(area);
  if (!area || !tab || isViewerTab(tab)) return null;
  return area.view.state.doc.toString();
}

function refreshToc() {
  if (!panel) return;
  const content = currentContent();
  renderTocList(content == null ? [] : extractHeadings(content));
  if (tocFilter?.value) filterList(tocFilter.value);
}

export function initToc() {
  register('toc:toggle', async () => {
    setSetting('tocVisible', !getSetting('tocVisible'));
    sync();
    if (panel) tocFilter.focus();
  });

  register('toc:refresh', async () => sync());

  register('toc:set-side', async (side) => setTocEdge(side));

  document.addEventListener('entropy:doc-changed', (e) => {
    if (e.detail.areaId === getActiveArea()?.id) scheduleRefresh();
  });
  document.addEventListener('entropy:tab-activated', scheduleRefresh);
  document.addEventListener('entropy:area-active', scheduleRefresh);
  document.addEventListener('entropy:tabs-changed', scheduleRefresh);

  sync();
}

function renderTocList(headings) {
  if (!tocList) return;
  const scrollTop = tocList.scrollTop;
  tocList.innerHTML = '';
  if (!headings.length) {
    const li = document.createElement('li');
    li.textContent = 'Keine Ueberschriften.';
    li.className = 'toc-empty';
    tocList.appendChild(li);
    return;
  }

  const minLevel = Math.min(...headings.map(h => h.level));
  for (const h of headings) {
    const li = document.createElement('li');
    li.style.paddingLeft = `${(h.level - minLevel) * 16}px`;
    li.textContent = h.title;
    li.dataset.line = h.line;
    li.className = 'toc-item';
    li.addEventListener('click', () => {
      execute('editor:goto-line', h.line, true);
    });
    tocList.appendChild(li);
  }
  tocList.scrollTop = scrollTop;
}

function filterList(query) {
  if (!tocList) return;
  const lower = query.toLowerCase();
  for (const li of tocList.children) {
    if (li.classList.contains('toc-empty')) continue;
    li.style.display = li.textContent.toLowerCase().includes(lower) ? '' : 'none';
  }
}
