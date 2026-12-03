import { register, execute, has } from '../command-bus.js';
import { getActiveArea } from './area-registry.js';
import { stepZoom } from '../logic/zoom-model.js';
import { computeStats } from '../logic/stats.js';

// Fussleiste eines Datei-Bereichs: Zoom, Thema, Ansichtsmodus, Inhaltsverzeichnis,
// Nummerierung und die Zaehler der Datei. Die Markdown-Teile blendet das
// Stylesheet bei PDF und Tabellen aus (Klasse foot-md).

const MODE_LABELS = { editor: 'Nur Text', preview: 'Nur Vorschau', split: 'Geteilt' };

function button(cls, text, title, onClick) {
  const b = document.createElement('button');
  b.className = cls;
  b.textContent = text;
  b.title = title;
  b.addEventListener('click', onClick);
  return b;
}

export function createFooter(area) {
  const bar = area.foot;

  const left = document.createElement('div');
  left.className = 'status-left';

  const zoomBtn = button('sb-zoom', '100%', 'Zoom: Linksklick hinein, Rechtsklick hinaus (Strg+Mausrad)', () => {
    area.setZoom(stepZoom(area.zoom, 1));
  });
  zoomBtn.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    e.stopPropagation();
    area.setZoom(stepZoom(area.zoom, -1));
  });
  left.appendChild(zoomBtn);

  const themeBtn = button('sb-theme foot-md', 'Theme', 'Thema einstellen', () => {
    if (has('theme:open-settings')) execute('theme:open-settings');
  });
  const modeBtn = button('sb-split foot-md', 'Geteilt', 'Ansichtsmodus', () => {
    area.setViewMode(area.viewMode === 'split' ? 'editor' : area.viewMode === 'editor' ? 'preview' : 'split');
  });
  const tocBtn = button('sb-toc foot-md', 'TOC', 'Inhaltsverzeichnis', () => {
    if (has('toc:toggle')) execute('toc:toggle');
  });
  const outlineBtn = button('sb-outline foot-md', '1.1', 'Nummerierung', () => {
    if (has('outline:toggle')) execute('outline:toggle');
  });
  left.append(themeBtn, modeBtn, tocBtn, outlineBtn);

  const right = document.createElement('div');
  right.className = 'status-right foot-md';
  const lines = document.createElement('span');
  const words = document.createElement('span');
  const chars = document.createElement('span');
  right.append(lines, words, chars);

  bar.append(left, right);

  const setStats = (s) => {
    lines.textContent = `Zeilen: ${s.lines}`;
    words.textContent = `Woerter: ${s.words}`;
    chars.textContent = `Zeichen: ${s.chars}`;
  };
  setStats({ lines: 0, words: 0, chars: 0 });

  area.footer = {
    setZoom(pct) { zoomBtn.textContent = `${pct}%`; },
    setMode(mode) { modeBtn.textContent = MODE_LABELS[mode] || MODE_LABELS.split; },
    setStats,
    setContent(content) { setStats(computeStats(content)); },
  };
}

export function registerStatusCommands() {
  register('status:update', async (content) => {
    if (typeof content !== 'string') return;
    getActiveArea()?.footer?.setContent(content);
  });
}
