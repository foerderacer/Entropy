import { register, execute, has } from '../command-bus.js';
import { getSetting, setSetting, getAllSettings } from './settings.js';
import { UPDATER_ACTIVE } from '../edition.js';
import { showMessage } from './dialogs.js';

// Erweiterungen koennen eigene Zeilen ins Einstellungsfenster haengen.
// fn({ form, row, el }) baut die Zeilen und gibt optional eine async-Funktion
// zurueck, die beim Speichern aufgerufen wird.
const extensions = [];

export function registerSettingsExtension(fn) {
  extensions.push(fn);
}

export function initSettingsWindow() {
  register('settings:open-window', async (section) => showSettingsDialog(section));
}

function el(tag, props, children) {
  const e = document.createElement(tag);
  if (props) Object.entries(props).forEach(([k, v]) => {
    if (k === 'cls') e.className = v;
    else if (k === 'text') e.textContent = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v);
  });
  if (children) children.forEach(c => { if (c) e.appendChild(typeof c === 'string' ? document.createTextNode(c) : c); });
  return e;
}

function row(label, input) {
  const r = el('div', { cls: 'settings-row' });
  r.appendChild(el('label', { text: label }));
  r.appendChild(input);
  return r;
}

function select(opts, value) {
  const s = el('select');
  opts.forEach(([v, t]) => {
    const o = el('option', { value: v, text: t });
    if (v === value) o.selected = true;
    s.appendChild(o);
  });
  return s;
}

function rangeWithValue(min, max, step, value) {
  const input = el('input', { type: 'range', min: String(min), max: String(max), step: String(step), value: String(value) });
  const val = el('span', { text: value + '%', cls: 'settings-range-val' });
  input.addEventListener('input', () => { val.textContent = input.value + '%'; });
  const wrap = el('div', { cls: 'settings-range-wrap' }, [input, val]);
  return { wrap, input, val };
}

function folderPicker(initialValue) {
  const wrap = el('div', { cls: 'settings-path-wrap' });
  const text = el('input', { type: 'text', value: initialValue, cls: 'settings-path-input' });
  const btn = el('button', { text: '...', cls: 'settings-path-btn' });
  btn.addEventListener('click', async () => {
    if (window.__TAURI_INTERNALS__) {
      try {
        const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
        const path = await open({ directory: true });
        if (path) text.value = path;
      } catch { /* Abgebrochen */ }
    }
  });
  wrap.appendChild(text);
  wrap.appendChild(btn);
  return { wrap, text };
}

function filePicker(initialValue, extensions) {
  const wrap = el('div', { cls: 'settings-path-wrap' });
  const text = el('input', { type: 'text', value: initialValue, cls: 'settings-path-input' });
  const btn = el('button', { text: '...', cls: 'settings-path-btn' });
  btn.addEventListener('click', async () => {
    if (window.__TAURI_INTERNALS__) {
      try {
        const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
        const path = await open({ filters: [{ name: 'Dateien', extensions }] });
        if (path) text.value = path;
      } catch { /* Abgebrochen */ }
    }
  });
  wrap.appendChild(text);
  wrap.appendChild(btn);
  return { wrap, text };
}

