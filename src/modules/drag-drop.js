import { register, execute } from '../command-bus.js';
import { openImageWizard, openLinkWizard } from './insert-helpers.js';
import { getArea, activeTabOf, dockApi } from './area-registry.js';
import { docDir, relativePath, linkTarget, isImagePath, normalizePath } from '../logic/image-paths.js';
import { baseName } from '../logic/file-types.js';
import { askDropAction } from './dialogs.js';

export function detectDropType(filename) {
  if (!filename) return null;
  const ext = filename.toLowerCase().split('.').pop();
  if (['png', 'jpg', 'jpeg', 'gif', 'svg', 'webp'].includes(ext)) return 'image';
  if (ext === 'md' || ext === 'markdown') return 'markdown';
  if (ext === 'xlsx' || ext === 'xls') return 'excel';
  return null;
}

export function extractUrlFromDataTransfer(dt) {
  const uriList = dt.getData('text/uri-list');
  if (uriList) {
    const urls = uriList.split('\n')
      .map(u => u.trim())
      .filter(u => u && !u.startsWith('#') && /^https?:\/\//.test(u));
    if (urls.length > 0) return urls[0];
  }
  const text = dt.getData('text/plain');
  if (text && /^https?:\/\//.test(text.trim())) return text.trim();
  return null;
}

/** Verweis auf eine abgelegte Datei: relativ zur Markdown-Datei, ohne Speicherort absolut. */
export function dropReference(path, docPath) {
  const dir = docDir(docPath);
  return linkTarget(dir ? relativePath(dir, path) : normalizePath(path));
}

/** Zeilen fuer das Einfuegen mehrerer Dateien: Bilder als Bild, sonst als Link. */
export function dropMarkdownLines(paths, docPath) {
  return paths.map((p) => {
    const name = baseName(p);
    const ref = dropReference(p, docPath);
    return isImagePath(p) ? `![${name.replace(/\.[^.]+$/, '')}](${ref})` : `[${name}](${ref})`;
  });
}

// Datei von aussen auf die Mitte eines Bereichs mit offener Markdown-Datei:
// "Oeffnen" (neuer Reiter) oder "Einfuegen" (Bild-Assistent bzw. Link mit relativem Pfad;
// Markdown-Dateien vorlaeufig als Link).
async function chooseDrop(paths, areaId) {
  const area = getArea(areaId);
  if (!area || !paths.length) return;
  const single = paths.length === 1;
  const choice = await askDropAction(paths.map(baseName), single && isImagePath(paths[0]) ? 'Bild einfuegen' : 'Einfuegen');
  if (choice === 'open') {
    await dockApi.dropPaths?.(paths, area);
  } else if (choice === 'insert') {
    const docPath = activeTabOf(area)?.meta?.path;
    if (single && isImagePath(paths[0])) {
      openImageWizard({ url: dropReference(paths[0], docPath), alt: baseName(paths[0]).replace(/\.[^.]+$/, '') });
    } else {
      await execute('editor:insert-at-cursor', dropMarkdownLines(paths, docPath).join('\n'));
    }
  }
}

export function initDragDrop() {
  register('drop:choose', async (paths, areaId) => chooseDrop(paths, areaId));

  const inTarget = (e) => !!e.target?.closest?.('.editor-pane, .preview-pane');

  let overlay = null;

  function showOverlay(type) {
    if (overlay) return;
    overlay = document.createElement('div');
    overlay.className = 'drop-overlay';
    const labels = {
      image: 'Bild einfuegen',
      markdown: 'Datei in neuem Tab oeffnen',
      excel: 'Excel-Datei oeffnen',
      url: 'Link einfuegen',
    };
    overlay.textContent = labels[type] || 'Hier ablegen';
    document.body.appendChild(overlay);
  }

  function hideOverlay() {
    if (overlay) { overlay.remove(); overlay = null; }
  }

  document.addEventListener('dragenter', (e) => {
    if (!inTarget(e)) return;
    e.preventDefault();
    showOverlay(guessTypeFromEvent(e));
  });

  document.addEventListener('dragover', (e) => {
    if (!inTarget(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  });

  document.addEventListener('dragleave', (e) => {
    const target = e.target?.closest?.('.editor-pane, .preview-pane');
    if (target && !target.contains(e.relatedTarget)) hideOverlay();
  });

  document.addEventListener('drop', async (e) => {
    if (!inTarget(e)) return;
    e.preventDefault();
    hideOverlay();
    await handleDrop(e.dataTransfer);
  });
}

function guessTypeFromEvent(e) {
  const dt = e.dataTransfer;
  if (!dt) return null;
  const items = Array.from(dt.items || []);
  for (const item of items) {
    if (item.kind === 'file') {
      const file = item.getAsFile?.();
      if (file) return detectDropType(file.name) || 'unknown';
    }
    if (item.type === 'text/uri-list') return 'url';
  }
  return null;
}

async function handleDrop(dt) {
  const files = Array.from(dt.files || []);

  if (files.length > 0) {
    const file = files[0];
    const type = detectDropType(file.name);

    if (type === 'image') {
      openImageWizard({ url: file.name, alt: file.name.replace(/\.[^.]+$/, '') });
      return;
    }

    if (type === 'markdown') {
      const content = await file.text().catch(() => '');
      await execute('tabs:open', file.name, content, {}).catch(() => {});
      return;
    }

    if (type === 'excel') {
      execute('excel:import-file', file.name).catch(() => {});
      return;
    }
    return;
  }

  const url = extractUrlFromDataTransfer(dt);
  if (url) {
    openLinkWizard({ url });
  }
}
