// Abgleich von Markdown-Dateien mit der Platte:
//  - Auto-Speichern je Reiter (Verzoegerung aus den Einstellungen)
//  - Beobachten der Datei: Aenderungen durch ein anderes Programm werden uebernommen
//    (still ohne eigene Aenderungen, sonst Hinweis mit Wahl)
//  - Speichern ueberschreibt nie eine fremde Aenderung, ohne dass der Nutzer es will

import { register, execute } from '../command-bus.js';
import { getSetting } from './settings.js';
import {
  getActiveArea, activeTabOf, areaOfTab, findTab, allTabs, getArea, getTabText, isViewerTab, emit,
} from './area-registry.js';
import { decideExternalChange, canOverwrite } from '../logic/external-change.js';
import { drafts } from './drafts.js';
import { newDraftId } from '../logic/draft-store.js';
import { showMessage } from './dialogs.js';
import { baseName, extOf } from '../logic/file-types.js';

const isTauri = () => !!window.__TAURI_INTERNALS__;

const timers = new Map();   // tabId -> Timeout (Auto-Speichern)
const watchers = new Map(); // tabId -> unwatch
const draftTimers = new Map(); // tabId -> Timeout (Entwurf sichern)

const DRAFT_DELAY = 1000; // ms nach der letzten Eingabe

// ---------- Platte lesen und schreiben ----------

async function readDisk(path) {
  try {
    const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    return await readTextFile(path);
  } catch {
    return null; // Datei fehlt oder ist nicht lesbar
  }
}

async function writeDisk(path, text) {
  const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
  await writeTextFile(path, text);
}

function setDirty(tab, dirty) {
  if (tab.dirty === dirty) return;
  tab.dirty = dirty;
  if (!dirty) dropDraft(tab);
  emit('entropy:tab-dirty', { tabId: tab.id, dirty });
}

// ---------- Entwuerfe ----------
// Ungespeicherte Reiter werden laufend im Hintergrund gesichert. Der Entwurf bleibt nach
// "Nicht speichern" und nach einem Absturz erhalten und kommt beim naechsten Start wieder.

/** Sichert den aktuellen Text eines ungespeicherten Reiters. */
export function writeDraft(tab) {
  if (!tab || isViewerTab(tab) || !tab.dirty) return;
  const fresh = !tab.draftId;
  if (fresh) tab.draftId = newDraftId();
  const ok = drafts.save(tab.draftId, {
    name: tab.name,
    path: tab.meta?.path || null,
    text: getTabText(tab),
    base: tab.disk ?? null,
  });
  if (!ok) console.warn('Entwurf konnte nicht gesichert werden (Speicher voll?)');
  // Neu angelegt: der gespeicherte Stand der Reiter muss die Kennung kennen
  if (fresh) emit('entropy:layout-changed');
}

function scheduleDraft(tab) {
  clearTimeout(draftTimers.get(tab.id));
  draftTimers.set(tab.id, setTimeout(() => {
    draftTimers.delete(tab.id);
    const t = findTab(tab.id);
    if (t) writeDraft(t);
  }, DRAFT_DELAY));
}

/** Verwirft den Entwurf eines Reiters (gespeichert oder bewusst geschlossen). */
export function dropDraft(tab) {
  if (!tab) return;
  clearTimeout(draftTimers.get(tab.id));
  draftTimers.delete(tab.id);
  if (tab.draftId) drafts.remove(tab.draftId);
  tab.draftId = null;
}

/** Sichert sofort alle ungespeicherten Reiter (vor dem Beenden). */
export function flushDrafts() {
  for (const tab of allTabs()) {
    if (tab.dirty && !isViewerTab(tab)) {
      clearTimeout(draftTimers.get(tab.id));
      draftTimers.delete(tab.id);
      writeDraft(tab);
    }
  }
}

// ---------- Speichern ----------

