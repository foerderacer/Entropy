// Beenden mit Ungespeichertem: Fenster "Speichern / Nicht speichern / Abbrechen".
// Entwuerfe werden laufend gesichert (file-sync.js); "Nicht speichern" und ein Absturz
// verlieren also nichts, die Entwuerfe kommen beim naechsten Start wieder.

import { execute } from '../command-bus.js';
import { allTabs, isViewerTab } from './area-registry.js';
import { flushDrafts, saveTab } from './file-sync.js';
import { viewerInstance } from './viewer.js';
import { saveLayoutNow } from './dock.js';
import { askUnsaved } from './dialogs.js';

/** Reiter mit ungespeicherten Aenderungen (Markdown-Dateien und Tabellen). */
export function unsavedTabs() {
  return allTabs().filter(t => (isViewerTab(t) ? viewerInstance(t.id)?.dirty : t.dirty));
}

function prepareExit() {
  flushDrafts();
  saveLayoutNow();
}

/** Speichert alle; false, wenn etwas nicht gespeichert werden konnte (Konflikt, abgebrochen). */
async function saveAll(tabs) {
  for (const tab of tabs) {
    if (isViewerTab(tab)) {
      await execute('tabs:activate', tab.id);
      await execute('viewer:save');
      if (viewerInstance(tab.id)?.dirty) return false;
    } else if (tab.meta?.path) {
      await saveTab(tab);
      if (tab.dirty) {
        await execute('tabs:activate', tab.id); // zeigt den Hinweis bei Aenderung von aussen
        return false;
      }
    } else {
      await execute('tabs:activate', tab.id);
      await execute('file:save-as');
      if (tab.dirty) return false;
    }
  }
  return true;
}

/** Darf das Fenster geschlossen werden? Fragt bei Ungespeichertem nach. */
export async function confirmExit() {
  const dirty = unsavedTabs();
  if (dirty.length) {
    const choice = await askUnsaved(dirty.map(t => t.name));
    if (choice === 'cancel') return false;
    if (choice === 'save' && !(await saveAll(dirty))) return false;
  }
  prepareExit();
  return true;
}

export function initExitGuard() {
  if (!window.__TAURI_INTERNALS__) {
    // Browser (Entwicklung): nur sichern, keine Rueckfrage
    window.addEventListener('beforeunload', prepareExit);
    return;
  }
  import(/* @vite-ignore */ '@tauri-apps/api/window').then(async ({ getCurrentWindow }) => {
    const win = getCurrentWindow();
    await win.onCloseRequested(async (event) => {
      event.preventDefault();
      let ok = true;
      try {
        ok = await confirmExit();
      } catch (err) {
        console.error('Beenden:', err);
        try { prepareExit(); } catch { /* egal */ }
      }
      if (ok) await win.destroy();
    });
  }).catch(err => console.warn('Beenden-Abfrage nicht verfuegbar:', err));
}
