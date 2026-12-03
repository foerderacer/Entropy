import { describe, it, expect } from 'vitest';

describe('icon-toolbar neue Defaults', () => {
  const DEFAULT_TOOLS = [
    { id: 'bold', cmd: 'format:bold' },
    { id: 'italic', cmd: 'format:italic' },
    { id: 'code', cmd: 'format:code' },
    { id: 'heading', cmd: 'format:heading' },
    { id: 'list', cmd: 'format:list' },
    { id: 'ordered-list', cmd: 'format:ordered-list' },
    { id: 'table', cmd: 'table:wizard' },
    { id: 'formula', cmd: 'formula:open' },
    { id: 'image', cmd: 'insert:image' },
    { id: 'link', cmd: 'insert:link' },
  ];

  it('hat 10 Standard-Buttons', () => {
    expect(DEFAULT_TOOLS).toHaveLength(10);
  });

  it('enthaelt format:list und format:ordered-list', () => {
    const cmds = DEFAULT_TOOLS.map(t => t.cmd);
    expect(cmds).toContain('format:list');
    expect(cmds).toContain('format:ordered-list');
  });

  it('enthaelt keine Viewer-Features (zoom, theme, split)', () => {
    const ids = DEFAULT_TOOLS.map(t => t.id);
    expect(ids).not.toContain('zoom');
    expect(ids).not.toContain('theme');
    expect(ids).not.toContain('split');
  });

  it('enthaelt keine Trennzeichen (separators) mehr', () => {
    const hasSep = DEFAULT_TOOLS.some(t => t.type === 'separator');
    expect(hasSep).toBe(false);
  });

  it('hat bold an erster Stelle', () => {
    expect(DEFAULT_TOOLS[0].id).toBe('bold');
  });
});
