import { register, execute, has } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import { getActiveArea } from './area-registry.js';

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

let toolOrder;
const containers = new Set();

function loadOrder() {
  const savedOrder = getSetting('iconToolbarOrder');
  if (savedOrder && Array.isArray(savedOrder)) {
    toolOrder = savedOrder;
    const knownIds = DEFAULT_TOOLS.map(t => t.id);
    knownIds.forEach(id => { if (!toolOrder.includes(id)) toolOrder.push(id); });
  } else {
    toolOrder = DEFAULT_TOOLS.map(t => t.id);
  }

}

/** Markdown-Leiste eines Datei-Bereichs (area.iconbar). */
export function createIconToolbar(area) {
  if (!toolOrder) loadOrder();
  containers.add(area.iconbar);
  area.cleanup.push(() => containers.delete(area.iconbar));
  render(area.iconbar);
  // Andere Module (z. B. Nummerierung) haengen hier ihre Knoepfe an.
  document.dispatchEvent(new CustomEvent('entropy:icon-toolbar-created', { detail: { area } }));
}

export function registerIconToolbarCommands() {
  // Vom Nutzer ein-/ausgeblendet; bei PDF und Tabellen blendet das Stylesheet die
  // Leiste ohnehin aus (Klasse viewer-active am Bereich), weil sie nur fuer Markdown gilt.
  register('icon-toolbar:toggle', async () => {
    getActiveArea()?.iconbar.classList.toggle('user-hidden');
  });
}

function getOrderedTools() {
  return toolOrder
    .map(id => DEFAULT_TOOLS.find(t => t.id === id))
    .filter(Boolean);
}

function render(container) {
  // Knoepfe anderer Module (id-lose Zusaetze) bleiben erhalten
  const extras = [...container.querySelectorAll('[data-extra]')];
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
  for (const e of extras) container.appendChild(e);
}

function reorder(srcId, targetId) {
  const srcIdx = toolOrder.indexOf(srcId);
  const targetIdx = toolOrder.indexOf(targetId);
  if (srcIdx === -1 || targetIdx === -1) return;
  toolOrder.splice(srcIdx, 1);
  toolOrder.splice(targetIdx, 0, srcId);
  setSetting('iconToolbarOrder', [...toolOrder]);
  for (const c of containers) render(c);
}
