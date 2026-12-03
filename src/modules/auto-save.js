import { register, execute } from '../command-bus.js';
import { getSetting } from './settings.js';

let timer = null;
let dirty = false;

export function initAutoSave() {
  register('auto-save:mark-dirty', async () => {
    dirty = true;
    document.dispatchEvent(new CustomEvent('entropy:md-dirty', { detail: true }));
    resetTimer();
  });

  register('auto-save:save-now', async () => {
    await saveActive();
  });
}

function resetTimer() {
  if (timer) clearTimeout(timer);
  const delay = (getSetting('autoSaveDelay') || 120) * 1000;
  timer = setTimeout(() => {
    if (dirty) saveActive();
  }, delay);
}

async function saveActive() {
  if (!dirty) return;
  dirty = false;

  const tab = await execute('tabs:get-active');
  if (!tab || !tab.meta?.path || tab.meta.viewer) return;

  if (window.__TAURI_INTERNALS__) {
    try {
      const content = await execute('editor:get-content');
      const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      await writeTextFile(tab.meta.path, content);
      document.dispatchEvent(new CustomEvent('entropy:md-dirty', { detail: false }));
    } catch (err) {
      console.error('Auto-Save fehlgeschlagen:', err);
    }
  }
}
