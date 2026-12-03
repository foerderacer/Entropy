import { execute } from '../command-bus.js';
import { openImageWizard, openLinkWizard } from './insert-helpers.js';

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

export function initDragDrop() {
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
