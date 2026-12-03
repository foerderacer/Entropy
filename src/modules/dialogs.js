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

// ---------- Auswahlfenster mit mehreren Knoepfen ----------

/**
 * Kleines Fenster mit Text, optionaler Liste und Knoepfen.
 * buttons: [{ label, value, primary }]; Escape und Klick daneben geben cancelValue zurueck.
 * Ein eigenes Fenster der Oberflaeche (nicht das des Betriebssystems), damit es in der
 * Desktop-App und im Browser gleich aussieht und drei Knoepfe hat.
 */
export function choiceDialog({ title, text, lines = [], buttons, cancelValue = null }) {
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'modal-overlay';
    overlay.style.zIndex = '3500';
    const modal = document.createElement('div');
    modal.className = 'modal modal-medium';
    const h = document.createElement('h3');
    h.textContent = title;
    modal.appendChild(h);
    if (text) {
      const p = document.createElement('p');
      p.className = 'viewer-save-hint';
      p.textContent = text;
      modal.appendChild(p);
    }
    if (lines.length) {
      const ul = document.createElement('ul');
      ul.className = 'choice-lines';
      for (const l of lines) {
        const li = document.createElement('li');
        li.textContent = l;
        ul.appendChild(li);
      }
      modal.appendChild(ul);
    }
    const actions = document.createElement('div');
    actions.className = 'modal-actions';
    const done = (value) => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve(value);
    };
    let primaryBtn = null;
    for (const b of buttons) {
      const btn = document.createElement('button');
      btn.textContent = b.label;
      if (b.primary) { btn.className = 'primary'; primaryBtn = btn; }
      btn.addEventListener('click', () => done(b.value));
      actions.appendChild(btn);
    }
    modal.appendChild(actions);
    overlay.appendChild(modal);
    overlay.addEventListener('mousedown', (e) => { if (e.target === overlay) done(cancelValue); });
    const onKey = (e) => {
      if (e.key === 'Escape') { e.stopPropagation(); done(cancelValue); }
    };
    document.addEventListener('keydown', onKey, true);
    document.body.appendChild(overlay);
    primaryBtn?.focus();
  });
}

/** Beim Beenden mit Ungespeichertem: 'save' | 'discard' | 'cancel'. */
export function askUnsaved(names) {
  const shown = names.slice(0, 8);
  const rest = names.length - shown.length;
  return choiceDialog({
    title: 'Ungespeicherte Aenderungen',
    text: names.length === 1
      ? 'Diese Datei hat ungespeicherte Aenderungen:'
      : `${names.length} Dateien haben ungespeicherte Aenderungen:`,
    lines: rest > 0 ? [...shown, `... und ${rest} weitere`] : shown,
    buttons: [
      { label: 'Abbrechen', value: 'cancel' },
      { label: 'Nicht speichern', value: 'discard' },
      { label: 'Speichern', value: 'save', primary: true },
    ],
    cancelValue: 'cancel',
  });
}

/** Datei auf einen Bereich mit offener Markdown-Datei gezogen: 'open' | 'insert' | null. */
export function askDropAction(names, insertLabel = 'Einfuegen') {
  const shown = names.slice(0, 6);
  const rest = names.length - shown.length;
  return choiceDialog({
    title: 'Datei ablegen',
    lines: rest > 0 ? [...shown, `... und ${rest} weitere`] : shown,
    buttons: [
      { label: 'Abbrechen', value: null },
      { label: 'Oeffnen', value: 'open' },
      { label: insertLabel, value: 'insert', primary: true },
    ],
    cancelValue: null,
  });
}
