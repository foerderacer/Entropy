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

  // Nach "Speichern unter": Datei ist geschrieben, Punkt fuer "ungespeichert" weg
  register('auto-save:mark-clean', async () => {
    dirty = false;
    if (timer) clearTimeout(timer);
    document.dispatchEvent(new CustomEvent('entropy:md-dirty', { detail: false }));
  });
}

function resetTimer() {
  if (timer) clearTimeout(timer);
  const delay = (getSetting('autoSaveDelay') || 120) * 1000;
  timer = setTimeout(() => {
    if (dirty) saveActive();
  }, delay);
}

// Speichert den aktiven Tab an seinen Speicherort. Neue Dateien ohne
// Speicherort bleiben "ungespeichert" (kein Dialog beim automatischen Speichern;
// "Speichern" fragt dafuer ueber "Speichern unter").
async function saveActive() {
  if (!dirty) return;

  const tab = await execute('tabs:get-active');
  if (!tab || !tab.meta?.path || tab.meta.viewer) return;
  if (!window.__TAURI_INTERNALS__) return;

  try {
    const content = await execute('editor:get-content');
    const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    await writeTextFile(tab.meta.path, content);
    dirty = false;
    document.dispatchEvent(new CustomEvent('entropy:md-dirty', { detail: false }));
  } catch (err) {
    console.error('Speichern fehlgeschlagen:', err);
  }
}
