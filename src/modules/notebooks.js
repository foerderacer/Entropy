import { register, execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import { migrateNotebooks, addEntry, removeEntry, orderedEntries } from '../logic/notebook-model.js';
import { baseName, dirName, fileIcon, isHiddenEntry, sortEntries, joinPath } from '../logic/file-types.js';
import { showMenu, showMenuAt } from './popup-menu.js';
import { showMessage } from './dialogs.js';

const isTauri = () => !!window.__TAURI_INTERNALS__;

let panel = null;
let visible = false;
let expanded = null;
const watchers = new Map();
let refreshTimer = null;
let renderToken = 0;

export function initNotebooks() {
  register('notebooks:toggle', async () => {
    visible = !visible;
    if (visible) showPanel();
    else hidePanel();
    setSetting('notebooksVisible', visible);
    updateToggleButton();
  });

  register('notebooks:set-side', async (side) => {
    setSetting('notebookSide', side === 'right' ? 'right' : 'left');
    if (visible) { hidePanel(); showPanel(); }
  });

  createToggleButton();

  // Panel so wiederherstellen, wie es beim Beenden war
  if (getSetting('notebooksVisible')) {
    visible = true;
    showPanel();
    updateToggleButton();
  }

  register('notebooks:create', async (name, entries = []) => {
    const nbs = getNotebooks();
    const nb = { name, entries: [] };
    for (const e of entries) addEntry(nb, e.type, e.path);
    nbs.push(nb);
    saveNotebooks(nbs);
    setExpanded('nb:' + name, true);
    if (visible) renderList();
  });

  register('notebooks:delete', async (index) => {
    const nbs = getNotebooks();
    nbs.splice(index, 1);
    saveNotebooks(nbs);
    if (visible) renderList();
  });

  register('notebooks:add-file', async (nbIndex, filePath) => {
    await addToNotebook(nbIndex, 'file', filePath);
  });

  register('notebooks:add-folder', async (nbIndex, folderPath) => {
    await addToNotebook(nbIndex, 'folder', folderPath);
  });

  register('notebooks:remove-entry', async (nbIndex, entryIndex) => {
    const nbs = getNotebooks();
    if (nbs[nbIndex]) {
      removeEntry(nbs[nbIndex], entryIndex);
      saveNotebooks(nbs);
      if (visible) renderList();
    }
  });

  // Alter Befehlsname bleibt erhalten
  register('notebooks:remove-file', async (nbIndex, fileIndex) => {
    await execute('notebooks:remove-entry', nbIndex, fileIndex);
  });

  register('notebooks:open-all', async (nbIndex) => {
    const nb = getNotebooks()[nbIndex];
    if (!nb) return;
    for (const entry of nb.entries) {
      if (entry.type !== 'file') continue;
      await openFile(entry.path);
    }
  });

  register('notebooks:refresh', async () => {
    if (visible) renderList();
  });
}

async function addToNotebook(nbIndex, type, path) {
  const nbs = getNotebooks();
  if (nbs[nbIndex] && addEntry(nbs[nbIndex], type, path)) {
    saveNotebooks(nbs);
    if (type === 'folder') setExpanded('dir:' + path, true);
    setExpanded('nb:' + nbs[nbIndex].name, true);
    if (visible) renderList();
  }
}

function getNotebooks() {
  return migrateNotebooks(getSetting('notebooks'));
}

function saveNotebooks(nbs) {
  setSetting('notebooks', nbs);
}

// ---------- Aufklapp-Zustand ----------

function getExpanded() {
  if (!expanded) expanded = new Set(getSetting('notebooksExpanded') || []);
  return expanded;
}

function isExpanded(id) {
  return getExpanded().has(id);
}

function setExpanded(id, on) {
  const set = getExpanded();
  if (on) set.add(id); else set.delete(id);
  setSetting('notebooksExpanded', [...set]);
}

// ---------- Panel ----------

// ---------- Knopf in der Tab-Leiste ----------

let toggleBtn = null;

function createToggleButton() {
  const actions = document.getElementById('tab-bar-actions');
  if (!actions) return;
  toggleBtn = document.createElement('button');
  toggleBtn.className = 'tab-bar-btn';
  toggleBtn.title = 'Notebooks ein-/ausblenden';
  toggleBtn.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">'
    + '<path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h4.6l2 2h8.4A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" '
    + 'fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>'
    + '<path d="M3 10h18" fill="none" stroke="currentColor" stroke-width="1.6"/></svg>';
  toggleBtn.addEventListener('click', () => execute('notebooks:toggle'));
  actions.appendChild(toggleBtn);
}

function updateToggleButton() {
  toggleBtn?.classList.toggle('active', visible);
}

// ---------- Panel ----------

const MIN_WIDTH = 160;
const MAX_WIDTH = 700;

function addResizer(side) {
  const grip = document.createElement('div');
  grip.className = 'panel-resizer panel-resizer-' + side;
  grip.title = 'Breite ziehen';
  grip.addEventListener('mousedown', (e) => {
    e.preventDefault();
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';
    const onMove = (ev) => {
      if (!panel) return;
      const rect = panel.getBoundingClientRect();
      const w = side === 'right' ? rect.right - ev.clientX : ev.clientX - rect.left;
      panel.style.width = Math.round(Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, w))) + 'px';
    };
    const onUp = () => {
      document.removeEventListener('mousemove', onMove);
      document.removeEventListener('mouseup', onUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      if (panel) setSetting('notebooksWidth', parseInt(panel.style.width, 10));
    };
    document.addEventListener('mousemove', onMove);
    document.addEventListener('mouseup', onUp);
  });
  grip.addEventListener('dblclick', () => {
    if (!panel) return;
    panel.style.width = '260px';
    setSetting('notebooksWidth', 260);
  });
  return grip;
}