/**
 * Schreibt den Reiter auf die Platte. Ohne force wird nicht geschrieben, wenn die
 * Datei inzwischen von einem anderen Programm geaendert wurde; dann erscheint der
 * Hinweis im Bereich. Gibt true zurueck, wenn geschrieben wurde.
 */
export async function saveTab(tab, { force = false } = {}) {
  if (!tab || isViewerTab(tab) || !tab.meta?.path || !isTauri()) return false;
  const text = getTabText(tab);
  if (!force) {
    const disk = await readDisk(tab.meta.path);
    if (!canOverwrite({ known: tab.disk, disk })) {
      setConflict(tab, true);
      return false;
    }
  }
  try {
    tab.ignoreUntil = Date.now() + 2500;
    await writeDisk(tab.meta.path, text);
    tab.ignoreUntil = Date.now() + 1500;
    tab.disk = text;
    setConflict(tab, false);
    // Waehrend des Schreibens weitergetippt? Dann bleibt der Reiter ungespeichert.
    setDirty(tab, getTabText(tab) !== text);
    return true;
  } catch (err) {
    console.error('Speichern fehlgeschlagen:', err);
    return false;
  }
}

function resetTimer(tab) {
  clearTimeout(timers.get(tab.id));
  const delay = (getSetting('autoSaveDelay') || 120) * 1000;
  timers.set(tab.id, setTimeout(() => {
    timers.delete(tab.id);
    const t = findTab(tab.id);
    if (t?.dirty) saveTab(t).catch(() => {});
  }, delay));
}

// ---------- Beobachten ----------

/** Beobachtet die Datei eines Markdown-Reiters; ohne Pfad oder ausserhalb der Desktop-App passiert nichts. */
export async function trackTab(tab) {
  if (!tab || isViewerTab(tab) || !tab.meta?.path || !isTauri()) return;
  if (watchers.has(tab.id)) return;
  watchers.set(tab.id, null);
  try {
    const { watch } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const unwatch = await watch(tab.meta.path, (event) => {
      if (Date.now() < (tab.ignoreUntil || 0)) return;
      const t = event?.type;
      if (t && typeof t === 'object' && 'access' in t) return;
      onExternalChange(tab).catch(() => {});
    }, { delayMs: 400 });
    if (watchers.has(tab.id)) watchers.set(tab.id, unwatch);
    else unwatch();
  } catch (err) {
    watchers.delete(tab.id);
    console.warn('Datei kann nicht beobachtet werden:', err);
  }
}

export function untrackTab(tabId) {
  const unwatch = watchers.get(tabId);
  watchers.delete(tabId);
  unwatch?.();
  clearTimeout(timers.get(tabId));
  timers.delete(tabId);
}

/**
 * Speichert die eigene Fassung als Kopie ("Speichern unter"). Das Original bleibt
 * unveraendert. Danach zeigt der Reiter die Kopie. Gibt true zurueck, wenn gespeichert wurde.
 */
export async function saveCopyAs(tab) {
  if (!tab || isViewerTab(tab) || !tab.meta?.path || !isTauri()) return false;
  const text = getTabText(tab);
  const original = tab.meta.path;
  const ext = extOf(original);
  const filters = ext === 'md' || ext === 'markdown'
    ? [{ name: 'Markdown', extensions: ['md', 'markdown'] }]
    : (ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : []);
  const { save } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
  const path = await save({ defaultPath: original.replace(/(\.[^./\\]+)?$/, ' (Kopie)$1'), filters });
  if (!path) return false;
  if (path === original) {
    showMessage('Bitte einen anderen Namen waehlen: Das Original wird nicht ueberschrieben.');
    return false;
  }
  try {
    await writeDisk(path, text);
  } catch (err) {
    showMessage('Speichern fehlgeschlagen: ' + (err?.message || err));
    return false;
  }
  await execute('tabs:rename', tab.id, baseName(path), path);
  tab.disk = text;
  setConflict(tab, false);
  setDirty(tab, getTabText(tab) !== text);
  return true;
}

