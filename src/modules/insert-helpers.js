import { register, execute } from '../command-bus.js';

export function buildImageMarkdown(url, alt, width) {
  if (!url) return '';
  if (width) return `<img src="${url}" alt="${alt || ''}" width="${width}">`;
  return `![${alt || ''}](${url})`;
}

export function buildLinkMarkdown(url, text, title, newTab) {
  if (!url) return '';
  if (newTab) return `<a href="${url}" target="_blank">${text || url}</a>`;
  if (title) return `[${text || url}](${url} "${title}")`;
  return `[${text || url}](${url})`;
}

export function openImageWizard(prefill = {}) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal';
  modal.id = 'image-wizard';

  const title = document.createElement('h3');
  title.textContent = 'Bild einfuegen';
  modal.appendChild(title);

  const urlLabel = document.createElement('label');
  urlLabel.textContent = 'URL:';
  urlLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(urlLabel);

  const urlInput = document.createElement('input');
  urlInput.type = 'text';
  urlInput.className = 'formula-input';
  urlInput.placeholder = 'https://... oder relativer Pfad';
  urlInput.value = prefill.url || '';
  urlInput.addEventListener('input', updatePreview);
  modal.appendChild(urlInput);

  const fileRow = document.createElement('div');
  fileRow.style.cssText = 'display:flex;gap:8px;align-items:center;margin-top:6px;';
  const fileBtn = document.createElement('button');
  fileBtn.textContent = 'Datei auswaehlen...';
  fileBtn.addEventListener('click', () => pickImageFile(urlInput, updatePreview));
  fileRow.appendChild(fileBtn);
  modal.appendChild(fileRow);

  const dropZone = document.createElement('div');
  dropZone.id = 'image-wizard-drop';
  dropZone.className = 'wizard-drop-zone';
  dropZone.textContent = 'Bild hierher ziehen';
  dropZone.addEventListener('dragover', (e) => { e.preventDefault(); dropZone.classList.add('dragover'); });
  dropZone.addEventListener('dragleave', () => dropZone.classList.remove('dragover'));
  dropZone.addEventListener('drop', (e) => {
    e.preventDefault();
    dropZone.classList.remove('dragover');
    const file = e.dataTransfer?.files?.[0];
    if (file) {
      urlInput.value = file.name;
      updatePreview();
    }
  });
  modal.appendChild(dropZone);

  const previewImg = document.createElement('img');
  previewImg.style.cssText = 'max-width:100%;max-height:120px;margin-top:8px;display:none;border:1px solid var(--border);border-radius:4px;';
  previewImg.id = 'image-wizard-preview';
  modal.appendChild(previewImg);

  const altLabel = document.createElement('label');
  altLabel.textContent = 'Alt-Text:';
  altLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(altLabel);

  const altInput = document.createElement('input');
  altInput.type = 'text';
  altInput.className = 'formula-input';
  altInput.placeholder = 'Bildbeschreibung';
  altInput.value = prefill.alt || '';
  modal.appendChild(altInput);

  const widthLabel = document.createElement('label');
  widthLabel.textContent = 'Breite (optional, z.B. 400 oder 80%):';
  widthLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(widthLabel);

  const widthInput = document.createElement('input');
  widthInput.type = 'text';
  widthInput.className = 'formula-input';
  widthInput.placeholder = 'leer lassen fuer Standard';
  widthInput.value = prefill.width || '';
  modal.appendChild(widthInput);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';

  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);

  const insertBtn = document.createElement('button');
  insertBtn.className = 'primary';
  insertBtn.textContent = 'Einfuegen';
  insertBtn.addEventListener('click', async () => {
    const url = urlInput.value.trim();
    const alt = altInput.value.trim();
    const width = widthInput.value.trim();
    const md = buildImageMarkdown(url, alt, width);
    if (md) {
      await execute('editor:insert-at-cursor', md);
      overlay.remove();
    }
  });
  actions.appendChild(insertBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);
  urlInput.focus();

  function updatePreview() {
    const url = urlInput.value.trim();
    if (url && /\.(png|jpe?g|gif|svg|webp|bmp)$/i.test(url)) {
      previewImg.src = url;
      previewImg.style.display = 'block';
    } else {
      previewImg.style.display = 'none';
    }
  }

  if (prefill.url) updatePreview();
}

export function openLinkWizard(prefill = {}) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal';
  modal.id = 'link-wizard';

  const title = document.createElement('h3');
  title.textContent = 'Link einfuegen';
  modal.appendChild(title);

  const urlLabel = document.createElement('label');
  urlLabel.textContent = 'URL:';
  urlLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(urlLabel);

  const urlInput = document.createElement('input');
  urlInput.type = 'text';
  urlInput.className = 'formula-input';
  urlInput.placeholder = 'https://...';
  urlInput.value = prefill.url || '';
  modal.appendChild(urlInput);

  const textLabel = document.createElement('label');
  textLabel.textContent = 'Anzeige-Text:';
  textLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(textLabel);

  const textInput = document.createElement('input');
  textInput.type = 'text';
  textInput.className = 'formula-input';
  textInput.placeholder = 'Linktext';
  textInput.value = prefill.text || '';
  modal.appendChild(textInput);

  const titleLabel = document.createElement('label');
  titleLabel.textContent = 'Titel (optional, erscheint als Tooltip):';
  titleLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(titleLabel);

  const titleInput = document.createElement('input');
  titleInput.type = 'text';
  titleInput.className = 'formula-input';
  titleInput.placeholder = 'leer lassen fuer keinen Titel';
  titleInput.value = prefill.title || '';
  modal.appendChild(titleInput);

  const newTabRow = document.createElement('label');
  newTabRow.style.cssText = 'display:flex;align-items:center;gap:8px;margin-top:10px;font-size:13px;cursor:pointer;';
  const newTabCheck = document.createElement('input');
  newTabCheck.type = 'checkbox';
  newTabCheck.checked = prefill.newTab || false;
  newTabRow.appendChild(newTabCheck);
  newTabRow.appendChild(document.createTextNode('In neuem Tab oeffnen'));
  modal.appendChild(newTabRow);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';

  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);

  const insertBtn = document.createElement('button');
  insertBtn.className = 'primary';
  insertBtn.textContent = 'Einfuegen';
  insertBtn.addEventListener('click', async () => {
    const url = urlInput.value.trim();
    const text = textInput.value.trim();
    const titleVal = titleInput.value.trim();
    const newTab = newTabCheck.checked;
    const md = buildLinkMarkdown(url, text, titleVal, newTab);
    if (md) {
      await execute('editor:insert-at-cursor', md);
      overlay.remove();
    }
  });
  actions.appendChild(insertBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);
  urlInput.focus();
}

