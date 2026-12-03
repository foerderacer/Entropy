import { register, execute, has } from '../command-bus.js';

const HISTORY_MAX = 50;

let tabs = [];
let activeTabId = null;
let tabCounter = 0;
let history = [];
let historyIndex = -1;
let tabBar;
let tabList;

export function initTabs() {
  tabBar = document.getElementById('tab-bar');
  if (tabBar) {
    tabList = document.createElement('div');
    tabList.className = 'tab-list';
    const actions = document.createElement('div');
    actions.id = 'tab-bar-actions';
    actions.className = 'tab-bar-actions';
    tabBar.append(actions, tabList);
  }

  register('tabs:open', async (name, content, meta) => {
    const existing = tabs.find(t => t.meta?.path === meta?.path && meta?.path);
    if (existing) {
      await activateTab(existing.id);
      return existing.id;
    }
    const id = ++tabCounter;
    const tab = { id, name, content, meta: meta || {} };
    tabs.push(tab);
    activateTab(id);
    recordHistory(id);
    renderTabs();
    return id;
  });

  register('tabs:close', async (id) => {
    const idx = tabs.findIndex(t => t.id === id);
    if (idx === -1) return;
    const closing = tabs[idx];
    if (closing.meta?.viewer && has('viewer:can-close')) {
      if (!(await execute('viewer:can-close', id))) return;
      await execute('viewer:close', id);
    }
    tabs.splice(idx, 1);
    if (activeTabId === id) {
      if (tabs.length > 0) {
        const next = tabs[Math.min(idx, tabs.length - 1)];
        activeTabId = null;
        await activateTab(next.id);
      } else {
        activeTabId = null;
        if (has('viewer:hide')) await execute('viewer:hide');
        await execute('editor:set-content', '');
      }
    }
    renderTabs();
  });

  register('tabs:rename', async (id, name, path) => {
    const tab = tabs.find(t => t.id === id);
    if (!tab) return;
    tab.name = name;
    if (path) tab.meta.path = path;
    if (id === activeTabId && !tab.meta.viewer && has('md-header:update')) await execute('md-header:update', tab);
    renderTabs();
  });

  register('tabs:get-active', async () => {
    return tabs.find(t => t.id === activeTabId) || null;
  });

  register('tabs:save-content', async (content) => {
    const tab = tabs.find(t => t.id === activeTabId);
    if (tab) tab.content = content;
  });

  register('tabs:list', async () => {
    return tabs.map(t => ({ id: t.id, name: t.name, active: t.id === activeTabId, meta: t.meta }));
  });

  register('history:back', async () => {
    if (historyIndex <= 0) return;
    historyIndex--;
    const tabId = history[historyIndex];
    const tab = tabs.find(t => t.id === tabId);
    if (tab) await activateTab(tab.id, true);
  });

  register('history:forward', async () => {
    if (historyIndex >= history.length - 1) return;
    historyIndex++;
    const tabId = history[historyIndex];
    const tab = tabs.find(t => t.id === tabId);
    if (tab) await activateTab(tab.id, true);
  });
}

async function activateTab(id, fromHistory) {
  const current = tabs.find(t => t.id === activeTabId);
  if (current && !current.meta?.viewer) {
    try {
      current.content = await execute('editor:get-content');
    } catch { /* editor not ready */ }
  }

  activeTabId = id;
  const tab = tabs.find(t => t.id === id);
  if (tab) {
    if (tab.meta?.viewer) {
      await execute('viewer:show', tab);
    } else {
      if (has('viewer:hide')) await execute('viewer:hide');
      await execute('editor:set-content', tab.content);
      if (has('md-header:update')) await execute('md-header:update', tab);
    }
    if (!fromHistory) recordHistory(id);
  }
  renderTabs();
}

function recordHistory(tabId) {
  if (history[historyIndex] === tabId) return;
  history = history.slice(0, historyIndex + 1);
  history.push(tabId);
  if (history.length > HISTORY_MAX) history.shift();
  historyIndex = history.length - 1;
}

function renderTabs() {
  if (!tabList) return;
  tabList.innerHTML = '';
  for (const tab of tabs) {
    const el = document.createElement('div');
    el.className = 'tab' + (tab.id === activeTabId ? ' active' : '');
    const label = document.createElement('span');
    label.textContent = tab.name;
    el.appendChild(label);
    el.addEventListener('click', () => activateTab(tab.id));

    const close = document.createElement('span');
    close.className = 'tab-close';
    close.textContent = '×';
    close.addEventListener('click', (e) => {
      e.stopPropagation();
      execute('tabs:close', tab.id);
    });
    el.appendChild(close);
    tabList.appendChild(el);
  }
}
