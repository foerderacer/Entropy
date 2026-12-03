// Viewer-Tabs fuer Dateien, die nicht im Markdown-Editor laufen (PDF, Tabellen).
// Jeder Tab behaelt seine Instanz, damit ungespeicherte Aenderungen beim
// Tab-Wechsel erhalten bleiben. Geoeffnete Dateien werden beobachtet und bei
// Aenderung auf der Platte neu geladen.

import { register, execute } from '../command-bus.js';
import { baseName, extOf } from '../logic/file-types.js';
import { showOpenWithMenu } from './file-open.js';
import { showMessage } from './dialogs.js';
import { getActiveArea, findTab } from './area-registry.js';
import { setupBarOverflow } from './bar-overflow.js';

const isTauri = () => !!window.__TAURI_INTERNALS__;

const instances = new Map();

const tabZoom = (inst) => findTab(inst.tabId)?.zoom ?? 100;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/**
 * Viewer-Teil eines Datei-Bereichs (PDF und Tabellen). Jeder Tab behaelt seine
 * Instanz; sichtbar ist je Bereich hoechstens eine. Die Instanzen gehoeren zum
 * Reiter und wandern mit ihm in einen anderen Bereich.
 */
export function createViewer(area) {
  const pane = area.viewerPane;
  area.viewerShown = false;
  area.viewerActiveId = null;

  const ctl = {
    show(tab) {
      area.viewerShown = true;
      area.el.classList.add('viewer-active');
      for (const inst of instances.values()) {
        if (inst.area === area) inst.root.style.display = 'none';
      }
      area.viewerActiveId = tab.id;
      let inst = instances.get(tab.id);
      if (!inst) {
        inst = createInstance(tab, area);
        instances.set(tab.id, inst);
      }
      inst.root.style.display = 'flex';
      ctl.applyZoom();
    },

    hide() {
      area.viewerShown = false;
      area.viewerActiveId = null;
      area.el.classList.remove('viewer-active');
    },

    /** Instanz eines Reiters, der in diesen Bereich verschoben wurde. */
    adopt(tabId) {
      const inst = instances.get(tabId);
      if (!inst || inst.area === area) return;
      inst.area = area;
      inst.root.style.display = 'none';
      pane.appendChild(inst.root);
    },

    /** Jede Instanz bekommt den Zoom ihres eigenen Reiters. */
    applyZoom() {
      for (const inst of instances.values()) {
        if (inst.area === area) inst.impl?.setZoomPercent?.(tabZoom(inst));
      }
    },
  };
  area.viewer = ctl;
  return ctl;
}

export function viewerInstance(tabId) {
  return instances.get(tabId) || null;
}

export function initViewer() {
  register('viewer:can-close', async (tabId) => {
    const inst = instances.get(tabId);
    if (!inst || !inst.dirty) return true;
    return !!globalThis.confirm?.(`"${inst.name}" hat ungespeicherte Aenderungen. Trotzdem schliessen?`);
  });

  register('viewer:close', async (tabId) => {
    const inst = instances.get(tabId);
    if (!inst) return;
    inst.unwatch?.();
    inst.impl?.destroy();
    inst.root.remove();
    instances.delete(tabId);
  });

  register('viewer:save', async () => {
    const area = getActiveArea();
    const inst = instances.get(area?.viewerActiveId);
    if (inst) await save(inst);
  });

  register('viewer:save-as', async () => {
    const area = getActiveArea();
    const inst = instances.get(area?.viewerActiveId);
    if (inst) await saveAs(inst);
  });

  register('viewer:is-active', async () => !!getActiveArea()?.viewerShown);
}

// ---------- Instanz ----------

