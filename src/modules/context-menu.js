import { execute } from '../command-bus.js';
import { openImageWizard, openLinkWizard } from './insert-helpers.js';
import { showMessage } from './dialogs.js';

let menuEl = null;

export function initContextMenu() {
  document.addEventListener('contextmenu', handleContextMenu);
  document.addEventListener('click', closeMenu);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeMenu(); });
}

function handleContextMenu(e) {
  const inEditor = !!e.target.closest?.('.editor-pane');
  const inPreview = !!e.target.closest?.('.preview-pane');
  if (!inEditor && !inPreview) {
    // Kein Browser-Menue (Zurueck, Vorwaerts, Stop, Neu laden); nur in Eingabefeldern bleibt es
    if (!e.target.closest?.('input, textarea, select, [contenteditable="true"]')) e.preventDefault();
    return;
  }
  e.preventDefault();
  const ctx = detectContext(e.target, inPreview);
  showMenu(e.clientX, e.clientY, ctx);
}

export function detectContext(target, inPreview) {
  if (!inPreview) return { type: 'editor' };
  const checkbox = target.closest('input[type="checkbox"]');
  if (checkbox) return { type: 'checkbox', checked: checkbox.checked, el: checkbox };
  const link = target.closest('a');
  if (link) return { type: 'link', href: link.getAttribute('href') || '', text: link.textContent };
  const pre = target.closest('pre');
  if (pre) return { type: 'code', el: pre };
  const table = target.closest('table');
  if (table) return { type: 'table', el: table };
  return { type: 'preview' };
}

async function copySelection() {
  const text = await execute('editor:get-selection').catch(() => '');
  if (text) await navigator.clipboard?.writeText(text).catch(() => {});
}

async function cutSelection() {
  const text = await execute('editor:get-selection').catch(() => '');
  if (!text) return;
  await navigator.clipboard?.writeText(text).catch(() => {});
  await execute('editor:replace-selection', '');
}

async function pasteText() {
  try {
    const text = await navigator.clipboard?.readText();
    if (text) await execute('editor:insert-at-cursor', text);
  } catch { /* Berechtigung verweigert */ }
}

async function pasteClipboardImage() {
  try {
    const items = await navigator.clipboard?.read();
    if (!items) return;
    for (const item of items) {
      const imgType = item.types.find(t => t.startsWith('image/'));
      if (imgType) {
        const blob = await item.getType(imgType);
        const url = URL.createObjectURL(blob);
        openImageWizard({ url });
        return;
      }
    }
    showMessage('Kein Bild in der Zwischenablage gefunden.');
  } catch {
    showMessage('Kein Bild in der Zwischenablage gefunden.');
  }
}

export function buildMenuItems(ctx) {
  const base = [
    { label: 'Ausschneiden', action: cutSelection },
    { label: 'Kopieren', action: copySelection },
    { label: 'Einfuegen', action: pasteText },
    { label: 'Bild aus Zwischenablage', action: pasteClipboardImage },
    { type: 'separator' },
    { label: 'Bild einfuegen', action: () => execute('insert:image') },
    { label: 'Link einfuegen', action: () => execute('insert:link') },
  ];

  const extra = [];

  if (ctx.type === 'checkbox') {
    extra.push({ type: 'separator' });
    extra.push({
      label: ctx.checked ? 'Abhaken rueckgaengig' : 'Abhaken',
      action: () => ctx.el?.click(),
    });
  }

  if (ctx.type === 'link') {
    extra.push({ type: 'separator' });
    extra.push({ label: 'Link oeffnen', action: () => window.open(ctx.href, '_blank') });
    extra.push({ label: 'Link kopieren', action: () => navigator.clipboard?.writeText(ctx.href) });
  }

  if (ctx.type === 'code') {
    extra.push({ type: 'separator' });
    const codeText = ctx.el?.querySelector('code')?.textContent || ctx.el?.textContent || '';
    extra.push({ label: 'Inhalt kopieren', action: () => navigator.clipboard?.writeText(codeText) });
  }

  if (ctx.type === 'table') {
    extra.push({ type: 'separator' });
    extra.push({ label: 'Zeile einfuegen', action: () => execute('editor:insert-at-cursor', '\n| | |\n|---|---|') });
    extra.push({ label: 'Tabelle loeschen', action: () => execute('table:delete-at-cursor') });
  }

  return [...base, ...extra];
}

function showMenu(x, y, ctx) {
  closeMenu();
  menuEl = document.createElement('div');
  menuEl.className = 'context-menu';
  menuEl.style.cssText = `position:fixed;left:${x}px;top:${y}px;`;

  for (const item of buildMenuItems(ctx)) {
    if (item.type === 'separator') {
      const sep = document.createElement('div');
      sep.className = 'context-menu-separator';
      menuEl.appendChild(sep);
      continue;
    }
    const row = document.createElement('div');
    row.className = 'context-menu-item';
    row.textContent = item.label;
    row.addEventListener('mousedown', (e) => {
      e.preventDefault();
      e.stopPropagation();
      closeMenu();
      item.action();
    });
    menuEl.appendChild(row);
  }

  document.body.appendChild(menuEl);

  requestAnimationFrame(() => {
    if (!menuEl) return;
    const rect = menuEl.getBoundingClientRect();
    if (rect.right > window.innerWidth) menuEl.style.left = `${x - rect.width}px`;
    if (rect.bottom > window.innerHeight) menuEl.style.top = `${y - rect.height}px`;
  });
}

function closeMenu() {
  menuEl?.remove();
  menuEl = null;
}
