import { execute, has } from '../command-bus.js';
import { GLOBAL_MENUS, isMdOnlyCommand } from '../logic/menus.js';
import { SHORTCUTS } from './shortcuts.js';

let toolbarEl;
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
    if (isMdOnlyCommand(sc.cmd) && document.getElementById('viewer-pane')?.style.display === 'flex') return;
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
    await execute('tabs:open', next.name, null, next.meta);
  } else if (cmd === 'close-active-tab') {
    const tab = await execute('tabs:get-active');
    if (tab) await execute('tabs:close', tab.id);
  } else {
    if (has(cmd)) await execute(cmd);
  }
}

function render() {
  toolbarEl.innerHTML = '';

  const groups = GLOBAL_MENUS;

  for (const group of [...groups, ...extraGroups]) {
    const dropdown = createDropdown(group.label, group.items);
    toolbarEl.appendChild(dropdown);
  }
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

  for (const item of items) {
    if (item.type === 'separator') {
      const sep = document.createElement('div');
      sep.className = 'toolbar-menu-separator';
      menu.appendChild(sep);
      continue;
    }

    const row = document.createElement('div');
    row.className = item.disabled
      ? 'toolbar-menu-item toolbar-menu-item-disabled'
      : 'toolbar-menu-item';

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

  trigger.addEventListener('click', (e) => {
    e.stopPropagation();
    const wasOpen = container.classList.contains('open');
    closeAllMenus();
    if (!wasOpen) container.classList.add('open');
  });

  container.appendChild(menu);
  return container;
}

function closeAllMenus() {
  document.querySelectorAll('.toolbar-dropdown.open').forEach(el => el.classList.remove('open'));
}

document.addEventListener('click', closeAllMenus);
