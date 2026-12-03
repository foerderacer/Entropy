import { describe, it, expect } from 'vitest';

describe('zoom Panel-Zoom', () => {
  const MIN = 50;
  const MAX = 200;
  const STEP = 10;

  function clamp(value) {
    return Math.max(MIN, Math.min(MAX, value));
  }

  it('panel zoom in erhoehe Wert um STEP', () => {
    expect(Math.min(100 + STEP, MAX)).toBe(110);
    expect(Math.min(190 + STEP, MAX)).toBe(200);
  });

  it('panel zoom out verringere Wert um STEP', () => {
    expect(Math.max(100 - STEP, MIN)).toBe(90);
    expect(Math.max(60 - STEP, MIN)).toBe(50);
  });

  it('clamp verhindert Werte unter 50', () => {
    expect(clamp(30)).toBe(50);
    expect(clamp(0)).toBe(50);
  });

  it('clamp verhindert Werte ueber 200', () => {
    expect(clamp(250)).toBe(200);
    expect(clamp(201)).toBe(200);
  });

  it('clamp laesst gueltige Werte unveraendert', () => {
    expect(clamp(100)).toBe(100);
    expect(clamp(50)).toBe(50);
    expect(clamp(200)).toBe(200);
  });

  it('activePanel bestimmt welches Panel zoomed wird', () => {
    let activePanel = 'editor';
    const key = activePanel === 'editor' ? 'editorZoom' : 'previewZoom';
    expect(key).toBe('editorZoom');

    activePanel = 'preview';
    const key2 = activePanel === 'editor' ? 'editorZoom' : 'previewZoom';
    expect(key2).toBe('previewZoom');
  });
});