function showPanel() {
  // Neben der Dokumentspalte, damit die Markdown-Leiste wie bei Tabellen erst rechts vom Panel beginnt
  const anchor = document.getElementById('doc-column') || document.getElementById('workspace');
  if (!anchor) return;
  const side = getSetting('notebookSide') === 'right' ? 'right' : 'left';

  panel = document.createElement('div');
  panel.className = 'side-panel notebooks-panel notebooks-' + side;
  panel.id = 'notebooks-panel';
  const width = Number(getSetting('notebooksWidth')) || 260;
  panel.style.width = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, width)) + 'px';
  panel.appendChild(addResizer(side));

  const header = document.createElement('div');
  header.className = 'side-panel-header';
  header.innerHTML = '<span>Notebooks</span>';

  const headerBtns = document.createElement('div');
  headerBtns.style.display = 'flex';
  headerBtns.style.gap = '4px';

  const addBtn = document.createElement('button');
  addBtn.className = 'side-panel-close';
  addBtn.textContent = '+';
  addBtn.title = 'Neues Notebook';
  addBtn.addEventListener('click', () => promptCreateNotebook());

  const closeBtn = document.createElement('button');
  closeBtn.className = 'side-panel-close';
  closeBtn.textContent = '×';
  closeBtn.addEventListener('click', () => execute('notebooks:toggle'));

  headerBtns.append(addBtn, closeBtn);
  header.appendChild(headerBtns);
  panel.appendChild(header);

  const listEl = document.createElement('div');
  listEl.className = 'notebooks-list';
  listEl.style.cssText = 'overflow-y:auto;flex:1;';
  panel.appendChild(listEl);

  if (side === 'left') anchor.parentNode.insertBefore(panel, anchor);
  else anchor.parentNode.insertBefore(panel, anchor.nextSibling);
  execute('theme:apply-panels').catch(() => {});
  renderList();
}

function hidePanel() {
  if (panel) {
    panel.remove();
    panel = null;
  }
  syncWatchers(new Set());
}

