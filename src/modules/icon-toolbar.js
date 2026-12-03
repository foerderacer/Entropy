import { register, execute, has } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';

const DEFAULT_TOOLS = [
  { id: 'bold', label: 'B', title: 'Fett', cmd: 'format:bold', cls: 'it-bold' },
  { id: 'italic', label: 'I', title: 'Kursiv', cmd: 'format:italic', cls: 'it-italic' },
  { id: 'code', label: '</>', title: 'Code', cmd: 'format:code' },
  { id: 'heading', label: 'H', title: 'Ueberschrift', cmd: 'format:heading', cls: 'it-heading' },
  { id: 'list', label: '•', title: 'Liste', cmd: 'format:list' },
  { id: 'ordered-list', label: '1.', title: 'Nummerierung', cmd: 'format:ordered-list' },
  { id: 'table', label: 'Tab', title: 'Tabelle einfuegen', cmd: 'table:wizard' },
  { id: 'formula', label: 'fx', title: 'Formel einfuegen', cmd: 'formula:open', cls: 'it-formula' },
  { id: 'image', label: 'Img', title: 'Bild einfuegen', cmd: 'insert:image' },
  { id: 'link', label: 'Lnk', title: 'Link einfuegen', cmd: 'insert:link' },
];

let container;
let toolOrder;

export function initIconToolbar() {
  container = document.getElementById('icon-toolbar');
  if (!container) return;

  const savedOrder = getSetting('iconToolbarOrder');
  if (savedOrder && Array.isArray(savedOrder)) {
    toolOrder = savedOrder;
    const knownIds = DEFAULT_TOOLS.map(t => t.id);
    knownIds.forEach(id => { if (!toolOrder.includes(id)) toolOrder.push(id); });
  } else {
    toolOrder = DEFAULT_TOOLS.map(t => t.id);
  }

  render();

  // Vom Nutzer ein-/ausgeblendet; unabhaengig davon blendet viewer.js die Leiste
  // bei PDF- und Tabellen-Tabs aus (Klasse viewer-hidden), weil sie nur fuer Markdown gilt.
  register('icon-toolbar:toggle', async () => {
    container.classList.toggle('user-hidden');
  });
}

function getOrderedTools() {
  return toolOrder
    .map(id => DEFAULT_TOOLS.find(t => t.id === id))
    .filter(Boolean);
}

function render() {
  container.innerHTML = '';
  let dragSrcId = null;

  for (const tool of getOrderedTools()) {
    if (tool.type === 'separator') {
      const sep = document.createElement('div');
      sep.className = 'icon-toolbar-sep';
      container.appendChild(sep);
      continue;
    }

    const btn = document.createElement('button');
    btn.className = 'icon-tool-btn' + (tool.cls ? ' ' + tool.cls : '');
    btn.textContent = tool.label;
    btn.title = tool.title;
    btn.draggable = true;
    btn.dataset.toolId = tool.id;

    btn.addEventListener('click', async () => {
      if (tool.cmd && has(tool.cmd)) {
        await execute(tool.cmd);
      }
    });

    btn.addEventListener('dragstart', (e) => {
      dragSrcId = tool.id;
      btn.classList.add('dragging');
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', tool.id);
    });

    btn.addEventListener('dragend', () => {
      btn.classList.remove('dragging');
      container.querySelectorAll('.drag-over').forEach(el => el.classList.remove('drag-over'));
    });

    btn.addEventListener('dragover', (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      container.querySelectorAll('.drag-over').forEach(el => el.classList.remove('drag-over'));
      btn.classList.add('drag-over');
    });

    btn.addEventListener('dragleave', () => {
      btn.classList.remove('drag-over');
    });

    btn.addEventListener('drop', (e) => {
      e.preventDefault();
      btn.classList.remove('drag-over');
      const srcId = e.dataTransfer.getData('text/plain');
      if (srcId && srcId !== tool.id) {
        reorder(srcId, tool.id);
      }
    });

    container.appendChild(btn);
  }
}

function reorder(srcId, targetId) {
  const srcIdx = toolOrder.indexOf(srcId);
  const targetIdx = toolOrder.indexOf(targetId);
  if (srcIdx === -1 || targetIdx === -1) return;
  toolOrder.splice(srcIdx, 1);
  toolOrder.splice(targetIdx, 0, srcId);
  setSetting('iconToolbarOrder', [...toolOrder]);
  render();
}