async function showSettingsDialog(section) {
  const s = getAllSettings();
  // Notschalter Kompatibilitaetsmodus: nur fuer das AppImage unter Linux mit Wayland
  const display = window.__TAURI_INTERNALS__
    ? await window.__TAURI_INTERNALS__.invoke('display_backend_info').catch(() => null)
    : null;
  const overlay = el('div', { cls: 'modal-overlay' });
  const modal = el('div', { cls: 'modal modal-medium' });

  modal.appendChild(el('h3', { text: 'Einstellungen' }));

  const form = el('div', { cls: 'settings-form' });
  const themeOpts = [['system', 'System'], ['light', 'Hell'], ['dark', 'Dunkel']];

  const themeLabel = el('div', { cls: 'settings-section-label', text: 'Thema' });
  form.appendChild(themeLabel);

  const hdThemeSel = select(themeOpts, s.headerTheme);
  form.appendChild(row('Header-Thema', hdThemeSel));

  const nbThemeSel = select(themeOpts, s.notebookTheme);
  form.appendChild(row('Notebook-Thema', nbThemeSel));

  const edThemeSel = select(themeOpts, s.editorTheme);
  form.appendChild(row('Editor-Thema', edThemeSel));

  const pvThemeSel = select(themeOpts, s.previewTheme);
  form.appendChild(row('Vorschau-Thema', pvThemeSel));

  form.appendChild(el('div', { cls: 'settings-section-label', text: 'Allgemein' }));

  const pmSel = select([['flat', 'Flache Liste'], ['submenu', 'Untermenues']], s.pluginMenuStyle || 'flat');
  form.appendChild(row('Plugin-Menue', pmSel));

  const { wrap: zoomWrap, input: zoomInput } = rangeWithValue(50, 200, 10, s.zoom);
  form.appendChild(row('Zoom (global)', zoomWrap));

  const { wrap: edZoomWrap, input: edZoomInput } = rangeWithValue(50, 200, 10, s.editorZoom);
  form.appendChild(row('Panel-Zoom Editor', edZoomWrap));

  const { wrap: pvZoomWrap, input: pvZoomInput } = rangeWithValue(50, 200, 10, s.previewZoom);
  form.appendChild(row('Panel-Zoom Vorschau', pvZoomWrap));

  const asInput = el('input', { type: 'number', min: '10', max: '600', step: '10', value: String(s.autoSaveDelay) });
  form.appendChild(row('Auto-Speichern (Sek.)', asInput));

  const lnCheck = el('input', { type: 'checkbox' });
  lnCheck.checked = s.lineNumbers;
  form.appendChild(row('Zeilennummern', lnCheck));

  const wwCheck = el('input', { type: 'checkbox' });
  wwCheck.checked = s.wordWrap;
  form.appendChild(row('Zeilenumbruch', wwCheck));

  const tocSideOpts = [['right', 'Rechts'], ['left', 'Links']];
  const tocSideSel = select(tocSideOpts, s.tocSide);
  form.appendChild(row('TOC-Seite', tocSideSel));

  const nbSideSel = select([['left', 'Links'], ['right', 'Rechts']], s.notebookSide || 'left');
  form.appendChild(row('Notebook-Seite', nbSideSel));

  const { wrap: tplWrap, text: tplText } = folderPicker(s.templateFolder || '');
  form.appendChild(row('Vorlagen-Ordner', tplWrap));

  const { wrap: tutWrap, text: tutText } = filePicker(s.tutorialFile || '', ['md', 'markdown']);
  form.appendChild(row('Tutorial-Datei', tutWrap));

  let auCheck = null;
  if (UPDATER_ACTIVE) {
    auCheck = el('input', { type: 'checkbox' });
    auCheck.checked = s.autoUpdate !== false;
    form.appendChild(row('Auto-Update', auCheck));
  }

  let compatCheck = null;
  if (display?.applicable) {
    compatCheck = el('input', { type: 'checkbox' });
    compatCheck.checked = !!display.compat;
    const r = row('Kompatibilitaetsmodus', compatCheck);
    r.title = 'Erzwingt die Anzeige ueber X11 (aktuell: ' + (display.active === 'wayland' ? 'Wayland' : 'X11')
      + '). Wirkt nach dem Neustart.';
    form.appendChild(r);
  }

  const extSavers = extensions.map(fn => fn({ form, row, el })).filter(f => typeof f === 'function');

  modal.appendChild(form);

  const actions = el('div', { cls: 'modal-actions' });
  actions.appendChild(el('button', { text: 'Abbrechen', onclick: () => overlay.remove() }));
  const saveBtn = el('button', { cls: 'primary', text: 'Speichern' });
  saveBtn.addEventListener('click', async () => {
    setSetting('headerTheme', hdThemeSel.value);
    setSetting('notebookTheme', nbThemeSel.value);
    setSetting('editorTheme', edThemeSel.value);
    setSetting('previewTheme', pvThemeSel.value);

    if (getSetting('pluginMenuStyle') !== pmSel.value) {
      setSetting('pluginMenuStyle', pmSel.value);
      if (has('toolbar:refresh')) await execute('toolbar:refresh');
    }

    if (compatCheck && compatCheck.checked !== !!display.compat) {
      await window.__TAURI_INTERNALS__.invoke('display_backend_set_compat', { on: compatCheck.checked }).catch(() => {});
      showMessage('Der Kompatibilitaetsmodus wirkt nach dem Neustart von Entropy.');
    }

    const zoom = parseInt(zoomInput.value, 10);
    if (zoom >= 50 && zoom <= 200) {
      setSetting('zoom', zoom);
      if (has('zoom:set')) await execute('zoom:set', zoom);
    }

    const edZoom = parseInt(edZoomInput.value, 10);
    if (edZoom >= 50 && edZoom <= 200) {
      if (has('zoom:set-editor')) await execute('zoom:set-editor', edZoom);
    }

    const pvZoom = parseInt(pvZoomInput.value, 10);
    if (pvZoom >= 50 && pvZoom <= 200) {
      if (has('zoom:set-preview')) await execute('zoom:set-preview', pvZoom);
    }

    setSetting('autoSaveDelay', parseInt(asInput.value, 10));
    setSetting('lineNumbers', lnCheck.checked);
    setSetting('wordWrap', wwCheck.checked);
    setSetting('templateFolder', tplText.value.trim());
    setSetting('tutorialFile', tutText.value.trim());

    if (auCheck) setSetting('autoUpdate', auCheck.checked);

    for (const saveExt of extSavers) await saveExt();

    const prevTocSide = getSetting('tocSide');
    const newTocSide = tocSideSel.value;
    setSetting('tocSide', newTocSide);
    if (prevTocSide !== newTocSide && has('toc:set-side')) {
      await execute('toc:set-side', newTocSide);
    }

    const prevNbSide = getSetting('notebookSide') || 'left';
    if (prevNbSide !== nbSideSel.value && has('notebooks:set-side')) {
      await execute('notebooks:set-side', nbSideSel.value);
    }

    if (has('theme:apply-panels')) await execute('theme:apply-panels');
    overlay.remove();
  });
  actions.appendChild(saveBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);
  if (section === 'theme') {
    themeLabel.scrollIntoView({ block: 'start' });
    hdThemeSel.focus();
  }
}
