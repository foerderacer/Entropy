import { register, execute } from '../command-bus.js';
import { extractRelatedDocuments } from '../logic/doc-hierarchy.js';

export function initDocHierarchy() {
  register('doc:go-up', async () => {
    await followLinks('parents', 'Kein uebergeordnetes Dokument verlinkt.');
  });

  register('doc:go-down', async () => {
    await followLinks('children', 'Kein untergeordnetes Dokument verlinkt.');
  });
}

async function followLinks(kind, emptyMessage) {
  const content = await execute('editor:get-content');
  const related = extractRelatedDocuments(content);
  const links = [...new Set(related[kind])];

  if (!links.length) {
    showNotification(emptyMessage);
    return;
  }

  if (links.length === 1) {
    await openRelativeLink(links[0]);
    return;
  }

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal';

  const title = document.createElement('h3');
  title.textContent = kind === 'parents' ? 'Uebergeordnetes Dokument' : 'Untergeordnetes Dokument';
  modal.appendChild(title);

  for (const link of links) {
    const btn = document.createElement('button');
    btn.style.cssText = 'display:block;width:100%;text-align:left;padding:8px 12px;margin:4px 0;cursor:pointer;border:1px solid var(--border);border-radius:4px;background:var(--bg-secondary);color:var(--fg);font-size:14px;';
    btn.textContent = decodeURIComponent(link);
    btn.addEventListener('click', () => {
      overlay.remove();
      openRelativeLink(link);
    });
    modal.appendChild(btn);
  }

  const cancel = document.createElement('div');
  cancel.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  cancel.appendChild(cancelBtn);
  modal.appendChild(cancel);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);
}

async function openRelativeLink(link) {
  const tab = await execute('tabs:get-active');
  if (!tab || !tab.meta?.path) {
    showNotification('Kann nur relative Links oeffnen, wenn eine Datei geoeffnet ist.');
    return;
  }

  const basePath = tab.meta.path.replace(/[^/]+$/, '');
  const targetPath = basePath + decodeURIComponent(link);

  if (window.__TAURI_INTERNALS__) {
    try {
      const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      const content = await readTextFile(targetPath);
      const name = targetPath.split('/').pop();
      await execute('tabs:open', name, content, { path: targetPath });
    } catch {
      showNotification('Datei konnte nicht geoeffnet werden: ' + link);
    }
  } else {
    showNotification('Relative Links oeffnen ist nur in der Tauri-Anwendung moeglich.');
  }
}

function showNotification(message) {
  const el = document.createElement('div');
  el.style.cssText = 'position:fixed;bottom:16px;right:16px;padding:10px 16px;background:var(--bg-secondary);border:1px solid var(--border);border-radius:6px;font-size:13px;z-index:200;color:var(--fg);box-shadow:0 4px 16px rgba(0,0,0,0.2);';
  el.textContent = message;
  document.body.appendChild(el);
  setTimeout(() => el.remove(), 3000);
}
