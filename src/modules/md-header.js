// Kopfzeile fuer Markdown- und Text-Tabs eines Datei-Bereichs, im Design der
// Viewer-Kopfzeile: links Dateiname, rechts die Menues, die nur fuer Markdown
// gelten. Darunter sitzt die Markdown-Leiste (icon-toolbar.js). Bei PDF- und
// Tabellen-Tabs blendet das Stylesheet beide aus (Klasse viewer-active am Bereich).

import { register, execute, has } from '../command-bus.js';
import { MD_MENUS } from '../logic/menus.js';
import { showMenuAt } from './popup-menu.js';
import { showOpenWithMenu } from './file-open.js';
import { getActiveArea } from './area-registry.js';
import { setupBarOverflow } from './bar-overflow.js';

const SPLIT_RATIOS = [50, 34, 66];

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export function createMdHeader(area) {
  const header = area.header;
  header.classList.add('viewer-bar');
  const titleEl = el('span', 'viewer-title', '');
  header.append(titleEl, el('span', 'viewer-spacer'));
  let activeTab = null;

  const overflow = [];
  for (const group of MD_MENUS) {
    const btn = el('button', 'sheet-btn', group.label + ' ▾');
    btn.addEventListener('mousedown', e => e.preventDefault());
    btn.addEventListener('click', () => showMenuAt(btn, group.items.map(toMenuItem)));
    header.appendChild(btn);
    overflow.push({ el: btn, menuItem: () => ({ label: group.label, submenu: group.items.map(toMenuItem) }) });
  }

  const showOpenWith = (anchor) => {
    const r = anchor.getBoundingClientRect();
    const path = activeTab?.meta?.path;
    if (path) showOpenWithMenu(path, r.left, r.bottom + 2);
    else showMenuAt(anchor, [{ label: 'Datei ist noch nicht gespeichert', disabled: true }]);
  };
  const openWith = el('button', 'sheet-btn', 'Oeffnen mit ▾');
  openWith.title = 'In einem anderen Programm oeffnen';
  openWith.addEventListener('click', () => showOpenWith(openWith));
  header.appendChild(openWith);
  overflow.push({ el: openWith, menuItem: (anchor) => ({ label: 'Oeffnen mit', action: () => showOpenWith(anchor) }) });
  const fit = setupBarOverflow(header, overflow);

  area.mdHeader = {
    update(tab) {
      activeTab = tab || null;
      titleEl.textContent = tab?.name || '';
      titleEl.title = tab?.meta?.path || tab?.name || '';
      titleEl.classList.toggle('dirty', !!tab?.dirty);
      fit.refresh();
    },
    setDirty(dirty) { titleEl.classList.toggle('dirty', !!dirty); },
  };

  let splitIndex = 0;
  area.cycleSplit = () => {
    splitIndex = (splitIndex + 1) % SPLIT_RATIOS.length;
    area.setSplit(SPLIT_RATIOS[splitIndex]);
  };
}

export function registerMdHeaderCommands() {
  register('view:cycle-split', async () => getActiveArea()?.cycleSplit());
}

function toMenuItem(item) {
  if (item.type === 'separator') return '-';
  return {
    label: item.label,
    shortcut: item.shortcut,
    disabled: !has(item.cmd),
    action: () => execute(item.cmd).catch(err => console.error(err)),
  };
}