async function pickImageFile(urlInput, updatePreview) {
  if (window.__TAURI_INTERNALS__) {
    try {
      const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
      const path = await open({
        filters: [{ name: 'Bilder', extensions: ['png', 'jpg', 'jpeg', 'gif', 'svg', 'webp', 'bmp'] }],
      });
      if (path) {
        urlInput.value = path;
        if (updatePreview) updatePreview();
      }
    } catch { /* abgebrochen */ }
  } else {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/*';
    input.addEventListener('change', () => {
      const file = input.files[0];
      if (file) {
        urlInput.value = file.name;
        if (updatePreview) updatePreview();
      }
    });
    input.click();
  }
}

export function initInsertHelpers() {
  register('format:bold', async () => execute('editor:wrap-selection', '**', '**'));
  register('format:italic', async () => execute('editor:wrap-selection', '*', '*'));
  register('format:strikethrough', async () => execute('editor:wrap-selection', '~~', '~~'));
  register('format:code', async () => execute('editor:wrap-selection', '`', '`'));
  register('format:heading', async () => execute('editor:toggle-line-prefix', '# '));
  register('format:heading-h1', async () => execute('editor:toggle-line-prefix', '# '));
  register('format:heading-h2', async () => execute('editor:toggle-line-prefix', '## '));
  register('format:heading-h3', async () => execute('editor:toggle-line-prefix', '### '));
  register('format:heading-h4', async () => execute('editor:toggle-line-prefix', '#### '));
  register('format:heading-h5', async () => execute('editor:toggle-line-prefix', '##### '));
  register('format:heading-h6', async () => execute('editor:toggle-line-prefix', '###### '));
  register('format:quote', async () => execute('editor:prefix-line', '> '));
  register('format:hr', async () => execute('editor:insert-at-cursor', '\n---\n'));
  register('format:list', async () => execute('editor:prefix-line', '- '));
  register('format:ordered-list', async () => execute('editor:prefix-line', '1. '));

  register('insert:image', async () => {
    openImageWizard({});
  });

  register('insert:link', async () => {
    const selection = await execute('editor:get-selection').catch(() => '');
    openLinkWizard({ text: selection || '' });
  });

  register('insert:checkbox', async () => {
    await execute('editor:insert-at-cursor', '- [ ] ');
  });

  document.addEventListener('paste', async (e) => {
    const editorPane = document.getElementById('editor-pane');
    if (!editorPane?.contains(e.target)) return;
    const files = Array.from(e.clipboardData?.files || []);
    const imgFile = files.find(f => f.type.startsWith('image/'));
    if (!imgFile) return;
    e.preventDefault();
    const url = URL.createObjectURL(imgFile);
    const alt = imgFile.name.replace(/\.[^.]+$/, '');
    openImageWizard({ url, alt });
  });

  register('insert:menu', async () => {
    const overlay = document.createElement('div');
    overlay.className = 'modal-overlay';
    const modal = document.createElement('div');
    modal.className = 'modal';

    const title = document.createElement('h3');
    title.textContent = 'Einfuegen';
    modal.appendChild(title);

    const items = [
      { label: 'Bild', cmd: 'insert:image' },
      { label: 'Link', cmd: 'insert:link' },
      { label: 'Kontrollkaestchen', cmd: 'insert:checkbox' },
    ];

    for (const item of items) {
      const btn = document.createElement('button');
      btn.style.cssText = 'display:block;width:100%;text-align:left;padding:8px 12px;margin:4px 0;cursor:pointer;border:1px solid var(--border);border-radius:4px;background:var(--bg-secondary);color:var(--fg);font-size:14px;';
      btn.textContent = item.label;
      btn.addEventListener('click', () => {
        overlay.remove();
        execute(item.cmd);
      });
      modal.appendChild(btn);
    }

    overlay.appendChild(modal);
    overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
    document.body.appendChild(overlay);
  });
}

function computeRelativePath(from, to) {
  const fromParts = from.split('/').filter(Boolean);
  const toParts = to.split('/').filter(Boolean);
  let common = 0;
  while (common < fromParts.length && common < toParts.length && fromParts[common] === toParts[common]) {
    common++;
  }
  const ups = fromParts.length - common;
  const remainder = toParts.slice(common);
  return '../'.repeat(ups) + remainder.join('/');
}
