import { execute, has, register } from '../command-bus.js';
import { GLOBAL_MENUS, PLUGIN_MENU_LABEL, buildPluginItems, isMdOnlyCommand } from '../logic/menus.js';
import { getSetting } from './settings.js';
import { SHORTCUTS } from './shortcuts.js';
import { getActiveArea } from './area-registry.js';

let toolbarEl;
// Erweiterungen melden hier ihre Gruppe an. Sie
// erscheinen nicht als eigenes Menue, sondern im Menue "Plugins" neben Extras.
// Darstellung laut Einstellung "pluginMenuStyle": 'flat' (Ueberschrift +
// Eintraege, Standard) oder 'submenu' (je Erweiterung ein Untermenue).
const extraGroups = [];

export function registerExtraGroup(group) {
  const idx = extraGroups.findIndex(g => g.label === group.label);
  if (idx >= 0) extraGroups[idx] = group;
  else extraGroups.push(group);
  if (toolbarEl) render();
}

export function unregisterExtraGroup(label) {
  const idx = extraGroups.findIndex(g => g.label === label);
  if (idx >= 0) {
    extraGroups.splice(idx, 1);
    if (toolbarEl) render();
  }
}


export function initToolbar(container) {
  toolbarEl = container;
  register('toolbar:refresh', async () => render());
  render();
  document.addEventListener('keydown', handleKeydown);
}

function handleKeydown(e) {
  for (const sc of SHORTCUTS) {
    if (e.key !== sc.key) continue;
    if (sc.ctrl && !(e.ctrlKey || e.metaKey)) continue;
    if (!sc.ctrl && (e.ctrlKey || e.metaKey)) continue;
    if (sc.shift && !e.shiftKey) continue;
    if (!sc.shift && e.shiftKey && sc.key !== '+') continue;
    if (sc.alt && !e.altKey) continue;
    if (!sc.alt && e.altKey) continue;

    // Markdown-Kuerzel wirken nur, wenn ein Markdown-Tab aktiv ist
    if (isMdOnlyCommand(sc.cmd) && getActiveArea()?.viewerShown) return;
    e.preventDefault();
    dispatchShortcut(sc.cmd);
    return;
  }
}

async function dispatchShortcut(cmd) {
  if (cmd === 'cycle-tab-forward' || cmd === 'cycle-tab-backward') {
    const tabs = await execute('tabs:list');
    if (tabs.length < 2) return;
    const activeIdx = tabs.findIndex(t => t.active);
    const dir = cmd === 'cycle-tab-forward' ? 1 : -1;
    const next = tabs[(activeIdx + dir + tabs.length) % tabs.length];
    await execute('tabs:activate', next.id);
  } else if (cmd === 'close-active-tab') {
    const tab = await execute('tabs:get-active');
    if (tab) await execute('tabs:close', tab.id);
  } else {
    if (has(cmd)) await execute(cmd);
  }
}

function render() {
  toolbarEl.innerHTML = '';

  for (const group of GLOBAL_MENUS) {
    toolbarEl.appendChild(createDropdown(group.label, group.items));
  }
  toolbarEl.appendChild(createDropdown(PLUGIN_MENU_LABEL, pluginItems()));
}

function pluginItems() {
  return buildPluginItems(extraGroups, getSetting('pluginMenuStyle'));
}

function createDropdown(label, items) {
  const container = document.createElement('div');
  container.className = 'toolbar-dropdown';

  const trigger = document.createElement('button');
  trigger.className = 'toolbar-trigger';
  trigger.textContent = label;
  container.appendChild(trigger);

  const menu = document.createElement('div');
  menu.className = 'toolbar-menu';
  fillMenu(menu, items);

  trigger.addEventListener('click', (e) => {
    e.stopPropagation();
    const wasOpen = container.classList.contains('open');
    closeAllMenus();
    if (!wasOpen) container.classList.add('open');
  });

  container.appendChild(menu);
  return container;
}

function fillMenu(menu, items) {
  for (const item of items) {
    if (item.type === 'separator') {
      const sep = document.createElement('div');
      sep.className = 'toolbar-menu-separator';
      menu.appendChild(sep);
      continue;
    }

    if (item.type === 'heading') {
      const head = document.createElement('div');
      head.className = 'toolbar-menu-heading';
      head.textContent = item.label;
      menu.appendChild(head);
      continue;
    }

    if (item.submenu) {
      const row = document.createElement('div');
      row.className = 'toolbar-menu-item toolbar-menu-parent';
      const labelSpan = document.createElement('span');
      labelSpan.textContent = item.label;
      const arrow = document.createElement('span');
      arrow.className = 'toolbar-shortcut';
      arrow.textContent = '▸';
      row.append(labelSpan, arrow);
      const sub = document.createElement('div');
      sub.className = 'toolbar-menu toolbar-submenu';
      fillMenu(sub, item.submenu);
      row.appendChild(sub);
      row.addEventListener('click', (e) => e.stopPropagation());
      menu.appendChild(row);
      continue;
    }

    const row = document.createElement('div');
    row.className = 'toolbar-menu-item'
      + (item.disabled ? ' toolbar-menu-item-disabled' : '')
      + (item.indent ? ' toolbar-menu-item-indent' : '');

    const labelSpan = document.createElement('span');
    labelSpan.textContent = item.label;
    row.appendChild(labelSpan);

    if (item.shortcut) {
      const shortcutSpan = document.createElement('span');
      shortcutSpan.className = 'toolbar-shortcut';
      shortcutSpan.textContent = item.shortcut;
      row.appendChild(shortcutSpan);
    }

    if (!item.disabled) {
      row.addEventListener('click', async (e) => {
        e.stopPropagation();
        closeAllMenus();
        if (item.action) {
          await item.action();
        } else if (item.cmd && has(item.cmd)) {
          await execute(item.cmd);
        }
      });
    }

    menu.appendChild(row);
  }
}

function closeAllMenus() {
  document.querySelectorAll('.toolbar-dropdown.open').forEach(el => el.classList.remove('open'));
}

document.addEventListener('click', closeAllMenus);
