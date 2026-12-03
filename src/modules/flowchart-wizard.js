import { register, execute } from '../command-bus.js';

export function initFlowchartWizard() {
  register('flowchart:wizard', async () => showFlowchartDialog());
}

const NODE_TYPES = [
  { id: 'process', label: 'Prozess', shape: (id, text) => `${id}[${text}]` },
  { id: 'decision', label: 'Entscheidung', shape: (id, text) => `${id}{${text}}` },
  { id: 'start-end', label: 'Start/Ende', shape: (id, text) => `${id}([${text}])` },
  { id: 'io', label: 'Ein-/Ausgabe', shape: (id, text) => `${id}[/${text}/]` },
  { id: 'subroutine', label: 'Unterprogramm', shape: (id, text) => `${id}[[${text}]]` },
];

function showFlowchartDialog() {
  let nodes = [
    { id: 'A', text: 'Start', type: 'start-end' },
    { id: 'B', text: 'Entscheidung?', type: 'decision' },
    { id: 'C', text: 'Aktion', type: 'process' },
    { id: 'D', text: 'Ende', type: 'start-end' },
  ];
  let connections = [
    { from: 'A', to: 'B', label: '' },
    { from: 'B', to: 'C', label: 'Ja' },
    { from: 'B', to: 'D', label: 'Nein' },
    { from: 'C', to: 'D', label: '' },
  ];
  let direction = 'TD';
  let nextId = 'E';

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-wizard';

  modal.innerHTML = `<h3>Flowchart-Assistent</h3>`;

  const body = document.createElement('div');
  body.className = 'wizard-body';

  const leftPanel = document.createElement('div');
  leftPanel.className = 'wizard-left';

  const dirRow = document.createElement('div');
  dirRow.style.cssText = 'margin-bottom:8px;display:flex;align-items:center;gap:8px;font-size:13px;';
  dirRow.innerHTML = '<label>Richtung:</label>';
  const dirSel = document.createElement('select');
  [['TD', 'Oben nach Unten'], ['LR', 'Links nach Rechts'], ['BT', 'Unten nach Oben'], ['RL', 'Rechts nach Links']].forEach(([v, t]) => {
    const o = document.createElement('option');
    o.value = v; o.textContent = t;
    if (v === direction) o.selected = true;
    dirSel.appendChild(o);
  });
  dirSel.addEventListener('change', () => { direction = dirSel.value; updatePreview(); });
  dirRow.appendChild(dirSel);
  leftPanel.appendChild(dirRow);

  const nodeSection = document.createElement('div');
  nodeSection.innerHTML = '<strong style="font-size:13px">Knoten</strong>';
  const nodeList = document.createElement('div');
  nodeList.className = 'wizard-list';
  nodeSection.appendChild(nodeList);

  const addNodeBtn = document.createElement('button');
  addNodeBtn.textContent = '+ Knoten';
  addNodeBtn.className = 'wizard-add-btn';
  addNodeBtn.addEventListener('click', () => {
    nodes.push({ id: nextId, text: 'Neu', type: 'process' });
    nextId = String.fromCharCode(nextId.charCodeAt(0) + 1);
    renderNodes();
    updatePreview();
  });
  nodeSection.appendChild(addNodeBtn);
  leftPanel.appendChild(nodeSection);

  const connSection = document.createElement('div');
  connSection.style.marginTop = '12px';
  connSection.innerHTML = '<strong style="font-size:13px">Verbindungen</strong>';
  const connList = document.createElement('div');
  connList.className = 'wizard-list';
  connSection.appendChild(connList);

  const addConnBtn = document.createElement('button');
  addConnBtn.textContent = '+ Verbindung';
  addConnBtn.className = 'wizard-add-btn';
  addConnBtn.addEventListener('click', () => {
    const ids = nodes.map(n => n.id);
    if (ids.length >= 2) {
      connections.push({ from: ids[0], to: ids[1], label: '' });
      renderConns();
      updatePreview();
    }
  });
  connSection.appendChild(addConnBtn);
  leftPanel.appendChild(connSection);

  const rightPanel = document.createElement('div');
  rightPanel.className = 'wizard-right';
  rightPanel.innerHTML = '<strong style="font-size:13px">Vorschau</strong>';
  const previewDiv = document.createElement('div');
  previewDiv.className = 'wizard-preview';
  rightPanel.appendChild(previewDiv);

  const codeDiv = document.createElement('div');
  codeDiv.className = 'wizard-code';
  rightPanel.appendChild(codeDiv);

  body.appendChild(leftPanel);
  body.appendChild(rightPanel);
  modal.appendChild(body);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);
  const insertBtn = document.createElement('button');
  insertBtn.className = 'primary';
  insertBtn.textContent = 'Einfuegen';
  insertBtn.addEventListener('click', async () => {
    const code = generateCode();
    await execute('editor:insert-at-cursor', '\n```mermaid\n' + code + '\n```\n');
    overlay.remove();
  });
  actions.appendChild(insertBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);

  renderNodes();
  renderConns();
  updatePreview();

  function renderNodes() {
    nodeList.innerHTML = '';
    nodes.forEach((node, i) => {
      const row = document.createElement('div');
      row.className = 'wizard-row';

      const idInput = document.createElement('input');
      idInput.type = 'text';
      idInput.value = node.id;
      idInput.style.width = '40px';
      idInput.addEventListener('change', () => { node.id = idInput.value; updatePreview(); });

      const textInput = document.createElement('input');
      textInput.type = 'text';
      textInput.value = node.text;
      textInput.style.flex = '1';
      textInput.addEventListener('input', () => { node.text = textInput.value; updatePreview(); });

      const typeSel = document.createElement('select');
      NODE_TYPES.forEach(t => {
        const o = document.createElement('option');
        o.value = t.id; o.textContent = t.label;
        if (t.id === node.type) o.selected = true;
        typeSel.appendChild(o);
      });
      typeSel.addEventListener('change', () => { node.type = typeSel.value; updatePreview(); });

      const delBtn = document.createElement('button');
      delBtn.textContent = 'x';
      delBtn.className = 'wizard-del-btn';
      delBtn.addEventListener('click', () => {
        nodes.splice(i, 1);
        connections = connections.filter(c => c.from !== node.id && c.to !== node.id);
        renderNodes();
        renderConns();
        updatePreview();
      });

      row.append(idInput, textInput, typeSel, delBtn);
      nodeList.appendChild(row);
    });
  }

  function renderConns() {
    connList.innerHTML = '';
    connections.forEach((conn, i) => {
      const row = document.createElement('div');
      row.className = 'wizard-row';

      const fromSel = document.createElement('select');
      nodes.forEach(n => {
        const o = document.createElement('option');
        o.value = n.id; o.textContent = n.id + ' - ' + n.text;
        if (n.id === conn.from) o.selected = true;
        fromSel.appendChild(o);
      });
      fromSel.addEventListener('change', () => { conn.from = fromSel.value; updatePreview(); });

      const arrow = document.createElement('span');
      arrow.textContent = ' → ';
      arrow.style.cssText = 'font-size:16px;margin:0 4px;';

      const toSel = document.createElement('select');
      nodes.forEach(n => {
        const o = document.createElement('option');
        o.value = n.id; o.textContent = n.id + ' - ' + n.text;
        if (n.id === conn.to) o.selected = true;
        toSel.appendChild(o);
      });
      toSel.addEventListener('change', () => { conn.to = toSel.value; updatePreview(); });

      const labelInput = document.createElement('input');
      labelInput.type = 'text';
      labelInput.placeholder = 'Beschr.';
      labelInput.value = conn.label;
      labelInput.style.width = '60px';
      labelInput.addEventListener('input', () => { conn.label = labelInput.value; updatePreview(); });

      const delBtn = document.createElement('button');
      delBtn.textContent = 'x';
      delBtn.className = 'wizard-del-btn';
      delBtn.addEventListener('click', () => {
        connections.splice(i, 1);
        renderConns();
        updatePreview();
      });

      row.append(fromSel, arrow, toSel, labelInput, delBtn);
      connList.appendChild(row);
    });
  }

  function generateCode() {
    const lines = [`flowchart ${direction}`];
    for (const node of nodes) {
      const nt = NODE_TYPES.find(t => t.id === node.type) || NODE_TYPES[0];
      lines.push('  ' + nt.shape(node.id, node.text));
    }
    for (const conn of connections) {
      if (conn.label) {
        lines.push(`  ${conn.from} -->|${conn.label}| ${conn.to}`);
      } else {
        lines.push(`  ${conn.from} --> ${conn.to}`);
      }
    }
    return lines.join('\n');
  }

  async function updatePreview() {
    const code = generateCode();
    codeDiv.textContent = code;
    try {
      const mermaid = (await import('mermaid')).default;
      mermaid.initialize({
        startOnLoad: false,
        theme: document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'default',
        securityLevel: 'strict',
      });
      const id = 'fc-preview-' + Math.random().toString(36).slice(2, 6);
      const { svg } = await mermaid.render(id, code);
      previewDiv.innerHTML = svg;
    } catch {
      previewDiv.innerHTML = '<span style="opacity:0.5">Vorschau nicht verfuegbar</span>';
    }
  }
}