async function renderList() {
  if (!panel) return;
  const listEl = panel.querySelector('.notebooks-list');
  if (!listEl) return;
  const token = ++renderToken;
  const scrollTop = listEl.scrollTop;
  const frag = document.createDocumentFragment();
  const watchDirs = new Set();

  const nbs = getNotebooks();

  if (nbs.length === 0) {
    const empty = document.createElement('div');
    empty.className = 'toc-empty';
    empty.textContent = 'Keine Notebooks. Klicke + zum Erstellen.';
    listEl.replaceChildren(empty);
    syncWatchers(watchDirs);
    return;
  }

  for (const [ni, nb] of nbs.entries()) {
    const nbEl = document.createElement('div');
    nbEl.className = 'notebook-item' + (isExpanded('nb:' + nb.name) ? ' expanded' : '');

    const nbHeader = document.createElement('div');
    nbHeader.className = 'notebook-header';
    nbHeader.addEventListener('click', () => {
      nbEl.classList.toggle('expanded');
      setExpanded('nb:' + nb.name, nbEl.classList.contains('expanded'));
    });

    const arrow = document.createElement('span');
    arrow.className = 'notebook-arrow';
    arrow.textContent = '▸';

    const nameSpan = document.createElement('span');
    nameSpan.className = 'notebook-name';
    nameSpan.textContent = nb.name;

    const nbActions = document.createElement('span');
    nbActions.className = 'notebook-actions';
    nbActions.addEventListener('click', (e) => e.stopPropagation());

    const openBtn = document.createElement('button');
    openBtn.textContent = '▶';
    openBtn.title = 'Alle Dateien oeffnen';
    openBtn.addEventListener('click', () => execute('notebooks:open-all', ni));

    const addFileBtn = document.createElement('button');
    addFileBtn.textContent = '+';
    addFileBtn.title = 'Datei oder Ordner hinzufuegen';
    addFileBtn.addEventListener('click', () => showMenuAt(addFileBtn, [
      { label: 'Dateien hinzufuegen ...', action: () => promptAdd(ni, 'file') },
      { label: 'Ordner hinzufuegen ...', action: () => promptAdd(ni, 'folder') },
    ]));

    const delNbBtn = document.createElement('button');
    delNbBtn.textContent = '×';
    delNbBtn.title = 'Notebook loeschen';
    delNbBtn.addEventListener('click', () => {
      if (globalThis.confirm?.(`Notebook "${nb.name}" loeschen? Die Dateien auf der Platte bleiben erhalten.`)) {
        execute('notebooks:delete', ni);
      }
    });

    nbActions.append(openBtn, addFileBtn, delNbBtn);
    nbHeader.append(arrow, nameSpan, nbActions);
    nbEl.appendChild(nbHeader);

    const filesEl = document.createElement('div');
    filesEl.className = 'notebook-files';
    if (nb.entries.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'notebook-empty';
      empty.textContent = 'Leer – ueber + Dateien oder Ordner hinzufuegen.';
      filesEl.appendChild(empty);
    }
    for (const entry of orderedEntries(nb)) {
      const remove = () => execute('notebooks:remove-entry', ni, entry.index);
      if (entry.type === 'folder') {
        await renderFolder(filesEl, entry.path, 0, watchDirs, remove);
      } else {
        filesEl.appendChild(fileRow(entry.path, 0, remove));
      }
      if (token !== renderToken) return;
    }
    nbEl.appendChild(filesEl);
    frag.appendChild(nbEl);
  }

  if (token !== renderToken) return;
  listEl.replaceChildren(frag);
  listEl.scrollTop = scrollTop;
  syncWatchers(watchDirs);
}

function indent(row, depth) {
  row.style.paddingLeft = (8 + depth * 14) + 'px';
}

