import { register, execute, has } from '../command-bus.js';
import { getSetting } from './settings.js';

let sbZoomBtn;
let sbThemeBtn;
let sbSplitBtn;
let sbTocBtn;
let sbOutlineBtn;
let sbLines;
let sbWords;
let sbChars;

export function initStatusBar() {
  const bar = document.getElementById('status-bar');
  if (!bar) return;

  const left = document.createElement('div');
  left.className = 'status-left';

  sbZoomBtn = document.createElement('button');
  sbZoomBtn.id = 'sb-zoom';
  sbZoomBtn.title = 'Zoom';
  sbZoomBtn.addEventListener('click', () => {
    if (has('zoom:in')) execute('zoom:in').then(updateZoomLabel);
  });
  left.appendChild(sbZoomBtn);

  sbThemeBtn = document.createElement('button');
  sbThemeBtn.id = 'sb-theme';
  sbThemeBtn.title = 'Thema einstellen';
  sbThemeBtn.textContent = 'Theme';
  sbThemeBtn.addEventListener('click', () => {
    if (has('theme:open-settings')) execute('theme:open-settings');
  });
  left.appendChild(sbThemeBtn);

  sbSplitBtn = document.createElement('button');
  sbSplitBtn.id = 'sb-split';
  sbSplitBtn.title = 'Ansichtsmodus';
  sbSplitBtn.textContent = 'Geteilt';
  sbSplitBtn.addEventListener('click', () => {
    if (has('view:cycle-mode')) execute('view:cycle-mode').then(updateSplitLabel);
  });
  left.appendChild(sbSplitBtn);

  sbTocBtn = document.createElement('button');
  sbTocBtn.id = 'sb-toc';
  sbTocBtn.title = 'Inhaltsverzeichnis';
  sbTocBtn.textContent = 'TOC';
  sbTocBtn.addEventListener('click', () => {
    if (has('toc:toggle')) execute('toc:toggle');
  });
  left.appendChild(sbTocBtn);

  sbOutlineBtn = document.createElement('button');
  sbOutlineBtn.id = 'sb-outline';
  sbOutlineBtn.title = 'Nummerierung';
  sbOutlineBtn.textContent = '1.1';
  sbOutlineBtn.addEventListener('click', () => {
    if (has('outline:toggle')) execute('outline:toggle');
  });
  left.appendChild(sbOutlineBtn);

  const right = document.createElement('div');
  right.className = 'status-right';

  sbLines = document.createElement('span');
  sbLines.id = 'status-lines';
  sbLines.textContent = 'Zeilen: 0';
  right.appendChild(sbLines);

  sbWords = document.createElement('span');
  sbWords.id = 'status-words';
  sbWords.textContent = 'Woerter: 0';
  right.appendChild(sbWords);

  sbChars = document.createElement('span');
  sbChars.id = 'status-chars';
  sbChars.textContent = 'Zeichen: 0';
  right.appendChild(sbChars);

  bar.appendChild(left);
  bar.appendChild(right);

  updateZoomLabel(getSetting('zoom'));

  register('status:update', async (content) => {
    if (typeof content !== 'string') return;
    const lines = content.split('\n').length;
    const words = content.trim() === '' ? 0 : content.trim().split(/\s+/).length;
    const chars = content.length;
    sbLines.textContent = `Zeilen: ${lines}`;
    sbWords.textContent = `Woerter: ${words}`;
    sbChars.textContent = `Zeichen: ${chars}`;
  });
}

function updateZoomLabel(value) {
  if (sbZoomBtn) sbZoomBtn.textContent = `${value ?? getSetting('zoom')}%`;
}

function updateSplitLabel(mode) {
  if (!sbSplitBtn) return;
  switch (mode) {
    case 'editor': sbSplitBtn.textContent = 'Nur Text'; break;
    case 'preview': sbSplitBtn.textContent = 'Nur Vorschau'; break;
    default: sbSplitBtn.textContent = 'Geteilt';
  }
}