function createInstance(tab, area) {
  const inst = {
    tabId: tab.id,
    area,
    path: tab.meta.path || null,
    name: tab.name,
    kind: tab.meta.viewer,
    bytes: tab.meta.bytes || null,
    dirty: false,
    saveChoice: null,
    ignoreUntil: 0,
  };
  const root = el('div', 'viewer-instance');
  inst.root = root;

  const bar = el('div', 'viewer-bar');
  inst.title = el('span', 'viewer-title', inst.name);
  inst.title.title = inst.path || inst.name;
  bar.appendChild(inst.title);
  inst.status = el('span', 'viewer-status');
  bar.appendChild(inst.status);
  const spacer = el('span', 'viewer-spacer');
  bar.appendChild(spacer);
  const overflow = [];
  const button = (label, title, fn) => {
    const b = el('button', 'sheet-btn', label);
    b.title = title;
    b.addEventListener('click', fn);
    bar.appendChild(b);
    overflow.push({ el: b, menuItem: (anchor) => ({ label: label.replace(/ ▾$/, ''), action: () => fn({ currentTarget: anchor }) }) });
    return b;
  };
  if (inst.kind === 'sheet') inst.saveBtn = button('Speichern', 'Speichern (Strg+S)', () => save(inst));
  button('Neu laden', 'Datei neu von der Platte laden', () => reload(inst, true));
  button('Oeffnen mit ▾', 'In einem anderen Programm oeffnen', (e) => {
    if (!inst.path) return;
    const r = e.currentTarget.getBoundingClientRect();
    showOpenWithMenu(inst.path, r.left, r.bottom + 2);
  });
  root.appendChild(bar);
  inst.fitBar = setupBarOverflow(bar, overflow);

  inst.banner = el('div', 'viewer-banner');
  inst.banner.style.display = 'none';
  root.appendChild(inst.banner);

  inst.body = el('div', 'viewer-body');
  root.appendChild(inst.body);
  area.viewerPane.appendChild(root);

  open(inst).catch(err => showError(inst, err));
  return inst;
}

function showError(inst, err) {
  inst.body.textContent = '';
  const box = el('div', 'viewer-error');
  box.textContent = 'Datei konnte nicht geladen werden: ' + (err?.message || err);
  inst.body.appendChild(box);
}

