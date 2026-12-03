// Reine Logik fuer Bildquellen im Markdown (ohne DOM, ohne Tauri).
// Unterscheidet das Schema einer Bildquelle und loest lokale Pfade relativ zum
// Ordner der Markdown-Datei auf. Aendert nie die Markdown-Datei selbst.

const WIN_DRIVE = /^[A-Za-z]:[\\/]/;

/** Ordner einer Datei. Fuer einen Namen ohne Ordner (relativer Aufruf) ''. */
export function docDir(path) {
  if (!path) return '';
  const p = String(path);
  const i = Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\'));
  if (i < 0) return '';
  if (i === 0) return p.slice(0, 1);
  return p.slice(0, i);
}

export function isAbsolutePath(p) {
  return p.startsWith('/') || p.startsWith('\\\\') || WIN_DRIVE.test(p);
}

function safeDecode(s) {
  try { return decodeURIComponent(s); } catch { return s; }
}

/** Fasst `.` und `..` zusammen; Trenner im Ergebnis ist immer `/`. */
export function normalizePath(p) {
  let prefix = '';
  let rest = String(p);
  const drive = /^([A-Za-z]:)[\\/]/.exec(rest);
  if (drive) {
    prefix = drive[1] + '/';
    rest = rest.slice(3);
  } else if (rest.startsWith('\\\\')) {
    prefix = '//';
    rest = rest.slice(2);
  } else if (rest.startsWith('/') || rest.startsWith('\\')) {
    prefix = '/';
  }
  const out = [];
  for (const seg of rest.split(/[\\/]+/)) {
    if (seg === '' || seg === '.') continue;
    if (seg === '..') {
      if (out.length && out[out.length - 1] !== '..') out.pop();
      else if (!prefix) out.push('..');
      continue;
    }
    out.push(seg);
  }
  return prefix + out.join('/');
}