function fileRow(path, depth, onRemove) {
  const row = document.createElement('div');
  row.className = 'notebook-file';
  indent(row, depth);
  const icon = document.createElement('span');
  icon.className = 'notebook-icon';
  icon.textContent = fileIcon(path);
  const name = document.createElement('span');
  name.className = 'notebook-file-name';
  name.textContent = baseName(path);
  name.title = path;
  row.append(icon, name);
  if (onRemove) {
    const removeBtn = document.createElement('button');
    removeBtn.textContent = '×';
    removeBtn.title = 'Aus Notebook entfernen';
    removeBtn.addEventListener('click', (e) => { e.stopPropagation(); onRemove(); });
    row.appendChild(removeBtn);
  }
  row.addEventListener('click', () => openFile(path));
  row.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    const items = [
      { label: 'Oeffnen', action: () => openFile(path) },
      { label: 'Oeffnen mit ...', action: () => execute('files:open-with', path, e.clientX, e.clientY) },
      { label: 'Ordner im Dateimanager zeigen', action: () => execute('files:reveal', path) },
    ];
    if (onRemove) items.push('-', { label: 'Aus Notebook entfernen', action: onRemove });
    showMenu(items, e.clientX, e.clientY);
  });
  return row;
}

async function readDirSorted(path) {
  const { readDir } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
  const entries = await readDir(path);
  return sortEntries(entries.filter(e => !isHiddenEntry(e.name)));
}

/** Zeichnet einen Ordner wie im VS-Code-Explorer; aufgeklappte Unterordner werden gelesen und beobachtet. */
async function renderFolder(container, path, depth, watchDirs, onRemove) {
  const id = 'dir:' + path;
  const open = isExpanded(id);
  const row = document.createElement('div');
  row.className = 'notebook-file notebook-folder';
  indent(row, depth);
  const arrow = document.createElement('span');
  arrow.className = 'notebook-icon';
  arrow.textContent = open ? '▾' : '▸';
  const name = document.createElement('span');
  name.className = 'notebook-file-name';
  name.textContent = baseName(path);
  name.title = path;
  row.append(arrow, name);
  if (onRemove) {
    const removeBtn = document.createElement('button');
    removeBtn.textContent = '×';
    removeBtn.title = 'Ordner aus Notebook entfernen';
    removeBtn.addEventListener('click', (e) => { e.stopPropagation(); onRemove(); });
    row.appendChild(removeBtn);
  }
  row.addEventListener('click', () => {
    setExpanded(id, !open);
    renderList();
  });
  row.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    const items = [
      { label: 'Im Dateimanager oeffnen', action: () => execute('files:open-default', path) },
      { label: 'Aktualisieren', action: () => renderList() },
    ];
    if (onRemove) items.push('-', { label: 'Ordner aus Notebook entfernen', action: onRemove });
    showMenu(items, e.clientX, e.clientY);
  });
  container.appendChild(row);

  if (!isTauri()) {
    name.textContent += ' (nur Desktop-App)';
    return;
  }
  if (!open) {
    if (depth === 0) watchDirs.add(path);
    return;
  }
  let entries;
  try {
    entries = await readDirSorted(path);
  } catch {
    row.classList.add('missing');
    name.textContent += ' (nicht gefunden)';
    return;
  }
  watchDirs.add(path);
  const children = document.createElement('div');
  if (entries.length === 0) {
    const empty = document.createElement('div');
    empty.className = 'notebook-empty';
    indent(empty, depth + 1);
    empty.textContent = '(leer)';
    children.appendChild(empty);
  }
  for (const entry of entries) {
    const child = joinPath(path, entry.name);
    if (entry.isDirectory) await renderFolder(children, child, depth + 1, watchDirs, null);
    else children.appendChild(fileRow(child, depth + 1, null));
  }
  container.appendChild(children);
}

// ---------- Live-Abgleich ----------

/** Beobachtet genau die angezeigten Ordner (nicht rekursiv) und zeichnet bei Aenderungen neu. */
async function syncWatchers(dirs) {
  for (const [path, unwatch] of watchers) {
    if (!dirs.has(path)) {
      watchers.delete(path);
      Promise.resolve(unwatch).then(fn => fn?.()).catch(() => {});
    }
  }
  if (!isTauri()) return;
  const { watch } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
  for (const path of dirs) {
    if (watchers.has(path)) continue;
    const pending = watch(path, (event) => {
      const t = event?.type;
      if (t && typeof t === 'object' && 'access' in t) return;
      scheduleRefresh();
    }, { delayMs: 300 }).catch(() => null);
    watchers.set(path, pending);
  }
}

