import { register } from '../command-bus.js';
import { getSetting } from './settings.js';
import { UPDATER_ACTIVE } from '../edition.js';

// Wartezeit nach dem Start, bevor leise nach Updates gesucht wird
const STARTUP_DELAY_MS = 3000;

export function initUpdater() {
  register('update:check', async () => {
    await checkForUpdates();
  });

  if (UPDATER_ACTIVE && globalThis.window?.__TAURI_INTERNALS__) {
    setTimeout(() => { checkOnStartup().catch(() => {}); }, STARTUP_DELAY_MS);
  }
}

// Beim Start: Auto-Update an -> still herunterladen und installieren, gilt ab
// dem naechsten Start. Auto-Update aus -> nachfragen. Fehler (z. B. offline)
// bleiben beim Start still.
export async function checkOnStartup() {
  const { check } = await import(/* @vite-ignore */ '@tauri-apps/plugin-updater');
  const update = await check();
  if (!update) return;

  if (getSetting('autoUpdate') !== false) {
    await update.downloadAndInstall();
    console.log(`[updater] Version ${update.version} installiert, gilt ab dem naechsten Start`);
    return;
  }

  const confirmed = confirm(`Neue Version ${update.version} verfügbar, jetzt aktualisieren?`);
  if (!confirmed) return;
  await update.downloadAndInstall();
  showDialog('Aktualisierung installiert. Sie gilt ab dem nächsten Start von Entropy.');
}

async function checkForUpdates() {
  if (!globalThis.window?.__TAURI_INTERNALS__) {
    showDialog('Aktualisierungsprüfung ist nur in der installierten App verfügbar.');
    return;
  }

  if (!UPDATER_ACTIVE) {
    showDialog('In der internen Fassung ist die Update-Funktion ausgeschaltet. Sie wird lokal gebaut und installiert.');
    return;
  }

  try {
    const { check } = await import(/* @vite-ignore */ '@tauri-apps/plugin-updater');
    const update = await check();

    if (!update) {
      showDialog('Entropy ist auf dem neuesten Stand.');
      return;
    }

    const notes = update.body ? `\n\nHinweise:\n${update.body}` : '';
    const confirmed = confirm(
      `Version ${update.version} ist verfügbar.${notes}\n\nJetzt herunterladen und installieren?`
    );

    if (!confirmed) return;

    await update.downloadAndInstall();

    showDialog('Aktualisierung installiert. Sie gilt ab dem nächsten Start von Entropy.');
  } catch (err) {
    const msg = err?.message || String(err);
    if (msg.includes('No update available') || msg.includes('up to date')) {
      showDialog('Entropy ist auf dem neuesten Stand.');
    } else {
      showDialog(`Fehler bei der Aktualisierungsprüfung:\n${msg}`);
    }
  }
}

function showDialog(msg) {
  // eslint-disable-next-line no-alert
  globalThis.alert?.(msg) ?? console.log('[updater]', msg);
}
