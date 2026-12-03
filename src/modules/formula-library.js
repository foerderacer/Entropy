import { register, execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import katex from 'katex';
import { showMessage } from './dialogs.js';

const STORAGE_KEY = 'formulaLibrary';

// --- Pure logic (exported for tests) ---

export function buildLibraryEntry(name, latex, category) {
  return {
    id: Date.now().toString(36) + Math.random().toString(36).slice(2),
    name: name || '',
    latex: latex || '',
    category: category || 'Sonstiges',
    created: new Date().toISOString(),
  };
}

export function mergeLibraries(existing, imported) {
  const ids = new Set((existing || []).map(e => e.id));
  return [...(existing || []), ...(imported || []).filter(e => e.id && !ids.has(e.id))];
}

export function filterLibrary(entries, query) {
  if (!query) return entries;
  const q = query.toLowerCase();
  return entries.filter(e =>
    (e.name || '').toLowerCase().includes(q) ||
    (e.category || '').toLowerCase().includes(q) ||
    (e.latex || '').toLowerCase().includes(q)
  );
}

export function exportLibraryJson(entries) {
  return JSON.stringify(entries, null, 2);
}

// --- Persistence ---

function loadLibrary() {
  return getSetting(STORAGE_KEY) || [];
}

function saveLibrary(entries) {
  setSetting(STORAGE_KEY, entries);
}

// --- DOM ---

export function initFormulaLibrary() {
  register('formula:library-open', () => showLibraryDialog());

  register('formula:library-save', async () => {
    const latex = await execute('editor:get-selection').catch(() => '');
    promptSaveFormula(latex || '');
  });

  register('formula:library-save-latex', (latex) => {
    promptSaveFormula(latex || '');
  });

  register('formula:library-export', () => {
    const entries = loadLibrary();
    const json = exportLibraryJson(entries);
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'formula-library.json';
    a.click();
    URL.revokeObjectURL(url);
  });

  register('formula:library-import', () => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.json,application/json';
    input.addEventListener('change', async () => {
      const file = input.files[0];
      if (!file) return;
      try {
        const text = await file.text();
        const imported = JSON.parse(text);
        if (!Array.isArray(imported)) throw new Error('Kein Array');
        const existing = loadLibrary();
        saveLibrary(mergeLibraries(existing, imported));
        showMessage(`${imported.length} Formeln importiert.`);
      } catch (err) {
        showMessage('Import fehlgeschlagen: ' + err.message);
      }
    });
    input.click();
  });
}

function promptSaveFormula(prefillLatex) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal';

  const h = document.createElement('h3');
  h.textContent = 'Formel in Bibliothek speichern';
  modal.appendChild(h);

  const nameLabel = document.createElement('label');
  nameLabel.textContent = 'Name:';
  nameLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(nameLabel);

  const nameInput = document.createElement('input');
  nameInput.type = 'text';
  nameInput.className = 'formula-input';
  nameInput.placeholder = 'z.B. Quadratische Formel';
  modal.appendChild(nameInput);

  const latexLabel = document.createElement('label');
  latexLabel.textContent = 'LaTeX:';
  latexLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(latexLabel);

  const latexInput = document.createElement('input');
  latexInput.type = 'text';
  latexInput.className = 'formula-input';
  latexInput.value = prefillLatex;
  modal.appendChild(latexInput);

  const catLabel = document.createElement('label');
  catLabel.textContent = 'Kategorie:';
  catLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(catLabel);

  const catInput = document.createElement('input');
  catInput.type = 'text';
  catInput.className = 'formula-input';
  catInput.placeholder = 'z.B. Mathematik';
  modal.appendChild(catInput);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';

  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);

  const saveBtn = document.createElement('button');
  saveBtn.className = 'primary';
  saveBtn.textContent = 'Speichern';
  saveBtn.addEventListener('click', () => {
    const name = nameInput.value.trim();
    const latex = latexInput.value.trim();
    const cat = catInput.value.trim();
    if (!name || !latex) { showMessage('Name und LaTeX sind Pflichtfelder.'); return; }
    const entry = buildLibraryEntry(name, latex, cat);
    const existing = loadLibrary();
    saveLibrary([...existing, entry]);
    overlay.remove();
  });
  actions.appendChild(saveBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);
  nameInput.focus();
}

