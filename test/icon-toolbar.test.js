import { describe, it, expect } from 'vitest';

const DEFAULT_TOOLS = [
  { id: 'bold', label: 'B', cmd: 'format:bold' },
  { id: 'italic', label: 'I', cmd: 'format:italic' },
  { id: 'strikethrough', label: 'S', cmd: 'format:strikethrough' },
  { id: 'code', label: '</>', cmd: 'format:code' },
  { id: 'heading', label: 'H', cmd: 'format:heading' },
  { id: 'sep-1', type: 'separator' },
  { id: 'link', label: 'Lnk', cmd: 'insert:link' },
  { id: 'image', label: 'Img', cmd: 'insert:image' },
  { id: 'table', label: 'Tab', cmd: 'table:wizard' },
  { id: 'formula', label: 'fx', cmd: 'formula:open' },
  { id: 'flowchart', label: 'Flow', cmd: 'flowchart:wizard' },
  { id: 'gantt', label: 'Gantt', cmd: 'gantt:wizard' },
  { id: 'footnote', label: 'Fn', cmd: 'footnote:insert' },
];

function reorder(order, srcId, targetId) {
  const newOrder = [...order];
  const srcIdx = newOrder.indexOf(srcId);
  const targetIdx = newOrder.indexOf(targetId);
  if (srcIdx === -1 || targetIdx === -1) return newOrder;
  newOrder.splice(srcIdx, 1);
  newOrder.splice(targetIdx, 0, srcId);
  return newOrder;
}

describe('icon-toolbar', () => {
  it('hat alle erwarteten Standard-Tools', () => {
    const ids = DEFAULT_TOOLS.map(t => t.id);
    expect(ids).toContain('bold');
    expect(ids).toContain('italic');
    expect(ids).toContain('formula');
    expect(ids).toContain('flowchart');
    expect(ids).toContain('gantt');
    expect(ids).toContain('footnote');
  });

  it('sortiert Tools per Drag um', () => {
    const order = ['bold', 'italic', 'code'];
    const result = reorder(order, 'code', 'bold');
    expect(result).toEqual(['code', 'bold', 'italic']);
  });

  it('verschiebt Tool ans Ende', () => {
    const order = ['a', 'b', 'c'];
    const result = reorder(order, 'a', 'c');
    expect(result).toEqual(['b', 'c', 'a']);
  });

  it('ignoriert unbekannte IDs', () => {
    const order = ['a', 'b'];
    const result = reorder(order, 'x', 'a');
    expect(result).toEqual(['a', 'b']);
  });

  it('identische Quelle und Ziel aendert nichts', () => {
    const order = ['a', 'b', 'c'];
    const result = reorder(order, 'b', 'b');
    expect(result).toEqual(['a', 'b', 'c']);
  });

  it('jedes Tool hat einen Befehl oder ist Separator', () => {
    for (const tool of DEFAULT_TOOLS) {
      if (tool.type === 'separator') continue;
      expect(tool.cmd).toBeTruthy();
    }
  });
});
