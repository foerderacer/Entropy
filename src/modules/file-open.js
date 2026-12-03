// Gemeinsamer Einstieg zum Oeffnen von Dateien: waehlt anhand der Endung
// Texteditor, PDF-Reader, Tabellen-Editor oder ein externes Programm.
// Dazu das Menue "Oeffnen mit ...".

import { register, execute } from '../command-bus.js';
import { fileKind, isEditorKind, baseName, dirName } from '../logic/file-types.js';
import { showMenu } from './popup-menu.js';
import { showMessage } from './dialogs.js';

const isTauri = () => !!window.__TAURI_INTERNALS__;
const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);

export function initFileOpen() {
  // areaId (optional): Datei in diesem Datei-Bereich oeffnen, sonst im aktiven
  register('files:open', async (path, areaId) => {
    const kind = fileKind(path);
    const name = baseName(path);
    if (isEditorKind(kind)) {
      if (!isTauri()) return execute('tabs:open', name, '', { path }, areaId);
      const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      const content = await readTextFile(path);
      return execute('tabs:open', name, content, { path }, areaId);
    }
    if (kind === 'pdf' || kind === 'sheet') {
      return execute('tabs:open', name, '', { path, viewer: kind }, areaId);
    }
    return execute('files:open-default', path);
  });

  register('files:open-default', async (path) => {
    if (!isTauri()) return;
    try {
      await invoke('open_default', { path });
    } catch (err) {
      showMessage('Datei konnte nicht geoeffnet werden: ' + err);
    }
  });

  register('files:reveal', async (path) => {
    if (isTauri()) await invoke('open_default', { path: dirName(path) }).catch(() => {});
  });

  register('files:open-with', async (path, x, y) => {
    await showOpenWithMenu(path, x, y);
  });
}

export async function showOpenWithMenu(path, x, y) {
  if (!isTauri()) {
    showMenu([{ label: 'Nur in der Desktop-App verfuegbar', disabled: true }], x, y);
    return;
  }
  const items = [{ label: 'Standardprogramm', action: () => execute('files:open-default', path) }];
  const apps = await invoke('list_open_with_apps', { path }).catch(() => []);
  if (apps.length) {
    items.push('-');
    for (const app of apps) {
      items.push({
        label: app.name,
        action: () => invoke('open_with_app', { path, appId: app.id })
          .catch(err => showMessage('Programm konnte nicht gestartet werden: ' + err)),
      });
    }
  }
  if (/Windows/i.test(navigator.userAgent)) {
    items.push('-', { label: 'Anderes Programm waehlen ...', action: () => invoke('open_with_dialog', { path }).catch(() => {}) });
  }
  items.push('-', { label: 'Ordner im Dateimanager zeigen', action: () => execute('files:reveal', path) });
  showMenu(items, x, y);
}
