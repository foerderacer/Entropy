import { describe, it, expect } from 'vitest';
import { relativePath, linkTarget, isImagePath } from '../src/logic/image-paths.js';

describe('relativePath', () => {
  it('Datei im selben Ordner', () => {
    expect(relativePath('/home/a/doc', '/home/a/doc/bild.png')).toBe('bild.png');
  });

  it('Datei in einem Unterordner', () => {
    expect(relativePath('/home/a/doc', '/home/a/doc/img/bild.png')).toBe('img/bild.png');
  });

  it('Datei in einem Nachbarordner', () => {
    expect(relativePath('/home/a/doc', '/home/a/andere/x.pdf')).toBe('../andere/x.pdf');
  });

  it('weiter oben', () => {
    expect(relativePath('/home/a/doc/sub', '/home/x.md')).toBe('../../../x.md');
  });

  it('Windows-Pfade mit Laufwerk', () => {
    expect(relativePath('C:\\Users\\a\\doc', 'C:\\Users\\a\\bild.png')).toBe('../bild.png');
  });

  it('anderes Laufwerk: absoluter Pfad', () => {
    expect(relativePath('C:\\doc', 'D:\\bild.png')).toBe('D:/bild.png');
  });

  it('eine Datei mit dem Namen des eigenen Ordners liegt eine Ebene hoeher', () => {
    expect(relativePath('/a/b', '/a/b')).toBe('../b');
  });
});

describe('linkTarget und isImagePath', () => {
  it('kodiert Leerzeichen und Klammern', () => {
    expect(linkTarget('mein bild (1).png')).toBe('mein%20bild%20%281%29.png');
  });

  it('laesst Umlaute und Schraegstriche in Ruhe', () => {
    expect(linkTarget('../Bilder/Übersicht.png')).toBe('../Bilder/Übersicht.png');
  });

  it('erkennt Bilder', () => {
    expect(isImagePath('/a/x.PNG')).toBe(true);
    expect(isImagePath('/a/x.svg')).toBe(true);
    expect(isImagePath('/a/x.pdf')).toBe(false);
    expect(isImagePath('/a/png')).toBe(false);
  });
});