function scheduleRefresh() {
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => { if (visible) renderList(); }, 300);
}

async function openFile(path) {
  try {
    await execute('files:open', path);
    // Ordner merken: "Neue Datei" schlaegt ihn beim ersten Speichern vor
    setSetting('notebookLastFolder', dirName(path));
  } catch (err) {
    console.error('Datei konnte nicht geoeffnet werden:', err);
  }
}

// ---------- Dialoge ----------

async function pickPaths(type) {
  if (!isTauri()) return [];
  const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
  const picked = type === 'folder'
    ? await open({ directory: true, multiple: true, recursive: true })
    : await open({ multiple: true });
  if (!picked) return [];
  return Array.isArray(picked) ? picked : [picked];
}

async function promptAdd(nbIndex, type) {
  if (!isTauri()) {
    if (type === 'folder') {
      showMessage('Ordner hinzufuegen ist nur in der Desktop-App verfuegbar.');
      return;
    }
    const tab = await execute('tabs:get-active');
    if (tab) await execute('notebooks:add-file', nbIndex, tab.meta?.path || tab.name);
    return;
  }
  try {
    for (const p of await pickPaths(type)) {
      await addToNotebook(nbIndex, type, p);
    }
  } catch { /* abgebrochen */ }
}

function promptCreateNotebook() {
  const pending = [];
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';
  modal.innerHTML = '<h3>Neues Notebook</h3>';
  const input = document.createElement('input');
  input.type = 'text';
  input.placeholder = 'Name des Notebooks';
  input.style.cssText = 'width:100%;padding:6px 8px;border:1px solid var(--border);border-radius:4px;background:var(--bg);color:var(--fg);font-size:14px;';
  modal.appendChild(input);

  const addRow = document.createElement('div');
  addRow.className = 'notebook-create-add';
  const addFiles = document.createElement('button');
  addFiles.textContent = 'Dateien hinzufuegen ...';
  const addFolder = document.createElement('button');
  addFolder.textContent = 'Ordner hinzufuegen ...';
  addRow.append(addFiles, addFolder);
  modal.appendChild(addRow);

  const pendingList = document.createElement('div');
  pendingList.className = 'notebook-create-list';
  modal.appendChild(pendingList);

  const renderPending = () => {
    pendingList.textContent = '';
    pending.forEach((p, i) => {
      const row = document.createElement('div');
      row.className = 'notebook-file';
      const icon = document.createElement('span');
      icon.className = 'notebook-icon';
      icon.textContent = p.type === 'folder' ? '▸' : fileIcon(p.path);
      const name = document.createElement('span');
      name.className = 'notebook-file-name';
      name.textContent = baseName(p.path);
      name.title = p.path;
      const rm = document.createElement('button');
      rm.textContent = '×';
      rm.addEventListener('click', () => { pending.splice(i, 1); renderPending(); });
      row.append(icon, name, rm);
      pendingList.appendChild(row);
    });
  };
  const pick = async (type) => {
    if (!isTauri()) { showMessage('Nur in der Desktop-App verfuegbar.'); return; }
    try {
      for (const path of await pickPaths(type)) {
        if (!pending.some(p => p.path === path)) pending.push({ type, path });
      }
      renderPending();
    } catch { /* abgebrochen */ }
  };
  addFiles.addEventListener('click', () => pick('file'));
  addFolder.addEventListener('click', () => pick('folder'));

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  const createBtn = document.createElement('button');
  createBtn.className = 'primary';
  createBtn.textContent = 'Erstellen';
  createBtn.addEventListener('click', async () => {
    const name = input.value.trim();
    if (!name) { input.focus(); return; }
    if (getNotebooks().some(nb => nb.name === name)) {
      showMessage('Ein Notebook mit diesem Namen gibt es bereits.');
      return;
    }
    await execute('notebooks:create', name, pending);
    overlay.remove();
  });
  actions.append(cancelBtn, createBtn);
  modal.appendChild(actions);
  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);
  input.focus();
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') createBtn.click();
  });
}
