import { register, execute } from '../command-bus.js';
import { getSetting } from './settings.js';

// Themen pro Bereich (Einstellungen, jeweils System/Hell/Dunkel):
//   headerTheme   – Rahmen: Menueleiste, Reiterleiste, Markdown-Kopfzeile,
//                   Icon-Leiste, Statusleiste (sowie Dialoge und Seitenleisten)
//   notebookTheme – Notebook-Panel
//   editorTheme   – Editor
//   previewTheme  – Vorschau
// "Ansicht → Thema" oeffnet die Einstellungen beim Abschnitt Thema.

let mediaQuery;

const PANELS = [
  ['.editor-pane', 'editorTheme'],
  ['.preview-pane', 'previewTheme'],
  ['#notebooks-panel', 'notebookTheme'],
];

export function initTheme() {
  mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  applyAll();
  mediaQuery.addEventListener('change', applyAll);
  document.addEventListener('entropy:area-created', applyAll);

  register('theme:open-settings', async () => execute('settings:open-window', 'theme'));
  register('theme:apply-panels', async () => applyAll());
}

function resolve(theme) {
  if (theme === 'dark' || theme === 'light') return theme;
  return mediaQuery?.matches ? 'dark' : 'light';
}

function applyAll() {
  const header = getSetting('headerTheme');
  const root = document.documentElement;
  if (header === 'light' || header === 'dark') root.setAttribute('data-theme', header);
  else root.removeAttribute('data-theme');

  for (const [selector, key] of PANELS) {
    for (const el of document.querySelectorAll(selector)) {
      el.classList.add('theme-area');
      el.setAttribute('data-theme', resolve(getSetting(key)));
    }
  }
}
