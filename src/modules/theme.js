import { register, execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';

let mediaQuery;

export function initTheme() {
  mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
  applyTheme(getSetting('theme'));
  mediaQuery.addEventListener('change', () => {
    if (getSetting('theme') === 'system') {
      applyTheme('system');
    }
  });

  register('theme:set', async (theme) => {
    setSetting('theme', theme);
    applyTheme(theme);
  });

  register('theme:cycle', async () => {
    const modes = ['system', 'light', 'dark'];
    const current = getSetting('theme');
    const next = modes[(modes.indexOf(current) + 1) % modes.length];
    await execute('theme:set', next);
    return next;
  });

  register('theme:get', async () => getSetting('theme'));

  register('theme:apply-panels', async () => {
    applyPanelTheme('editor-pane', getSetting('editorTheme') || getSetting('theme'));
    applyPanelTheme('preview-pane', getSetting('previewTheme') || getSetting('theme'));
  });

  execute('theme:apply-panels').catch(() => {});
}

function applyTheme(theme) {
  const root = document.documentElement;
  if (theme === 'system') {
    root.removeAttribute('data-theme');
  } else {
    root.setAttribute('data-theme', theme);
  }
}

function applyPanelTheme(elementId, theme) {
  const el = document.getElementById(elementId);
  if (!el) return;
  const isDark = theme === 'dark' || (theme === 'system' && mediaQuery?.matches);
  if (theme === 'system') {
    el.removeAttribute('data-theme');
  } else {
    el.setAttribute('data-theme', theme);
  }
}
