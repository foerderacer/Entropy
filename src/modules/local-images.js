// Laedt Bilder der Vorschau, die der WebView nicht selbst aufloesen kann:
// relative Pfade (zum Ordner der Markdown-Datei), absolute Pfade, file:-URLs
// und grosse eingebettete data:-Bilder. Gelesen wird nur; die Markdown-Datei
// wird nie veraendert.
//
// Das Bild wird ueber das Dateiplugin gelesen und als Blob-URL angezeigt. Das
// braucht weder das Asset-Protokoll noch eine Lockerung der Sicherheitsregeln;
// es gilt derselbe Dateizugriffsbereich wie fuer das Oeffnen von Dateien.

import {
  resolveImageSrc, describeLoadError, imageMime, decodeDataUri, bigDataStore,
} from '../logic/image-paths.js';

const isTauri = () => !!window.__TAURI_INTERNALS__;

const MAX_CACHE = 80;
const REVALIDATE_MS = 3000;
const FAIL_MS = 1500;

const cache = new Map();    // key -> { url, stamp, checkedAt }
const inflight = new Map(); // key -> Promise<entry>
const failures = new Map(); // key -> { reason, at }

function remember(key, entry) {
  const old = cache.get(key);
  if (old && old.url !== entry.url) URL.revokeObjectURL(old.url);
  cache.delete(key);
  cache.set(key, entry);
  while (cache.size > MAX_CACHE) {
    const [oldKey, oldEntry] = cache.entries().next().value;
    URL.revokeObjectURL(oldEntry.url);
    cache.delete(oldKey);
  }
}

async function statStamp(path) {
  try {
    const { stat } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const s = await stat(path);
    return `${s.mtime ? new Date(s.mtime).getTime() : 0}:${s.size}`;
  } catch {
    return null;
  }
}

async function loadFile(path) {
  if (!isTauri()) throw new Error('Lokale Bilder gibt es nur in der Desktop-App');
  const { readFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
  const bytes = await readFile(path);
  const url = URL.createObjectURL(new Blob([bytes], { type: imageMime(path) }));
  return { url, stamp: await statStamp(path), checkedAt: Date.now() };
}

function loadData(uri) {
  const { mime, bytes } = decodeDataUri(uri);
  return { url: URL.createObjectURL(new Blob([bytes], { type: mime })), stamp: null, checkedAt: Date.now() };
}

function load(key, loader) {
  let p = inflight.get(key);
  if (!p) {
    p = Promise.resolve().then(loader).then((entry) => {
      remember(key, entry);
      failures.delete(key);
      return entry;
    }).catch((err) => {
      failures.set(key, { reason: describeLoadError(err), at: Date.now() });
      throw err;
    }).finally(() => inflight.delete(key));
    inflight.set(key, p);
  }
  return p;
}

function showError(img, path, reason, original) {
  const box = document.createElement('span');
  box.className = 'img-error';
  box.title = reason;
  const head = document.createElement('strong');
  head.textContent = 'Bild nicht geladen' + (img.alt ? `: ${img.alt}` : '');
  const where = document.createElement('code');
  where.textContent = path || original || '';
  const why = document.createElement('span');
  why.textContent = reason;
  box.append(head, where, why);
  for (const a of ['data-line-start', 'data-line-end']) {
    if (img.hasAttribute(a)) box.setAttribute(a, img.getAttribute(a));
  }
  img.replaceWith(box);
}

function setSrc(img, url) {
  img.src = url;
  img.removeAttribute('data-entropy-pending');
}

/**
 * Setzt fuer alle Platzhalter-Bilder im Container die Quelle.
 * Bereits geladene Bilder sind sofort da (kein Flackern bei jedem Tastendruck).
 */
export function applyLocalImages(container, baseDir) {
  const images = container.querySelectorAll('img[data-entropy-src], img[data-entropy-data]');
  for (const img of images) {
    const bigId = img.getAttribute('data-entropy-data');
    if (bigId) {
      handle(img, 'data:' + bigId, () => loadData(bigDataStore.get(bigId)), null, bigDataStore.has(bigId));
      continue;
    }
    const original = img.getAttribute('data-entropy-src');
    const r = resolveImageSrc(original, baseDir);
    if (r.kind === 'error') { showError(img, original, r.reason, original); continue; }
    if (r.kind === 'data') { try { setSrc(img, loadData(r.uri).url); } catch (e) { showError(img, '', describeLoadError(e), 'data-URI'); } continue; }
    if (r.kind === 'remote') { setSrc(img, r.url); continue; }
    img.setAttribute('data-entropy-path', r.path);
    handle(img, 'file:' + r.path, () => loadFile(r.path), r.path, true, container);
  }
}

function handle(img, key, loader, path, available, container) {
  if (!available) { showError(img, '', 'Bilddaten nicht mehr vorhanden', 'data-URI'); return; }
  const hit = cache.get(key);
  if (hit) {
    setSrc(img, hit.url);
    if (path && Date.now() - hit.checkedAt > REVALIDATE_MS) revalidate(key, path, hit, container);
    return;
  }
  const failed = failures.get(key);
  if (failed && Date.now() - failed.at < FAIL_MS) { showError(img, path, failed.reason, ''); return; }
  load(key, loader).then(
    (entry) => { if (img.isConnected) setSrc(img, entry.url); },
    (err) => { if (img.isConnected) showError(img, path, describeLoadError(err), ''); },
  );
}

// Hat sich die Datei auf der Platte geaendert (z. B. neue Abbildung aus Python),
// wird das Bild im Hintergrund neu gelesen.
async function revalidate(key, path, hit, container) {
  hit.checkedAt = Date.now();
  const stamp = await statStamp(path);
  if (stamp === null || stamp === hit.stamp) return;
  try {
    const entry = await loadFile(path);
    remember(key, entry);
    for (const img of container.querySelectorAll('img[data-entropy-path]')) {
      if (img.getAttribute('data-entropy-path') === path) img.src = entry.url;
    }
  } catch { /* altes Bild bleibt stehen */ }
}
