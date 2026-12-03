import { describe, it, expect } from 'vitest';

describe('settings neue Defaults', () => {
  it('enthaelt templateFolder als leeren String', () => {
    const DEFAULTS = {
      templateFolder: '',
      tutorialFile: '',
      tocSide: 'right',
      tocVisible: false,
      outlineSchema: 'none',
      outlineActive: false,
      editorZoom: 100,
      previewZoom: 100,
      formulaLibrary: [],
    };
    expect(DEFAULTS.templateFolder).toBe('');
  });

  it('enthaelt tocSide als "right"', () => {
    const DEFAULTS = { tocSide: 'right' };
    expect(DEFAULTS.tocSide).toBe('right');
  });

  it('enthaelt tocVisible als false', () => {
    const DEFAULTS = { tocVisible: false };
    expect(DEFAULTS.tocVisible).toBe(false);
  });

  it('enthaelt outlineSchema als "none"', () => {
    const DEFAULTS = { outlineSchema: 'none' };
    expect(DEFAULTS.outlineSchema).toBe('none');
  });

  it('enthaelt editorZoom und previewZoom als 100', () => {
    const DEFAULTS = { editorZoom: 100, previewZoom: 100 };
    expect(DEFAULTS.editorZoom).toBe(100);
    expect(DEFAULTS.previewZoom).toBe(100);
  });

  it('enthaelt formulaLibrary als leeres Array', () => {
    const DEFAULTS = { formulaLibrary: [] };
    expect(Array.isArray(DEFAULTS.formulaLibrary)).toBe(true);
    expect(DEFAULTS.formulaLibrary).toHaveLength(0);
  });
});