async function onExternalChange(tab) {
  const live = findTab(tab.id);
  if (!live?.meta?.path) return;
  const disk = await readDisk(live.meta.path);
  if (disk == null) return; // geloescht oder gerade ersetzt: nichts tun
  const action = decideExternalChange({ known: live.disk, disk, dirty: !!live.dirty });
  if (action === 'reload') applyDiskText(live, disk);
  else if (action === 'conflict') setConflict(live, true);
}

/** Uebernimmt Text von der Platte in den Reiter (ohne ihn als geaendert zu markieren). */
export function applyDiskText(tab, text) {
  tab.disk = text;
  const area = areaOfTab(tab.id);
  if (area && area.activeTabId === tab.id && area.view) {
    const view = area.view;
    const head = Math.min(view.state.selection.main.head, text.length);
    area.suppressChange = true;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: text },
      selection: { anchor: head },
    });
    area.suppressChange = false;
    area.refreshNow?.();
  } else {
    tab.state = null;
    tab.content = text;
  }
  setConflict(tab, false);
  setDirty(tab, false);
}

// ---------- Hinweis bei Aenderung von aussen ----------

function setConflict(tab, on) {
  if (!!tab.conflict === on) return;
  tab.conflict = on;
  const area = areaOfTab(tab.id);
  if (area) renderBanner(area);
}

/** Zeigt oder versteckt den Hinweis des Bereichs fuer seinen aktiven Reiter. */
export function renderBanner(area) {
  const el = area.banner;
  if (!el) return;
  const tab = activeTabOf(area);
  if (!tab?.conflict || isViewerTab(tab)) {
    el.style.display = 'none';
    el.textContent = '';
    return;
  }
  el.textContent = '';
  const msg = document.createElement('span');
  msg.textContent = `"${tab.name}" wurde ausserhalb von Entropy geaendert. `;
  const reload = document.createElement('button');
  reload.className = 'sheet-btn';
  reload.textContent = 'Neu laden (eigene Aenderungen verwerfen)';
  reload.addEventListener('click', async () => {
    const disk = await readDisk(tab.meta.path);
    if (disk != null) applyDiskText(tab, disk);
    else setConflict(tab, false);
  });
  const copy = document.createElement('button');
  copy.className = 'sheet-btn';
  copy.textContent = 'Meine Version als Kopie speichern ...';
  copy.addEventListener('click', () => { saveCopyAs(tab).catch(console.error); });
  el.append(msg, reload, copy);
  el.style.display = 'flex';
}

// ---------- Befehle und Ereignisse ----------

export function initFileSync() {
  register('auto-save:save-now', async () => {
    const tab = activeTabOf(getActiveArea());
    if (tab && !isViewerTab(tab)) await saveTab(tab);
  });

  // Nach "Speichern unter": Datei ist geschrieben, der aktuelle Text ist der Stand der Platte
  register('auto-save:mark-clean', async () => {
    const tab = activeTabOf(getActiveArea());
    if (!tab) return;
    tab.disk = getTabText(tab);
    clearTimeout(timers.get(tab.id));
    timers.delete(tab.id);
    setConflict(tab, false);
    setDirty(tab, false);
    trackTab(tab);
  });

  document.addEventListener('entropy:tab-edited', (e) => {
    const tab = findTab(e.detail.tabId);
    if (!tab) return;
    if (tab.meta?.path) resetTimer(tab);
    scheduleDraft(tab);
  });

  // Fenster wird geschlossen oder verliert den Fokus: Entwuerfe nicht verlieren
  window.addEventListener('pagehide', flushDrafts);
  window.addEventListener('blur', flushDrafts);

  document.addEventListener('entropy:tab-activated', (e) => {
    const area = getArea(e.detail.areaId);
    if (area) renderBanner(area);
  });
}
