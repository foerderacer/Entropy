// Kopfzeile fuer Markdown- und Text-Tabs, im Design der Viewer-Kopfzeile:
// links Dateiname, rechts die Menues, die nur fuer Markdown gelten.
// Darunter sitzt die Markdown-Leiste (icon-toolbar.js). Bei PDF- und
// Tabellen-Tabs blendet viewer.js beide aus (Klasse viewer-hidden).

import { register, execute, has } from '../command-bus.js';
import { MD_MENUS } from '../logic/menus.js';
import { showMenuAt } from './popup-menu.js';
import { showOpenWithMenu } from './file-open.js';

const SPLIT_RATIOS = ['50-50', '34-66', '66-34'];

let header = null;
let titleEl = null;
let activeTab = null;
let splitIndex = 0;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export function initMdHeader() {
  const toolbar = document.getElementById('icon-toolbar');
  if (!toolbar) return;

  header = el('div', 'viewer-bar');
  header.id = 'md-header';
  titleEl = el('span', 'viewer-title', '');
  header.append(titleEl, el('span', 'viewer-spacer'));

  for (const group of MD_MENUS) {
    const btn = el('button', 'sheet-btn', group.label + ' ▾');
    btn.addEventListener('mousedown', e => e.preventDefault());
    btn.addEventListener('click', () => showMenuAt(btn, group.items.map(toMenuItem)));
    header.appendChild(btn);
  }

  const openWith = el('button', 'sheet-btn', 'Oeffnen mit ▾');
  openWith.title = 'In einem anderen Programm oeffnen';
  openWith.addEventListener('click', () => {
    const r = openWith.getBoundingClientRect();
    const path = activeTab?.meta?.path;
    if (path) showOpenWithMenu(path, r.left, r.bottom + 2);
    else showMenuAt(openWith, [{ label: 'Datei ist noch nicht gespeichert', disabled: true }]);
  });
  header.appendChild(openWith);

  toolbar.parentNode.insertBefore(header, toolbar);

  register('md-header:update', async (tab) => {
    activeTab = tab || null;
    titleEl.textContent = tab?.name || '';
    titleEl.title = tab?.meta?.path || tab?.name || '';
  });

  register('view:cycle-split', async () => {
    splitIndex = (splitIndex + 1) % SPLIT_RATIOS.length;
    await execute('view:set-split', SPLIT_RATIOS[splitIndex]);
  });

  document.addEventListener('entropy:md-dirty', (e) => {
    titleEl.classList.toggle('dirty', !!e.detail);
  });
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
