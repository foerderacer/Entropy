import { register, execute } from '../command-bus.js';
import { showMessage } from './dialogs.js';

// ─── Reine Hilfsfunktionen (testbar) ────────────────────────────────────────

export function colLetterToIndex(col) {
  const upper = col.toUpperCase();
  let result = 0;
  for (let i = 0; i < upper.length; i++) {
    result = result * 26 + (upper.charCodeAt(i) - 64);
  }
  return result - 1;
}

export function colIndexToLetter(idx) {
  let s = '';
  let n = idx + 1;
  while (n > 0) {
    const rem = (n - 1) % 26;
    s = String.fromCharCode(65 + rem) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

export function parseRangeString(range) {
  const m = range.trim().toUpperCase().match(/^([A-Z]+)(\d+):([A-Z]+)(\d+)$/);
  if (!m) return null;
  return {
    startCol: colLetterToIndex(m[1]),
    startRow: parseInt(m[2]) - 1,
    endCol: colLetterToIndex(m[3]),
    endRow: parseInt(m[4]) - 1,
  };
}

export function sliceSheetData(sheet, rangeParsed) {
  const { startCol, startRow, endCol, endRow } = rangeParsed;
  const rows = [];
  for (let r = startRow; r <= endRow; r++) {
    const row = [];
    for (let c = startCol; c <= endCol; c++) {
      const addr = colIndexToLetter(c) + (r + 1);
      const cell = sheet[addr];
      row.push(cell ? String(cell.v ?? '') : '');
    }
    rows.push(row);
  }
  return rows;
}

/**
 * Tatsaechlich belegter Bereich eines Blatts. `!ref` ist dafuer unbrauchbar:
 * LibreOffice meldet z. B. A1:T1048576, wenn Formatierungen bis ganz nach unten reichen.
 */
export function usedRange(sheet) {
  let startRow = Infinity, startCol = Infinity, endRow = -1, endCol = -1;
  for (const addr of Object.keys(sheet)) {
    if (addr[0] === '!') continue;
    const cell = sheet[addr];
    if (!cell || cell.v === undefined || cell.v === null || cell.v === '') continue;
    const m = /^([A-Z]+)(\d+)$/.exec(addr);
    if (!m) continue;
    const r = parseInt(m[2]) - 1;
    const c = colLetterToIndex(m[1]);
    if (r < startRow) startRow = r;
    if (r > endRow) endRow = r;
    if (c < startCol) startCol = c;
    if (c > endCol) endCol = c;
  }
  if (endRow < 0) return null;
  return { startCol, startRow, endCol, endRow };
}

export function rangeToString(range) {
  return colIndexToLetter(range.startCol) + (range.startRow + 1) + ':' + colIndexToLetter(range.endCol) + (range.endRow + 1);
}

export function rangeCellCount(range) {
  return (range.endRow - range.startRow + 1) * (range.endCol - range.startCol + 1);
}

// Grenzen gegen Haenger bei sehr grossen Blaettern
export const PREVIEW_MAX_ROWS = 200;
export const PREVIEW_MAX_COLS = 50;
export const IMPORT_MAX_CELLS = 50000;

export function generateMarkdownTable(rows) {
  if (!rows || rows.length === 0) return '';
  const header = rows[0];
  const colCount = header.length;
  const headerLine = '| ' + header.join(' | ') + ' |';
  const divider = '| ' + Array(colCount).fill('---').join(' | ') + ' |';
  const dataLines = rows.slice(1).map(row => {
    const padded = Array(colCount).fill('').map((_, i) => row[i] ?? '');
    return '| ' + padded.join(' | ') + ' |';
  });
  return '\n' + [headerLine, divider, ...dataLines].join('\n') + '\n';
}

export async function hashRows(rows) {
  const text = JSON.stringify(rows);
  const buf = new TextEncoder().encode(text);
  const digest = await (globalThis.crypto?.subtle ?? crypto.subtle).digest('SHA-256', buf);
  return Array.from(new Uint8Array(digest)).map(b => b.toString(16).padStart(2, '0')).join('');
}

export function generateUuid() {
  if (globalThis.crypto?.randomUUID) return globalThis.crypto.randomUUID();
  return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, c => {
    const r = Math.random() * 16 | 0;
    return (c === 'x' ? r : (r & 0x3 | 0x8)).toString(16);
  });
}

// ─── Sidecar-Hilfsfunktionen ─────────────────────────────────────────────────

function sidecarPath(mdPath) {
  const parts = mdPath.split('/');
  const filename = parts.pop();
  const dir = parts.join('/');
  return (dir ? dir + '/' : '') + '.' + filename + '.entropy.json';
}

async function readSidecar(mdPath) {
  if (window.__TAURI_INTERNALS__) {
    try {
      const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      const text = await readTextFile(sidecarPath(mdPath));
      return JSON.parse(text);
    } catch {
      return null;
    }
  }
  try {
    const raw = localStorage.getItem('entropy-sidecar:' + mdPath);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

async function writeSidecar(mdPath, data) {
  const json = JSON.stringify(data, null, 2);
  if (window.__TAURI_INTERNALS__) {
    const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    await writeTextFile(sidecarPath(mdPath), json);
  } else {
    localStorage.setItem('entropy-sidecar:' + mdPath, json);
  }
}

async function readExcelFile(filePath) {
  const mod = await import('xlsx');
  const XLSX = mod.read ? mod : mod.default;
  if (window.__TAURI_INTERNALS__) {
    // Tauri 2: readFile (readBinaryFile gab es nur in Tauri 1)
    const { readFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const data = await readFile(filePath);
    return XLSX.read(data, { type: 'array' });
  }
  throw new Error('readExcelFile: kein Tauri-Kontext und kein ArrayBuffer uebergeben');
}

async function readExcelBuffer(arrayBuffer) {
  const XLSX = (await import('xlsx')).default ?? (await import('xlsx'));
  return XLSX.read(new Uint8Array(arrayBuffer), { type: 'array' });
}

// ─── Update-Button im Toolbar ─────────────────────────────────────────────────

let updateBtnEl = null;
let currentMdPath = null;

function showUpdateButton(mdPath) {
  currentMdPath = mdPath;
  if (updateBtnEl) return;
  const toolbar = document.getElementById('toolbar');
  if (!toolbar) return;
  updateBtnEl = document.createElement('button');
  updateBtnEl.id = 'excel-update-btn';
  updateBtnEl.textContent = 'Excel aktualisieren';
  updateBtnEl.title = 'Excel-Quellen auf Aenderungen pruefen';
  updateBtnEl.style.cssText = 'margin-left:auto;background:var(--accent,#0066cc);color:#fff;border:none;padding:2px 10px;border-radius:3px;cursor:pointer;font-size:13px;';
  updateBtnEl.addEventListener('click', () => execute('excel:check-updates').catch(() => {}));
  toolbar.appendChild(updateBtnEl);
}

function hideUpdateButton() {
  if (updateBtnEl) {
    updateBtnEl.remove();
    updateBtnEl = null;
  }
}

// ─── Hauptmodul-Export ────────────────────────────────────────────────────────

export function initExcelWizard() {
  register('excel:import', async () => showImportDialog({}));
  register('excel:import-file', async (filePath) => showImportDialog({ filePath }));
  register('excel:check-updates', async () => {
    if (currentMdPath) await checkAndUpdateAll(currentMdPath);
  });
}

export async function onFileOpened(mdPath) {
  if (!mdPath) { hideUpdateButton(); return; }
  currentMdPath = mdPath;
  const sidecar = await readSidecar(mdPath);
  if (sidecar && sidecar.excelImports && sidecar.excelImports.some(i => i.autoUpdate)) {
    showUpdateButton(mdPath);
  } else {
    hideUpdateButton();
  }
}

// ─── Import-Dialog ────────────────────────────────────────────────────────────

function showImportDialog({ filePath } = {}) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  overlay.id = 'excel-wizard';

  const modal = document.createElement('div');
  modal.className = 'modal modal-large';

  const title = document.createElement('h3');
  title.textContent = 'Excel-Import';
  modal.appendChild(title);

  // Datei-Auswahl
  const fileSection = document.createElement('div');
  fileSection.style.cssText = 'margin-bottom:12px;';

  const fileLabel = document.createElement('label');
  fileLabel.textContent = 'Excel-Datei:';
  fileLabel.style.cssText = 'display:block;font-size:13px;margin-bottom:4px;font-weight:600;';
  fileSection.appendChild(fileLabel);

  const dropZone = document.createElement('div');
  dropZone.className = 'excel-drop-zone';
  dropZone.textContent = 'Datei hier ablegen oder auswaehlen';
  dropZone.style.cssText = 'border:2px dashed var(--border,#ccc);padding:12px;text-align:center;border-radius:4px;cursor:pointer;font-size:13px;color:var(--muted,#888);margin-bottom:6px;';

  const fileInput = document.createElement('input');
  fileInput.type = 'file';
  fileInput.accept = '.xlsx,.xls';
  fileInput.style.display = 'none';

  dropZone.addEventListener('click', () => fileInput.click());
  dropZone.addEventListener('dragover', (e) => { e.preventDefault(); dropZone.style.borderColor = 'var(--accent,#0066cc)'; });
  dropZone.addEventListener('dragleave', () => { dropZone.style.borderColor = 'var(--border,#ccc)'; });
  dropZone.addEventListener('drop', async (e) => {
    e.preventDefault();
    dropZone.style.borderColor = 'var(--border,#ccc)';
    const f = e.dataTransfer.files[0];
    if (f) await loadFileIntoWizard(f);
  });

  fileSection.appendChild(dropZone);
  fileSection.appendChild(fileInput);

  const filePathDisplay = document.createElement('div');
  filePathDisplay.style.cssText = 'font-size:12px;color:var(--muted,#888);margin-top:4px;min-height:16px;';
  fileSection.appendChild(filePathDisplay);
  modal.appendChild(fileSection);

  // Sheet-Dropdown
  const sheetRow = document.createElement('div');
  sheetRow.style.cssText = 'display:flex;gap:12px;margin-bottom:12px;align-items:flex-end;';

  const sheetGroup = document.createElement('div');
  sheetGroup.style.flex = '0 0 200px';
  const sheetLabel = document.createElement('label');
  sheetLabel.textContent = 'Tabellenblatt:';
  sheetLabel.style.cssText = 'display:block;font-size:13px;margin-bottom:4px;font-weight:600;';
  const sheetSel = document.createElement('select');
  sheetSel.style.cssText = 'width:100%;padding:4px;font-size:13px;';
  const sheetPlaceholder = document.createElement('option');
  sheetPlaceholder.textContent = '(erst Datei laden)';
  sheetPlaceholder.disabled = true;
  sheetPlaceholder.selected = true;
  sheetSel.appendChild(sheetPlaceholder);
  sheetGroup.appendChild(sheetLabel);
  sheetGroup.appendChild(sheetSel);
  sheetRow.appendChild(sheetGroup);

  // Bereich-Textfeld
  const rangeGroup = document.createElement('div');
  rangeGroup.style.flex = '0 0 120px';
  const rangeLabel = document.createElement('label');
  rangeLabel.textContent = 'Bereich (z.B. A1:D10):';
  rangeLabel.style.cssText = 'display:block;font-size:13px;margin-bottom:4px;font-weight:600;';
  const rangeInput = document.createElement('input');
  rangeInput.type = 'text';
  rangeInput.placeholder = 'A1:D10';
  rangeInput.style.cssText = 'width:100%;padding:4px;font-size:13px;box-sizing:border-box;';
  rangeGroup.appendChild(rangeLabel);
  rangeGroup.appendChild(rangeInput);
  sheetRow.appendChild(rangeGroup);

  modal.appendChild(sheetRow);

  // Klickbare Vorschau-Tabelle
  const previewTableContainer = document.createElement('div');
  previewTableContainer.style.cssText = 'overflow:auto;max-height:180px;border:1px solid var(--border,#ccc);border-radius:4px;margin-bottom:12px;';
  const previewTable = document.createElement('table');
  previewTable.style.cssText = 'border-collapse:collapse;font-size:12px;';
  previewTableContainer.appendChild(previewTable);

  const previewHint = document.createElement('div');
  previewHint.textContent = 'Klick auf Start- und Endzelle waehlt den Bereich.';
  previewHint.style.cssText = 'font-size:11px;color:var(--muted,#888);margin-bottom:4px;';
  modal.appendChild(previewHint);
  modal.appendChild(previewTableContainer);

  // Markdown-Vorschau
  const mdPreviewLabel = document.createElement('div');
  mdPreviewLabel.textContent = 'Erzeugte Markdown-Tabelle:';
  mdPreviewLabel.style.cssText = 'font-size:13px;font-weight:600;margin-bottom:4px;';
  modal.appendChild(mdPreviewLabel);

  const mdPreview = document.createElement('pre');
  mdPreview.style.cssText = 'background:var(--bg-secondary,#f5f5f5);padding:8px;border-radius:4px;font-size:12px;overflow:auto;max-height:120px;margin-bottom:12px;white-space:pre-wrap;';
  mdPreview.textContent = '(noch keine Datei geladen)';
  modal.appendChild(mdPreview);

  // Auto-Update Checkbox
  const autoRow = document.createElement('div');
  autoRow.style.cssText = 'display:flex;align-items:center;gap:8px;margin-bottom:16px;';
  const autoCheck = document.createElement('input');
  autoCheck.type = 'checkbox';
  autoCheck.id = 'excel-auto-update';
  const autoLabel = document.createElement('label');
  autoLabel.htmlFor = 'excel-auto-update';
  autoLabel.textContent = 'Auto-Update aktivieren';
  autoLabel.style.fontSize = '13px';
  autoRow.appendChild(autoCheck);
  autoRow.appendChild(autoLabel);
  modal.appendChild(autoRow);

  // Aktionen
  const actions = document.createElement('div');
  actions.className = 'modal-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  const insertBtn = document.createElement('button');
  insertBtn.textContent = 'Einfuegen';
  insertBtn.className = 'btn-primary';
  insertBtn.disabled = true;
  actions.appendChild(cancelBtn);
  actions.appendChild(insertBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);

  // Zustand
  let workbook = null;
  let sheetData = null;
  let clickedCells = [];
  let loadedFilePath = filePath || null;

  function updateMdPreview() {
    const rangeStr = rangeInput.value.trim();
    const parsed = parseRangeString(rangeStr);
    const sheet = workbook ? workbook.Sheets[sheetSel.value] : null;
    if (!parsed || !sheet) {
      mdPreview.textContent = rangeStr ? '(Bereich ungueltig)' : '(Bereich eingeben)';
      insertBtn.disabled = true;
      return;
    }
    const cells = rangeCellCount(parsed);
    if (cells > IMPORT_MAX_CELLS) {
      mdPreview.textContent = `(Bereich zu gross: ${cells.toLocaleString('de-DE')} Zellen, hoechstens ${IMPORT_MAX_CELLS.toLocaleString('de-DE')})`;
      insertBtn.disabled = true;
      return;
    }
    const rows = sliceSheetData(sheet, parsed);
    if (rows.length === 0) {
      mdPreview.textContent = '(leerer Bereich)';
      insertBtn.disabled = true;
      return;
    }
    const md = generateMarkdownTable(rows).trim().split('\n');
    mdPreview.textContent = md.length > 60 ? md.slice(0, 60).join('\n') + `\n… (${md.length - 60} weitere Zeilen)` : md.join('\n');
    insertBtn.disabled = false;
  }

  function renderCellTable(sheet) {
    previewTable.innerHTML = '';
    previewHint.textContent = 'Klick auf Start- und Endzelle waehlt den Bereich.';
    if (!sheet) return;
    const used = usedRange(sheet);
    if (!used) return;
    // Vorschau begrenzen; der Bereich selbst kann groesser sein
    const shown = {
      ...used,
      endRow: Math.min(used.endRow, used.startRow + PREVIEW_MAX_ROWS - 1),
      endCol: Math.min(used.endCol, used.startCol + PREVIEW_MAX_COLS - 1),
    };
    if (shown.endRow < used.endRow || shown.endCol < used.endCol) {
      previewHint.textContent += ` Vorschau gekuerzt auf ${PREVIEW_MAX_ROWS} Zeilen und ${PREVIEW_MAX_COLS} Spalten.`;
    }
    sheetData = sliceSheetData(sheet, shown);
    const totalCols = shown.endCol - shown.startCol + 1;
    const frag = document.createDocumentFragment();
    for (let r = 0; r < sheetData.length; r++) {
      const tr = document.createElement('tr');
      for (let c = 0; c < totalCols; c++) {
        const td = document.createElement('td');
        td.textContent = sheetData[r][c] ?? '';
        td.style.cssText = 'border:1px solid var(--border,#ddd);padding:2px 6px;cursor:pointer;font-size:12px;white-space:nowrap;';
        td.dataset.r = String(r + shown.startRow);
        td.dataset.c = String(c + shown.startCol);
        tr.appendChild(td);
      }
      frag.appendChild(tr);
    }
    previewTable.appendChild(frag);
  }

  previewTable.addEventListener('click', (e) => {
    const td = e.target.closest('td');
    if (td) onCellClick(td);
  });

  /** Vorbelegung des Bereichs: tatsaechlich belegte Zellen statt `!ref`. */
  function defaultRange(sheet) {
    const used = usedRange(sheet);
    return used ? rangeToString(used) : '';
  }

  function onCellClick(td) {
    const r = parseInt(td.dataset.r);
    const c = parseInt(td.dataset.c);
    clickedCells.push({ r, c });
    if (clickedCells.length >= 2) {
      const r1 = Math.min(clickedCells[0].r, clickedCells[1].r);
      const r2 = Math.max(clickedCells[0].r, clickedCells[1].r);
      const c1 = Math.min(clickedCells[0].c, clickedCells[1].c);
      const c2 = Math.max(clickedCells[0].c, clickedCells[1].c);
      rangeInput.value = colIndexToLetter(c1) + (r1 + 1) + ':' + colIndexToLetter(c2) + (r2 + 1);
      clickedCells = [];
      updateMdPreview();
      highlightRange();
    } else {
      clearHighlight();
      td.style.background = 'var(--accent-light,#cce0ff)';
    }
  }

  function highlightRange() {
    const rangeStr = rangeInput.value.trim();
    const parsed = parseRangeString(rangeStr);
    previewTable.querySelectorAll('td').forEach(td => {
      const r = parseInt(td.dataset.r);
      const c = parseInt(td.dataset.c);
      if (parsed && r >= parsed.startRow && r <= parsed.endRow && c >= parsed.startCol && c <= parsed.endCol) {
        td.style.background = 'var(--accent-light,#cce0ff)';
      } else {
        td.style.background = '';
      }
    });
  }

  function clearHighlight() {
    previewTable.querySelectorAll('td').forEach(td => { td.style.background = ''; });
  }

  async function loadFileIntoWizard(fileObj) {
    try {
      const buf = await fileObj.arrayBuffer();
      const XLSX = (await import('xlsx')).default ?? (await import('xlsx'));
      workbook = XLSX.read(new Uint8Array(buf), { type: 'array' });
      loadedFilePath = fileObj.name;
      dropZone.textContent = fileObj.name;
      filePathDisplay.textContent = fileObj.name;

      sheetSel.innerHTML = '';
      workbook.SheetNames.forEach((name, i) => {
        const opt = document.createElement('option');
        opt.value = name;
        opt.textContent = name;
        if (i === 0) opt.selected = true;
        sheetSel.appendChild(opt);
      });

      const firstSheet = workbook.Sheets[workbook.SheetNames[0]];
      renderCellTable(firstSheet);
      rangeInput.value = defaultRange(firstSheet);
      updateMdPreview();
    } catch (err) {
      filePathDisplay.textContent = 'Fehler: ' + err.message;
    }
  }

  fileInput.addEventListener('change', async () => {
    if (fileInput.files[0]) await loadFileIntoWizard(fileInput.files[0]);
  });

  sheetSel.addEventListener('change', () => {
    if (!workbook) return;
    const sheet = workbook.Sheets[sheetSel.value];
    clickedCells = [];
    renderCellTable(sheet);
    rangeInput.value = defaultRange(sheet);
    updateMdPreview();
  });

  rangeInput.addEventListener('input', () => {
    updateMdPreview();
    highlightRange();
  });

  insertBtn.addEventListener('click', async () => {
    const rangeStr = rangeInput.value.trim();
    const parsed = parseRangeString(rangeStr);
    const sheetName = sheetSel.value;
    const sheet = workbook ? workbook.Sheets[sheetName] : null;
    if (!parsed || !sheet) return;

    const rows = sliceSheetData(sheet, parsed);
    const md = generateMarkdownTable(rows);

    await execute('editor:insert-at-cursor', md);

    if (autoCheck.checked && loadedFilePath) {
      const mdPath = await getCurrentMdPath();
      if (mdPath) {
        const hash = await hashRows(rows);
        const contentBefore = await execute('editor:get-content').catch(() => '');
        const linesBeforeInsert = contentBefore.split('\n').length;

        const sidecar = (await readSidecar(mdPath)) || { excelImports: [] };
        const entry = {
          id: generateUuid(),
          source: loadedFilePath,
          sheet: sheetName,
          range: rangeStr,
          hash,
          autoUpdate: true,
          insertLine: linesBeforeInsert,
          insertLength: md.split('\n').length,
        };
        sidecar.excelImports.push(entry);
        await writeSidecar(mdPath, sidecar);
        showUpdateButton(mdPath);
      }
    }

    overlay.remove();
  });

  // Wenn Dateipfad bereits bekannt (via drag-drop)
  if (loadedFilePath && window.__TAURI_INTERNALS__) {
    (async () => {
      try {
        const wb = await readExcelFile(loadedFilePath);
        workbook = wb;
        dropZone.textContent = loadedFilePath.split('/').pop();
        filePathDisplay.textContent = loadedFilePath;
        sheetSel.innerHTML = '';
        wb.SheetNames.forEach((name, i) => {
          const opt = document.createElement('option');
          opt.value = name;
          opt.textContent = name;
          if (i === 0) opt.selected = true;
          sheetSel.appendChild(opt);
        });
        const firstSheet = wb.Sheets[wb.SheetNames[0]];
        renderCellTable(firstSheet);
        rangeInput.value = defaultRange(firstSheet);
        updateMdPreview();
      } catch (err) {
        filePathDisplay.textContent = 'Fehler beim Laden: ' + err.message;
      }
    })();
  }
}

async function getCurrentMdPath() {
  try {
    const tabs = await execute('tabs:get-active').catch(() => null);
    return tabs?.meta?.path || tabs?.path || null;
  } catch {
    return null;
  }
}

// ─── Auto-Update ──────────────────────────────────────────────────────────────

async function checkAndUpdateAll(mdPath) {
  const sidecar = await readSidecar(mdPath);
  if (!sidecar || !sidecar.excelImports || sidecar.excelImports.length === 0) return;

  const autoImports = sidecar.excelImports.filter(i => i.autoUpdate);
  if (autoImports.length === 0) return;

  const changed = [];
  for (const entry of autoImports) {
    try {
      const wb = await readExcelFile(entry.source);
      const sheet = wb.Sheets[entry.sheet];
      if (!sheet) continue;
      const parsed = parseRangeString(entry.range);
      if (!parsed) continue;
      const rows = sliceSheetData(sheet, parsed);
      const newHash = await hashRows(rows);
      if (newHash !== entry.hash) {
        changed.push({ entry, rows, newHash });
      }
    } catch {
      // Datei nicht mehr erreichbar — uebergehen
    }
  }

  if (changed.length === 0) {
    showMessage('Alle Excel-Quellen sind aktuell.');
    return;
  }

  showUpdateDialog(mdPath, changed, sidecar);
}

function showUpdateDialog(mdPath, changed, sidecar) {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';

  const modal = document.createElement('div');
  modal.className = 'modal modal-medium';

  const title = document.createElement('h3');
  title.textContent = 'Excel-Quellen aktualisieren';
  modal.appendChild(title);

  const intro = document.createElement('p');
  intro.textContent = `${changed.length} Quelle(n) haben sich geaendert:`;
  intro.style.fontSize = '13px';
  modal.appendChild(intro);

  const checks = changed.map(({ entry }) => {
    const row = document.createElement('div');
    row.style.cssText = 'display:flex;align-items:center;gap:8px;margin:6px 0;';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    cb.checked = true;
    cb.id = 'upd-' + entry.id;
    const lbl = document.createElement('label');
    lbl.htmlFor = 'upd-' + entry.id;
    lbl.textContent = `${entry.source.split('/').pop()} — ${entry.sheet}!${entry.range}`;
    lbl.style.fontSize = '13px';
    row.appendChild(cb);
    row.appendChild(lbl);
    modal.appendChild(row);
    return { cb, entry, rows: changed.find(c => c.entry === entry).rows, newHash: changed.find(c => c.entry === entry).newHash };
  });

  const actions = document.createElement('div');
  actions.className = 'modal-actions';

  const skipBtn = document.createElement('button');
  skipBtn.textContent = 'Alle ueberspringen';
  skipBtn.addEventListener('click', () => overlay.remove());

  const updateBtn = document.createElement('button');
  updateBtn.textContent = 'Aktualisieren';
  updateBtn.className = 'btn-primary';
  updateBtn.addEventListener('click', async () => {
    overlay.remove();
    for (const { cb, entry, rows, newHash } of checks) {
      if (!cb.checked) continue;
      await applyUpdate(mdPath, entry, rows, newHash, sidecar);
    }
    await writeSidecar(mdPath, sidecar);
  });

  actions.appendChild(skipBtn);
  actions.appendChild(updateBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.body.appendChild(overlay);
}

async function applyUpdate(mdPath, entry, newRows, newHash, sidecar) {
  const content = await execute('editor:get-content');
  const lines = content.split('\n');
  const start = entry.insertLine - 1;
  const end = start + entry.insertLength;
  const newMd = generateMarkdownTable(newRows);
  const newLines = newMd.split('\n');
  const updated = [...lines.slice(0, start), ...newLines, ...lines.slice(end)];
  await execute('editor:set-content', updated.join('\n'));

  const idx = sidecar.excelImports.findIndex(i => i.id === entry.id);
  if (idx >= 0) {
    sidecar.excelImports[idx].hash = newHash;
    sidecar.excelImports[idx].insertLength = newLines.length;
  }
}

// Exportiere fuer Tests
export { sidecarPath };
