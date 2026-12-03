import { register, execute } from '../command-bus.js';

export function initFootnoteTool() {
  register('footnote:insert', async () => showFootnoteDialog());
  register('footnote:manage', async () => showManageDialog());
}

async function getNextFootnoteNumber() {
  const content = await execute('editor:get-content');
  const matches = content.match(/\[\^(\d+)\]/g) || [];
  const nums = matches.map(m => parseInt(m.match(/\d+/)[0], 10));
  return nums.length > 0 ? Math.max(...nums) + 1 : 1;
}

function showFootnoteDialog() {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';
  modal.innerHTML = '<h3>Fussnote / Quelle einfuegen</h3>';

  const form = document.createElement('div');
  form.className = 'footnote-form';

  const fields = [
    { id: 'fn-author', label: 'Autor', placeholder: 'Max Mustermann' },
    { id: 'fn-title', label: 'Titel', placeholder: 'Titel des Werks' },
    { id: 'fn-year', label: 'Jahr', placeholder: '2024' },
    { id: 'fn-url', label: 'URL', placeholder: 'https://...' },
    { id: 'fn-note', label: 'Anmerkung', placeholder: 'Zusaetzliche Notizen' },
  ];

  fields.forEach(f => {
    const row = document.createElement('div');
    row.className = 'settings-row';
    const label = document.createElement('label');
    label.textContent = f.label;
    label.setAttribute('for', f.id);
    const input = document.createElement('input');
    input.type = 'text';
    input.id = f.id;
    input.placeholder = f.placeholder;
    row.appendChild(label);
    row.appendChild(input);
    form.appendChild(row);
  });

  modal.appendChild(form);

  const preview = document.createElement('div');
  preview.className = 'footnote-preview';
  preview.innerHTML = '<em>Vorschau erscheint hier</em>';
  modal.appendChild(preview);

  function updatePreview() {
    const text = buildFootnoteText();
    preview.textContent = text || 'Vorschau erscheint hier';
  }

  form.querySelectorAll('input').forEach(inp => inp.addEventListener('input', updatePreview));

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);

  const manageBtn = document.createElement('button');
  manageBtn.textContent = 'Verwalten...';
  manageBtn.addEventListener('click', () => {
    overlay.remove();
    showManageDialog();
  });
  actions.appendChild(manageBtn);

  const insertBtn = document.createElement('button');
  insertBtn.className = 'primary';
  insertBtn.textContent = 'Einfuegen';
  insertBtn.addEventListener('click', async () => {
    const text = buildFootnoteText();
    if (!text) return;
    const num = await getNextFootnoteNumber();
    const ref = `[^${num}]`;
    const def = `${ref}: ${text}`;
    await execute('editor:insert-at-cursor', ref);
    const content = await execute('editor:get-content');
    const newContent = content.trimEnd() + '\n\n' + def + '\n';
    await execute('editor:set-content', newContent);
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

  function buildFootnoteText() {
    const author = document.getElementById('fn-author')?.value.trim();
    const title = document.getElementById('fn-title')?.value.trim();
    const year = document.getElementById('fn-year')?.value.trim();
    const url = document.getElementById('fn-url')?.value.trim();
    const note = document.getElementById('fn-note')?.value.trim();

    const parts = [];
    if (author) parts.push(author);
    if (title) parts.push(`*${title}*`);
    if (year) parts.push(`(${year})`);
    if (url) parts.push(`[Link](${url})`);
    if (note) parts.push(note);

    return parts.join(', ');
  }
}

async function showManageDialog() {
  const content = await execute('editor:get-content');
  const footnotes = [];
  const defRegex = /^\[\^(\d+)\]:\s*(.+)$/gm;
  let match;
  while ((match = defRegex.exec(content)) !== null) {
    footnotes.push({ num: parseInt(match[1], 10), text: match[2], full: match[0] });
  }

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';
  modal.innerHTML = '<h3>Fussnoten verwalten</h3>';

  if (footnotes.length === 0) {
    const empty = document.createElement('p');
    empty.textContent = 'Keine Fussnoten im Dokument.';
    empty.style.cssText = 'font-size:13px;opacity:0.6;';
    modal.appendChild(empty);
  } else {
    const list = document.createElement('div');
    list.className = 'footnote-list';
    footnotes.forEach(fn => {
      const row = document.createElement('div');
      row.className = 'footnote-list-item';
      row.innerHTML = `<strong>[^${fn.num}]</strong> <span>${fn.text}</span>`;
      const jumpBtn = document.createElement('button');
      jumpBtn.textContent = 'Springen';
      jumpBtn.style.cssText = 'font-size:11px;padding:2px 6px;margin-left:auto;';
      jumpBtn.addEventListener('click', async () => {
        const lines = content.split('\n');
        const lineIdx = lines.findIndex(l => l.includes(fn.full));
        if (lineIdx >= 0) {
          await execute('editor:goto-line', lineIdx);
          overlay.remove();
        }
      });
      row.appendChild(jumpBtn);
      list.appendChild(row);
    });
    modal.appendChild(list);
  }

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const closeBtn = document.createElement('button');
  closeBtn.textContent = 'Schliessen';
  closeBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(closeBtn);
  const addBtn = document.createElement('button');
  addBtn.className = 'primary';
  addBtn.textContent = 'Neue Fussnote';
  addBtn.addEventListener('click', () => {
    overlay.remove();
    showFootnoteDialog();
  });
  actions.appendChild(addBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);
}
