import { register, execute, has } from '../command-bus.js';
import { getSetting } from './settings.js';
import { showMessage } from './dialogs.js';

export function initNewFile() {
  register('file:new', async () => {
    await execute('tabs:open', 'Unbenannt.md', '', {});
  });

  register('file:new-from-template', async () => {
    const folder = getSetting('templateFolder');
    if (!folder) {
      showMessage('Kein Vorlagen-Ordner konfiguriert. Bitte unter Extras → Einstellungen festlegen.');
      return;
    }
    const templates = await loadTemplates(folder);
    if (!templates) return;
    showTemplatePicker(templates, folder);
  });

  register('file:save-as', async () => {
    if (window.__TAURI_INTERNALS__) {
      const { save } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
      const path = await save({
        filters: [{ name: 'Markdown', extensions: ['md', 'markdown'] }],
      });
      if (path) {
        const content = await execute('editor:get-content');
        const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
        await writeTextFile(path, content);
        const name = path.split('/').pop();
        const tab = await execute('tabs:get-active');
        if (tab) await execute('tabs:rename', tab.id, name, path);
      }
    }
  });
}

async function loadTemplates(folder) {
  if (!window.__TAURI_INTERNALS__) return null;
  try {
    const { readDir } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const entries = await readDir(folder);
    return entries.filter(e => e.name && e.name.endsWith('.md'));
  } catch {
    return [];
  }
}

function showTemplatePicker(templates, folder) {
  const existing = document.getElementById('template-picker');
  if (existing) existing.remove();

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  overlay.id = 'template-picker';

  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';

  const title = document.createElement('h3');
  title.textContent = 'Vorlage auswaehlen';
  modal.appendChild(title);

  const searchInput = document.createElement('input');
  searchInput.type = 'text';
  searchInput.placeholder = 'Suchen...';
  searchInput.className = 'side-panel-filter';
  searchInput.style.marginBottom = '8px';
  modal.appendChild(searchInput);

  const list = document.createElement('ul');
  list.className = 'template-list';
  modal.appendChild(list);

  function renderList(query) {
    list.innerHTML = '';
    const filtered = query
      ? templates.filter(t => t.name.toLowerCase().includes(query.toLowerCase()))
      : templates;

    if (!filtered.length) {
      const li = document.createElement('li');
      li.textContent = 'Keine Vorlagen gefunden.';
      li.className = 'toc-empty';
      list.appendChild(li);
      return;
    }

    for (const tpl of filtered) {
      const li = document.createElement('li');
      li.className = 'template-item';
      li.textContent = tpl.name;
      li.addEventListener('click', async () => {
        overlay.remove();
        await openFromTemplate(folder, tpl.name);
      });
      list.appendChild(li);
    }
  }

  searchInput.addEventListener('input', () => renderList(searchInput.value));
  renderList('');

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);
  searchInput.focus();
}

async function openFromTemplate(folder, fileName) {
  if (!window.__TAURI_INTERNALS__) return;
  try {
    const { readTextFile, writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const { save } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');

    const templatePath = `${folder}/${fileName}`;
    const content = await readTextFile(templatePath);

    const dest = await save({
      defaultPath: fileName,
      filters: [{ name: 'Markdown', extensions: ['md', 'markdown'] }],
    });
    if (!dest) return;

    await writeTextFile(dest, content);
    const name = dest.split('/').pop();
    await execute('tabs:open', name, content, { path: dest });
  } catch {
    // Abgebrochen
  }
}