function showLibraryDialog() {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-large';
  modal.id = 'formula-library';

  const h = document.createElement('h3');
  h.textContent = 'Formel-Bibliothek';
  modal.appendChild(h);

  const searchRow = document.createElement('div');
  searchRow.style.cssText = 'display:flex;gap:8px;margin-bottom:10px;';

  const searchInput = document.createElement('input');
  searchInput.type = 'text';
  searchInput.className = 'formula-input';
  searchInput.placeholder = 'Suchen...';
  searchInput.style.flex = '1';
  searchInput.addEventListener('input', renderTable);
  searchRow.appendChild(searchInput);
  modal.appendChild(searchRow);

  const tableContainer = document.createElement('div');
  tableContainer.style.cssText = 'overflow-y:auto;max-height:320px;border:1px solid var(--border);border-radius:4px;';
  modal.appendChild(tableContainer);

  const footer = document.createElement('div');
  footer.className = 'modal-actions';
  footer.style.marginTop = '10px';

  const importBtn = document.createElement('button');
  importBtn.textContent = 'Importieren';
  importBtn.addEventListener('click', async () => {
    await execute('formula:library-import');
    renderTable();
  });
  footer.appendChild(importBtn);

  const exportBtn = document.createElement('button');
  exportBtn.textContent = 'Exportieren';
  exportBtn.addEventListener('click', () => execute('formula:library-export'));
  footer.appendChild(exportBtn);

  const closeBtn = document.createElement('button');
  closeBtn.textContent = 'Schliessen';
  closeBtn.addEventListener('click', () => overlay.remove());
  footer.appendChild(closeBtn);
  modal.appendChild(footer);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);

  renderTable();

  function renderTable() {
    const query = searchInput.value.trim();
    const entries = filterLibrary(loadLibrary(), query);

    tableContainer.innerHTML = '';
    if (entries.length === 0) {
      const empty = document.createElement('div');
      empty.style.cssText = 'padding:20px;text-align:center;opacity:0.5;font-size:13px;';
      empty.textContent = 'Keine Eintraege.';
      tableContainer.appendChild(empty);
      return;
    }

    const table = document.createElement('table');
    table.style.cssText = 'width:100%;border-collapse:collapse;font-size:13px;';

    const thead = document.createElement('thead');
    thead.innerHTML = '<tr><th style="padding:6px 10px;text-align:left;border-bottom:1px solid var(--border);">Name</th><th style="padding:6px 10px;text-align:left;border-bottom:1px solid var(--border);">Kategorie</th><th style="padding:6px 10px;border-bottom:1px solid var(--border);">Vorschau</th><th style="padding:6px 10px;border-bottom:1px solid var(--border);">Aktionen</th></tr>';
    table.appendChild(thead);

    const tbody = document.createElement('tbody');
    entries.forEach(entry => {
      const tr = buildEntryRow(entry, renderTable);
      tbody.appendChild(tr);
    });
    table.appendChild(tbody);
    tableContainer.appendChild(table);
  }
}

function buildEntryRow(entry, refresh) {
  const tr = document.createElement('tr');
  tr.style.borderBottom = '1px solid var(--border)';

  let editMode = false;

  const nameTd = document.createElement('td');
  nameTd.style.padding = '6px 10px';
  nameTd.textContent = entry.name;
  tr.appendChild(nameTd);

  const catTd = document.createElement('td');
  catTd.style.padding = '6px 10px';
  catTd.textContent = entry.category || '';
  tr.appendChild(catTd);

  const prevTd = document.createElement('td');
  prevTd.style.padding = '6px 10px';
  try {
    prevTd.innerHTML = katex.renderToString(entry.latex, { displayMode: false, throwOnError: false });
  } catch {
    prevTd.textContent = entry.latex;
  }
  tr.appendChild(prevTd);

  const actionTd = document.createElement('td');
  actionTd.style.cssText = 'padding:4px 10px;white-space:nowrap;';

  const insertBtn = document.createElement('button');
  insertBtn.textContent = 'Einfuegen';
  insertBtn.style.marginRight = '4px';
  insertBtn.addEventListener('click', () => {
    execute('editor:insert-at-cursor', `$${entry.latex}$`).catch(() => {});
  });
  actionTd.appendChild(insertBtn);

  const copyBtn = document.createElement('button');
  copyBtn.textContent = 'LaTeX';
  copyBtn.style.marginRight = '4px';
  copyBtn.addEventListener('click', () => {
    navigator.clipboard?.writeText(entry.latex).catch(() => {});
  });
  actionTd.appendChild(copyBtn);

  const editBtn = document.createElement('button');
  editBtn.textContent = 'Bearbeiten';
  editBtn.style.marginRight = '4px';
  editBtn.addEventListener('click', () => {
    if (editMode) return;
    editMode = true;
    const nameInput = document.createElement('input');
    nameInput.type = 'text';
    nameInput.value = entry.name;
    nameInput.style.cssText = 'width:100%;font-size:12px;padding:2px;';
    nameTd.innerHTML = '';
    nameTd.appendChild(nameInput);

    const latexInput = document.createElement('input');
    latexInput.type = 'text';
    latexInput.value = entry.latex;
    latexInput.style.cssText = 'width:100%;font-size:12px;padding:2px;';
    prevTd.innerHTML = '';
    prevTd.appendChild(latexInput);

    const saveEdit = document.createElement('button');
    saveEdit.textContent = 'OK';
    saveEdit.addEventListener('click', () => {
      const entries = loadLibrary();
      const idx = entries.findIndex(e => e.id === entry.id);
      if (idx >= 0) {
        entries[idx].name = nameInput.value.trim() || entry.name;
        entries[idx].latex = latexInput.value.trim() || entry.latex;
        saveLibrary(entries);
      }
      refresh();
    });
    actionTd.insertBefore(saveEdit, editBtn);
    editBtn.style.display = 'none';
  });
  actionTd.appendChild(editBtn);

  const delBtn = document.createElement('button');
  delBtn.textContent = 'Loeschen';
  delBtn.addEventListener('click', () => {
    const entries = loadLibrary().filter(e => e.id !== entry.id);
    saveLibrary(entries);
    refresh();
  });
  actionTd.appendChild(delBtn);

  tr.appendChild(actionTd);
  return tr;
}