async function readBytes(inst) {
  if (inst.bytes && !inst.path) return inst.bytes;
  if (!inst.path || !isTauri()) throw new Error('Nur in der Desktop-App verfuegbar');
  const { readFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
  return readFile(inst.path);
}

async function open(inst) {
  inst.status.textContent = 'Laedt ...';
  const bytes = await readBytes(inst);
  if (inst.kind === 'pdf') {
    const { PdfViewer } = await import('./viewers/pdf-viewer.js');
    inst.impl = new PdfViewer(inst.body, { onFitZoom: (pct) => inst.area.setZoom(pct, true, findTab(inst.tabId)) });
    inst.impl.setZoomPercent(tabZoom(inst), false);
    await inst.impl.load(bytes);
  } else {
    const [{ SheetEditor }, io] = await Promise.all([
      import('./viewers/sheet-editor.js'),
      import('./viewers/sheet-io.js'),
    ]);
    inst.io = io;
    const wb = await io.loadWorkbook(inst.path || inst.name, bytes);
    inst.impl = new SheetEditor(inst.body, wb, {
      onDirty: () => setDirty(inst, true),
      onSave: () => save(inst),
    });
    inst.impl.setZoomPercent(tabZoom(inst));
  }
  inst.status.textContent = '';
  await watchFile(inst);
}

async function reload(inst, askIfDirty) {
  if (inst.dirty && askIfDirty && !globalThis.confirm?.('Ungespeicherte Aenderungen verwerfen und neu laden?')) return;
  try {
    const bytes = await readBytes(inst);
    if (inst.kind === 'pdf') await inst.impl.load(bytes);
    else {
      inst.impl.replaceWorkbook(await inst.io.loadWorkbook(inst.path, bytes));
      inst.impl.setZoomPercent(tabZoom(inst));
    }
    setDirty(inst, false);
    inst.banner.style.display = 'none';
  } catch (err) {
    inst.status.textContent = 'Neu laden fehlgeschlagen';
    console.error(err);
  }
}

function setDirty(inst, dirty) {
  inst.dirty = dirty;
  inst.status.textContent = dirty ? 'geaendert' : '';
  inst.title.classList.toggle('dirty', dirty);
}

// ---------- Beobachten ----------

async function watchFile(inst) {
  if (!isTauri() || !inst.path) return;
  inst.unwatch?.();
  inst.unwatch = null;
  try {
    const { watch } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    inst.unwatch = await watch(inst.path, (event) => {
      if (Date.now() < inst.ignoreUntil) return;
      const t = event?.type;
      if (t && typeof t === 'object' && 'access' in t) return;
      onExternalChange(inst);
    }, { delayMs: 400 });
  } catch (err) {
    console.warn('Datei kann nicht beobachtet werden:', err);
  }
}

function onExternalChange(inst) {
  if (!inst.dirty) { reload(inst, false); return; }
  inst.banner.textContent = 'Die Datei wurde ausserhalb von Entropy geaendert. ';
  const btnReload = el('button', 'sheet-btn', 'Neu laden (eigene Aenderungen verwerfen)');
  btnReload.addEventListener('click', () => reload(inst, false));
  const btnIgnore = el('button', 'sheet-btn', 'Ignorieren');
  btnIgnore.addEventListener('click', () => { inst.banner.style.display = 'none'; });
  inst.banner.append(btnReload, btnIgnore);
  inst.banner.style.display = 'flex';
}

// ---------- Speichern (Variante A: Warnung beim ersten Speichern) ----------

function askSaveMode(inst) {
  return new Promise((resolve) => {
    const overlay = el('div', 'modal-overlay');
    const modal = el('div', 'modal modal-medium');
    modal.appendChild(el('h3', '', 'Speichern'));
    const p = el('p', 'viewer-save-hint');
    p.textContent = 'Entropy bearbeitet nur die Grundfunktionen. ' + inst.io.saveLossHint(inst.impl.wb.source.type)
      + ' Soll die Originaldatei ueberschrieben oder eine Kopie gespeichert werden?';
    modal.appendChild(p);
    const actions = el('div', 'modal-actions');
    const done = (v) => { overlay.remove(); resolve(v); };
    const cancel = el('button', '', 'Abbrechen');
    cancel.addEventListener('click', () => done(null));
    const copy = el('button', '', 'Als Kopie speichern ...');
    copy.addEventListener('click', () => done('copy'));
    const over = el('button', 'primary', 'Ueberschreiben');
    over.addEventListener('click', () => done('overwrite'));
    actions.append(cancel, copy, over);
    modal.appendChild(actions);
    overlay.appendChild(modal);
    overlay.addEventListener('click', (e) => { if (e.target === overlay) done(null); });
    document.body.appendChild(overlay);
    over.focus();
  });
}

async function save(inst) {
  if (inst.kind !== 'sheet' || !inst.impl) return;
  if (!isTauri()) { showMessage('Speichern ist nur in der Desktop-App verfuegbar.'); return; }
  inst.impl.commitEdit();
  if (!inst.saveChoice) {
    const choice = await askSaveMode(inst);
    if (!choice) return;
    if (choice === 'copy') {
      if (!(await saveAs(inst, inst.path.replace(/(\.[^./\\]+)$/, ' (Kopie)$1')))) return;
    } else {
      await writeOut(inst, inst.path);
    }
    inst.saveChoice = 'ok';
    return;
  }
  await writeOut(inst, inst.path);
}

/**
 * Speichern unter: Ort und Namen neu waehlen. Tabellen werden im selben Format
 * geschrieben, PDF wird als Kopie abgelegt. Danach zeigt der Tab auf die neue Datei.
 * Gibt true zurueck, wenn gespeichert wurde.
 */
async function saveAs(inst, defaultPath) {
  if (!isTauri()) { showMessage('Speichern ist nur in der Desktop-App verfuegbar.'); return false; }
  const ext = extOf(inst.path || inst.name);
  const { save: saveDialog } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
  const target = await saveDialog({
    defaultPath: defaultPath || inst.path || inst.name,
    filters: ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : [],
  });
  if (!target) return false;
  if (inst.kind === 'sheet' && inst.impl) {
    inst.impl.commitEdit();
    if (!(await writeOut(inst, target))) return false;
  } else {
    try {
      const bytes = await readBytes(inst);
      const { writeFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      await writeFile(target, bytes);
    } catch (err) {
      showMessage('Speichern fehlgeschlagen: ' + (err?.message || err));
      return false;
    }
  }
  inst.path = target;
  inst.name = baseName(target);
  inst.title.textContent = inst.name;
  inst.title.title = target;
  inst.saveChoice = 'ok';
  await execute('tabs:rename', inst.tabId, inst.name, target).catch(() => {});
  await watchFile(inst);
  return true;
}

async function writeOut(inst, path) {
  try {
    inst.status.textContent = 'Speichert ...';
    const bytes = await inst.io.saveWorkbook(inst.impl.wb, inst.impl.computeValue);
    const { writeFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    inst.ignoreUntil = Date.now() + 2000;
    await writeFile(path, bytes);
    inst.ignoreUntil = Date.now() + 1500;
    setDirty(inst, false);
    inst.status.textContent = 'Gespeichert';
    setTimeout(() => { if (!inst.dirty) inst.status.textContent = ''; }, 2000);
    return true;
  } catch (err) {
    inst.status.textContent = 'Speichern fehlgeschlagen';
    showMessage('Speichern fehlgeschlagen: ' + (err?.message || err));
    return false;
  }
}