/** `file:///home/a%20b/x.png` -> `/home/a b/x.png`; `file:///C:/x.png` -> `C:/x.png`. */
export function fileUrlToPath(url) {
  const m = /^file:(?:\/\/([^/?#]*))?([^?#]*)/i.exec(url);
  if (!m) return { error: 'Ungueltige file-URL' };
  const host = m[1] || '';
  if (host && host.toLowerCase() !== 'localhost') {
    return { error: `file-URL mit Rechnername "${host}" wird nicht unterstuetzt` };
  }
  let path = safeDecode(m[2] || '');
  if (/^\/[A-Za-z]:[\\/]/.test(path)) path = path.slice(1);
  if (!path) return { error: 'file-URL ohne Pfad' };
  return { path };
}

/**
 * Wertet eine Bildquelle aus.
 * Ergebnis:
 *  { kind: 'data', uri }      eingebettetes Bild
 *  { kind: 'remote', url }    http(s)/blob, unveraendert dem Browser ueberlassen
 *  { kind: 'local', path }    absoluter lokaler Pfad (Aufloesung ist schon erfolgt)
 *  { kind: 'error', reason }  nicht aufloesbar, reason ist ein deutscher Text
 */
export function resolveImageSrc(src, baseDir) {
  const s = String(src ?? '').trim();
  if (!s) return { kind: 'error', reason: 'Leerer Bildpfad' };

  if (/^data:/i.test(s)) return { kind: 'data', uri: s };
  if (/^(https?:)?\/\//i.test(s) && !/^file:/i.test(s)) {
    return { kind: 'remote', url: s.startsWith('//') ? 'https:' + s : s };
  }
  if (/^blob:/i.test(s)) return { kind: 'remote', url: s };

  if (/^file:/i.test(s)) {
    const r = fileUrlToPath(s);
    if (r.error) return { kind: 'error', reason: r.error };
    return { kind: 'local', path: normalizePath(r.path) };
  }

  // Anderes Schema (mailto:, asset:, ...), Laufwerksbuchstaben ausgenommen
  const scheme = /^([A-Za-z][A-Za-z0-9+.-]+):/.exec(s);
  if (scheme && !WIN_DRIVE.test(s)) {
    return { kind: 'error', reason: `Schema "${scheme[1]}:" wird fuer Bilder nicht unterstuetzt` };
  }

  const path = safeDecode(s);
  if (isAbsolutePath(path)) return { kind: 'local', path: normalizePath(path) };

  if (!baseDir) {
    return {
      kind: 'error',
      reason: 'Relativer Pfad, aber die Datei hat noch keinen Speicherort (erst speichern oder absoluten Pfad nutzen)',
    };
  }
  return { kind: 'local', path: normalizePath(baseDir.replace(/[\\/]+$/, '') + '/' + path) };
}

const MIME = {
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  gif: 'image/gif',
  webp: 'image/webp',
  bmp: 'image/bmp',
  avif: 'image/avif',
  ico: 'image/x-icon',
  svg: 'image/svg+xml',
};

export function imageMime(path) {
  const m = /\.([A-Za-z0-9]+)$/.exec(String(path));
  return (m && MIME[m[1].toLowerCase()]) || 'application/octet-stream';
}

/** Macht aus einem Fehler vom Dateiplugin einen kurzen deutschen Grund. */
export function describeLoadError(err) {
  const msg = String(err?.message ?? err ?? '');
  if (/no such file|not found|os error 2|cannot find|nicht gefunden/i.test(msg)) return 'Datei nicht gefunden';
  if (/forbidden path|scope|not allowed|permission|os error 13|denied/i.test(msg)) {
    return 'Zugriff verweigert (Pfad liegt ausserhalb des erlaubten Bereichs oder ist nicht lesbar)';
  }
  if (/is a directory|os error 21/i.test(msg)) return 'Pfad ist ein Ordner, keine Bilddatei';
  return msg || 'Unbekannter Fehler';
}

// ---------- eingebettete Bilder (data:) ----------

/** Ab dieser Laenge wird eine data:-URI nicht mehr ins HTML geschrieben. */
export const BIG_DATA_URI = 2048;

/** Grosse data:-URIs der aktuellen Vorschau (Schluessel = Hash), vom Renderer gefuellt. */
export const bigDataStore = new Map();

/** Kurzer Hash (FNV-1a) als Schluessel fuer den Bildcache. */
export function hashString(str) {
  let h = 0x811c9dc5;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(36) + '-' + str.length.toString(36);
}

/** `142 KB` aus der Laenge einer Base64-Nutzlast. */
export function formatBase64Size(base64Length) {
  const bytes = Math.floor(base64Length * 3 / 4);
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** Kurzform fuer den Editor: `data:image/png;base64,…(142 KB)`. */
export function shortDataLabel(header, payloadLength) {
  return `${header},…(${formatBase64Size(payloadLength)})`;
}

/** data:-URI -> { mime, bytes } (nur Base64). */
export function decodeDataUri(uri) {
  const m = /^data:([^;,]*)((?:;[^;,]*)*?),/i.exec(uri);
  if (!m) throw new Error('Ungueltige data-URI');
  const isB64 = /;base64/i.test(m[2]);
  const body = uri.slice(m[0].length);
  if (!isB64) {
    const text = safeDecode(body);
    return { mime: m[1] || 'text/plain', bytes: new TextEncoder().encode(text) };
  }
  const bin = atob(body.replace(/\s+/g, ''));
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return { mime: m[1] || 'application/octet-stream', bytes };
}

// ---------- Pfade fuer Links und Bilder ----------

/** Relativer Pfad von einem Ordner zu einer Datei. Auf anderem Laufwerk: der absolute Pfad. */
export function relativePath(fromDir, toPath) {
  const split = (p) => {
    const n = normalizePath(p);
    const m = /^([A-Za-z]:\/|\/\/|\/)?(.*)$/.exec(n);
    return { prefix: m[1] || '', segs: m[2] ? m[2].split('/') : [] };
  };
  const from = split(fromDir);
  const to = split(toPath);
  if (from.prefix.toLowerCase() !== to.prefix.toLowerCase()) return normalizePath(toPath);
  let i = 0;
  while (i < from.segs.length && i < to.segs.length - 1 && from.segs[i] === to.segs[i]) i++;
  const ups = from.segs.length - i;
  return '../'.repeat(ups) + to.segs.slice(i).join('/');
}

/** Zeichen, die ein Markdown-Link-Ziel stoeren, kodieren (Leerzeichen, Klammern, spitze Klammern). */
export function linkTarget(path) {
  return String(path).replace(/[ ()<>]/g, c => '%' + c.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0'));
}

/** Endung einer Bilddatei, die Entropy einfuegen kann. */
export function isImagePath(path) {
  return /\.(png|jpe?g|gif|svg|webp|bmp|avif)$/i.test(String(path));
}
