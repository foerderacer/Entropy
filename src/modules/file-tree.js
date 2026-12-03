import { register, execute } from '../command-bus.js';

let treePanel;
let treeList;
let visible = false;
let rootHandle = null;

export function initFileTree() {
  treePanel = document.createElement('div');
  treePanel.id = 'file-tree-panel';
  treePanel.className = 'side-panel';
  treePanel.style.display = 'none';

  const header = document.createElement('div');
  header.className = 'side-panel-header';
  const title = document.createElement('span');
  title.textContent = 'Dateien';
  header.appendChild(title);

  const closeBtn = document.createElement('button');
  closeBtn.textContent = '×';
  closeBtn.className = 'side-panel-close';
  closeBtn.addEventListener('click', () => execute('file-tree:toggle'));
  header.appendChild(closeBtn);

  treeList = document.createElement('div');
  treeList.className = 'file-tree';

  treePanel.appendChild(header);
  treePanel.appendChild(treeList);

  // Seitenpanele sitzen neben der Dokumentspalte (Markdown-Leiste + Arbeitsbereich)
  const anchor = document.getElementById('doc-column') || document.getElementById('workspace');
  anchor.parentNode.insertBefore(treePanel, anchor);

  register('file-tree:toggle', async () => {
    visible = !visible;
    treePanel.style.display = visible ? 'flex' : 'none';
    if (visible && !rootHandle) {
      await openFolder();
    }
  });

  register('file-tree:open-folder', async () => {
    await openFolder();
  });

  register('file-tree:refresh', async () => {
    if (rootHandle) await renderTree(rootHandle, treeList, '');
  });
}

async function openFolder() {
  if (window.__TAURI_INTERNALS__) {
    await openFolderTauri();
  } else {
    await openFolderBrowser();
  }
}

async function openFolderBrowser() {
  if (!('showDirectoryPicker' in window)) {
    treeList.innerHTML = '<div class="toc-empty">Ordner oeffnen wird in diesem Browser nicht unterstuetzt.</div>';
    return;
  }
  try {
    rootHandle = await window.showDirectoryPicker();
    await renderTree(rootHandle, treeList, '');
  } catch {
    // Abgebrochen
  }
}

async function openFolderTauri() {
  try {
    const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
    const path = await open({ directory: true });
    if (path) {
      rootHandle = { kind: 'tauri', path };
      await renderTauriTree(path, treeList, 0);
    }
  } catch {
    treeList.innerHTML = '<div class="toc-empty">Ordner konnte nicht geoeffnet werden.</div>';
  }
}

async function renderTree(handle, container, pathPrefix) {
  container.innerHTML = '';
  const entries = [];

  for await (const [name, entry] of handle.entries()) {
    if (name.startsWith('.') || name === 'node_modules' || name === '99_Archive') continue;
    entries.push({ name, entry });
  }

  entries.sort((a, b) => {
    if (a.entry.kind !== b.entry.kind) return a.entry.kind === 'directory' ? -1 : 1;
    return a.name.localeCompare(b.name);
  });

  for (const { name, entry } of entries) {
    const item = document.createElement('div');
    item.className = 'file-tree-item';
    item.style.paddingLeft = `${pathPrefix.split('/').filter(Boolean).length * 12 + 8}px`;

    const icon = document.createElement('span');
    icon.className = 'icon';

    if (entry.kind === 'directory') {
      icon.textContent = '▶';
      item.appendChild(icon);
      item.appendChild(document.createTextNode(name));

      const children = document.createElement('div');
      children.style.display = 'none';
      let loaded = false;

      item.addEventListener('click', async () => {
        if (!loaded) {
          await renderTree(entry, children, pathPrefix + name + '/');
          loaded = true;
        }
        const open = children.style.display !== 'none';
        children.style.display = open ? 'none' : 'block';
        icon.textContent = open ? '▶' : '▼';
      });

      container.appendChild(item);
      container.appendChild(children);
    } else {
      const isMd = /\.(md|markdown)$/i.test(name);
      icon.textContent = isMd ? '☰' : '•';
      item.appendChild(icon);
      item.appendChild(document.createTextNode(name));

      if (isMd) {
        item.addEventListener('click', async () => {
          try {
            const file = await entry.getFile();
            const content = await file.text();
            await execute('tabs:open', name, content, { path: pathPrefix + name });
          } catch (err) {
            console.error('Datei konnte nicht gelesen werden:', err);
          }
        });
      }
      container.appendChild(item);
    }
  }
}

async function renderTauriTree(dirPath, container, depth) {
  container.innerHTML = '';
  try {
    const { readDir } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const entries = await readDir(dirPath);

    entries.sort((a, b) => {
      if (a.isDirectory !== b.isDirectory) return a.isDirectory ? -1 : 1;
      return a.name.localeCompare(b.name);
    });

    for (const entry of entries) {
      if (entry.name.startsWith('.') || entry.name === 'node_modules' || entry.name === '99_Archive') continue;

      const item = document.createElement('div');
      item.className = 'file-tree-item';
      item.style.paddingLeft = `${depth * 12 + 8}px`;

      const icon = document.createElement('span');
      icon.className = 'icon';

      if (entry.isDirectory) {
        icon.textContent = '▶';
        item.appendChild(icon);
        item.appendChild(document.createTextNode(entry.name));

        const children = document.createElement('div');
        children.style.display = 'none';
        let loaded = false;

        item.addEventListener('click', async () => {
          if (!loaded) {
            await renderTauriTree(dirPath + '/' + entry.name, children, depth + 1);
            loaded = true;
          }
          const open = children.style.display !== 'none';
          children.style.display = open ? 'none' : 'block';
          icon.textContent = open ? '▶' : '▼';
        });

        container.appendChild(item);
        container.appendChild(children);
      } else {
        const isMd = /\.(md|markdown)$/i.test(entry.name);
        icon.textContent = isMd ? '☰' : '•';
        item.appendChild(icon);
        item.appendChild(document.createTextNode(entry.name));

        item.addEventListener('click', async () => {
          try {
            await execute('files:open', dirPath + '/' + entry.name);
          } catch (err) {
            console.error('Datei konnte nicht geoeffnet werden:', err);
          }
        });
        container.appendChild(item);
      }
    }
  } catch (err) {
    container.innerHTML = '<div class="toc-empty">Ordner konnte nicht gelesen werden.</div>';
  }
}
