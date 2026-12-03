// Hinweis- und Rueckfrage-Fenster.
// In der Desktop-App bleiben window.alert/confirm stumm (WebView zeigt sie
// nicht an). Dort deshalb echte Programmfenster ueber das Dialog-Plugin; im
// Browser (Entwicklung, Tests) weiter alert/confirm.
function isTauri() {
  return !!globalThis.window?.__TAURI_INTERNALS__;
}

export async function showMessage(text, kind = 'info') {
  if (isTauri()) {
    try {
      const { message } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
      await message(text, { title: 'Entropy', kind });
      return;
    } catch (err) {
      console.error('[dialogs]', err);
    }
  }
  // eslint-disable-next-line no-alert
  globalThis.alert?.(text) ?? console.log('[dialogs]', text);
}

export async function askYesNo(text) {
  if (isTauri()) {
    try {
      const { ask } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
      return await ask(text, { title: 'Entropy', kind: 'info', okLabel: 'Ja', cancelLabel: 'Nein' });
    } catch (err) {
      console.error('[dialogs]', err);
    }
  }
  // eslint-disable-next-line no-alert
  return !!globalThis.confirm?.(text);
}
