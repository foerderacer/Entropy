import { register, execute } from '../command-bus.js';

export function initTableWizard() {
  register('table:wizard', async () => showTableDialog());
}

function showTableDialog() {
  const MAX = 10;
  let rows = 3, cols = 3;

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';

  const title = document.createElement('h3');
  title.textContent = 'Tabelle einfuegen';
  modal.appendChild(title);

  const sizeLabel = document.createElement('div');
  sizeLabel.className = 'table-wiz-size';
  sizeLabel.textContent = `${cols} x ${rows}`;
  modal.appendChild(sizeLabel);

  const grid = document.createElement('div');
  grid.className = 'table-wiz-grid';

  for (let r = 0; r < MAX; r++) {
    for (let c = 0; c < MAX; c++) {
      const cell = document.createElement('div');
      cell.className = 'table-wiz-cell';
      cell.dataset.r = String(r);
      cell.dataset.c = String(c);
      cell.addEventListener('mouseenter', () => {
        rows = r + 1;
        cols = c + 1;
        sizeLabel.textContent = `${cols} x ${rows}`;
        updateHighlight();
      });
      cell.addEventListener('click', () => {
        insertTable(rows, cols, alignSel.value);
        overlay.remove();
      });
      grid.appendChild(cell);
    }
  }
  modal.appendChild(grid);

  const alignRow = document.createElement('div');
  alignRow.style.cssText = 'margin-top:12px;display:flex;align-items:center;gap:8px;';
  const alignLabel = document.createElement('label');
  alignLabel.textContent = 'Ausrichtung:';
  alignLabel.style.fontSize = '13px';
  const alignSel = document.createElement('select');
  [['left', 'Links'], ['center', 'Mitte'], ['right', 'Rechts']].forEach(([v, t]) => {
    const o = document.createElement('option');
    o.value = v;
    o.textContent = t;
    alignSel.appendChild(o);
  });
  alignRow.appendChild(alignLabel);
  alignRow.appendChild(alignSel);
  modal.appendChild(alignRow);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);

  function updateHighlight() {
    grid.querySelectorAll('.table-wiz-cell').forEach(cell => {
      const cr = parseInt(cell.dataset.r);
      const cc = parseInt(cell.dataset.c);
      cell.classList.toggle('active', cr < rows && cc < cols);
    });
  }
  updateHighlight();
}

async function insertTable(numRows, numCols, align) {
  const sep = align === 'center' ? ':---:' : align === 'right' ? '---:' : '---';
  const header = '| ' + Array.from({ length: numCols }, (_, i) => `Spalte ${i + 1}`).join(' | ') + ' |';
  const divider = '| ' + Array.from({ length: numCols }, () => sep).join(' | ') + ' |';
  const dataRows = Array.from({ length: numRows - 1 }, () =>
    '| ' + Array.from({ length: numCols }, () => '   ').join(' | ') + ' |'
  );
  const table = '\n\n' + [header, divider, ...dataRows].join('\n') + '\n';
  await execute('editor:insert-at-cursor', table);
}
