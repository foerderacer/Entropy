import { describe, it, expect } from 'vitest';
import { extractRelatedDocuments } from '../src/logic/doc-hierarchy.js';

describe('extractRelatedDocuments', () => {
  it('erkennt explizite Eltern-Links', () => {
    const src = '**Eltern:** [Parent](../parent.md)\n\nText';
    const r = extractRelatedDocuments(src);
    expect(r.parents).toEqual(['../parent.md']);
    expect(r.children).toEqual([]);
  });

  it('erkennt explizite Kinder-Links', () => {
    const src = '**Kinder:** [Kind](sub/kind.md)\n\nText';
    const r = extractRelatedDocuments(src);
    expect(r.children).toEqual(['sub/kind.md']);
    expect(r.parents).toEqual([]);
  });

  it('explizite Eltern und Kinder zusammen', () => {
    const src = '**Eltern:** [P](../p.md)\n**Kinder:** [K](k.md)\nText';
    const r = extractRelatedDocuments(src);
    expect(r.parents).toEqual(['../p.md']);
    expect(r.children).toEqual(['k.md']);
  });

  it('Fallback: ../ gilt als Eltern', () => {
    const src = 'Siehe [hoch](../oben.md) und [runter](sub/unten.md)';
    const r = extractRelatedDocuments(src);
    expect(r.parents).toEqual(['../oben.md']);
    expect(r.children).toEqual(['sub/unten.md']);
  });

  it('dedupliziert Links (Set)', () => {
    const src = '[A](same.md) und [B](same.md)';
    const r = extractRelatedDocuments(src);
    expect(r.children.length).toBe(1);
  });

  it('ignoriert absolute URLs', () => {
    const src = '[Web](https://example.com/page.md)';
    const r = extractRelatedDocuments(src);
    expect(r.parents).toEqual([]);
    expect(r.children).toEqual([]);
  });

  it('leerer Inhalt ergibt leere Listen', () => {
    const r = extractRelatedDocuments('');
    expect(r.parents).toEqual([]);
    expect(r.children).toEqual([]);
  });
});
