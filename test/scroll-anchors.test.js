import { describe, it, expect } from 'vitest';
import { findAnchor, sortAnchors } from '../src/logic/scroll-anchors.js';

const A = (start, end) => ({ start, end });

describe('scroll-anchors', () => {
  it('leere Liste', () => {
    expect(findAnchor([], 3)).toBe(null);
  });

  it('findet das enthaltende Element', () => {
    const list = [A(0, 2), A(2, 6), A(6, 9)];
    expect(findAnchor(list, 3)).toBe(list[1]);
    expect(findAnchor(list, 0)).toBe(list[0]);
    expect(findAnchor(list, 8)).toBe(list[2]);
  });

  it('bevorzugt das innerste Element', () => {
    const list = [A(0, 10), A(2, 4), A(4, 6)];
    expect(findAnchor(list, 5)).toBe(list[2]);
    expect(findAnchor(list, 7)).toBe(list[0]);
  });

  it('Luecke: naechster Anfang', () => {
    const list = [A(0, 2), A(10, 12)];
    expect(findAnchor(list, 3)).toBe(list[0]);
    expect(findAnchor(list, 9)).toBe(list[1]);
  });

  it('Zeile vor dem ersten Anker', () => {
    const list = [A(5, 8)];
    expect(findAnchor(list, 1)).toBe(list[0]);
  });

  it('sortAnchors ist stabil', () => {
    const a = { start: 1, end: 5, n: 'a' };
    const b = { start: 1, end: 3, n: 'b' };
    const c = { start: 0, end: 1, n: 'c' };
    expect(sortAnchors([a, b, c]).map(x => x.n)).toEqual(['c', 'a', 'b']);
  });
});
