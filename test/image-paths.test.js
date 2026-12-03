import { describe, it, expect } from 'vitest';
import {
  resolveImageSrc, docDir, normalizePath, fileUrlToPath, describeLoadError,
  decodeDataUri, formatBase64Size, shortDataLabel, imageMime,
} from '../src/logic/image-paths.js';

const BASE = '/home/u/Nextcloud/auswertung';

describe('docDir', () => {
  it('liefert den Ordner der Datei', () => {
    expect(docDir('/home/u/a/b.md')).toBe('/home/u/a');
    expect(docDir('C:\\Docs\\b.md')).toBe('C:\\Docs');
  });
  it('relativer Name ohne Ordner ergibt leer', () => {
    expect(docDir('b.md')).toBe('');
    expect(docDir(null)).toBe('');
  });
  it('Datei direkt unter der Wurzel', () => {
    expect(docDir('/b.md')).toBe('/');
  });
});

describe('normalizePath', () => {
  it('loest . und .. auf', () => {
    expect(normalizePath('/a/b/./c/../d.png')).toBe('/a/b/d.png');
  });
  it('geht nie ueber die Wurzel hinaus', () => {
    expect(normalizePath('/a/../../x.png')).toBe('/x.png');
  });
  it('Windows-Laufwerk', () => {
    expect(normalizePath('C:\\a\\..\\b\\c.png')).toBe('C:/b/c.png');
  });
});

describe('resolveImageSrc', () => {
  it('relativ ohne ./', () => {
    expect(resolveImageSrc('Abb2_3d_empfohlen.png', BASE)).toEqual({ kind: 'local', path: BASE + '/Abb2_3d_empfohlen.png' });
  });
  it('relativ mit ./', () => {
    expect(resolveImageSrc('./test.png', BASE)).toEqual({ kind: 'local', path: BASE + '/test.png' });
  });
  it('relativ mit ../', () => {
    expect(resolveImageSrc('../bilder/x.png', BASE)).toEqual({ kind: 'local', path: '/home/u/Nextcloud/bilder/x.png' });
  });
  it('relativ in Unterordner', () => {
    expect(resolveImageSrc('img/a/x.png', BASE).path).toBe(BASE + '/img/a/x.png');
  });
  it('URL-kodierte Leerzeichen und Umlaute', () => {
    expect(resolveImageSrc('mein%20Bild.png', BASE).path).toBe(BASE + '/mein Bild.png');
    expect(resolveImageSrc('%C3%9Cbung.png', BASE).path).toBe(BASE + '/Übung.png');
  });
  it('kaputte Prozent-Kodierung bleibt erhalten statt abzustuerzen', () => {
    expect(resolveImageSrc('50%.png', BASE).path).toBe(BASE + '/50%.png');
  });
  it('absoluter Pfad', () => {
    expect(resolveImageSrc('/home/u/x/y.png', BASE)).toEqual({ kind: 'local', path: '/home/u/x/y.png' });
  });
  it('absoluter Windows-Pfad', () => {
    expect(resolveImageSrc('C:\\Bilder\\y.png', 'D:\\x').path).toBe('C:/Bilder/y.png');
  });
  it('file:///', () => {
    expect(resolveImageSrc('file:///home/u/x/y.png', BASE)).toEqual({ kind: 'local', path: '/home/u/x/y.png' });
  });
  it('file:// mit Leerzeichen (%20)', () => {
    expect(resolveImageSrc('file:///home/u/my%20dir/y.png', BASE).path).toBe('/home/u/my dir/y.png');
  });
  it('file:///C:/ (Windows)', () => {
    expect(resolveImageSrc('file:///C:/Bilder/y.png', BASE).path).toBe('C:/Bilder/y.png');
  });
  it('file://localhost/ wird akzeptiert, fremder Rechner nicht', () => {
    expect(resolveImageSrc('file://localhost/a/b.png', BASE).path).toBe('/a/b.png');
    expect(resolveImageSrc('file://server/a/b.png', BASE).kind).toBe('error');
  });
  it('data-URI', () => {
    expect(resolveImageSrc('data:image/png;base64,AAAA', BASE).kind).toBe('data');
  });
  it('http und https bleiben Sache des Browsers', () => {
    expect(resolveImageSrc('https://x.de/a.png', BASE)).toEqual({ kind: 'remote', url: 'https://x.de/a.png' });
    expect(resolveImageSrc('http://x.de/a.png', BASE).kind).toBe('remote');
  });
  it('relativ ohne Speicherort der Datei ist ein Fehler mit Grund', () => {
    const r = resolveImageSrc('test.png', '');
    expect(r.kind).toBe('error');
    expect(r.reason).toMatch(/Speicherort/);
  });
  it('absolut geht auch ohne Speicherort', () => {
    expect(resolveImageSrc('/a/b.png', '').kind).toBe('local');
  });
  it('unbekanntes Schema', () => {
    const r = resolveImageSrc('ftp://x/a.png', BASE);
    expect(r.kind).toBe('error');
    expect(r.reason).toMatch(/ftp/);
  });
  it('leere Quelle', () => {
    expect(resolveImageSrc('  ', BASE).kind).toBe('error');
  });
});

describe('fileUrlToPath', () => {
  it('schneidet Query und Fragment ab', () => {
    expect(fileUrlToPath('file:///a/b.png?x=1#y').path).toBe('/a/b.png');
  });
});

describe('describeLoadError', () => {
  it('fehlende Datei', () => {
    expect(describeLoadError('No such file or directory (os error 2)')).toBe('Datei nicht gefunden');
  });
  it('Zugriff ausserhalb des Bereichs', () => {
    expect(describeLoadError('forbidden path: /etc/x, maybe it is not allowed on the scope')).toMatch(/Zugriff verweigert/);
  });
  it('sonst der Originaltext', () => {
    expect(describeLoadError(new Error('Kaputt'))).toBe('Kaputt');
  });
});

describe('data-URI', () => {
  it('dekodiert Base64', () => {
    const { mime, bytes } = decodeDataUri('data:image/png;base64,iVBORw0=');
    expect(mime).toBe('image/png');
    expect(Array.from(bytes)).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d]);
  });
  it('Groessenangabe', () => {
    expect(formatBase64Size(4)).toBe('3 B');
    expect(formatBase64Size(192000)).toBe('141 KB');
    expect(shortDataLabel('data:image/png;base64', 192000)).toBe('data:image/png;base64,…(141 KB)');
  });
  it('MIME nach Endung', () => {
    expect(imageMime('/a/B.PNG')).toBe('image/png');
    expect(imageMime('/a/x.svg')).toBe('image/svg+xml');
    expect(imageMime('/a/x')).toBe('application/octet-stream');
  });
});
