import { register, execute } from '../command-bus.js';

export function initGanttWizard() {
  register('gantt:wizard', async () => showGanttDialog());
}

function showGanttDialog() {
  let ganttTitle = 'Projektplan';
  let dateFormat = 'YYYY-MM-DD';
  let sections = [
    {
      name: 'Phase 1',
      tasks: [
        { name: 'Design', status: 'done', start: '2024-01-01', duration: '5d' },
        { name: 'Implementierung', status: 'active', start: 'after Design', duration: '10d' },
        { name: 'Test', status: '', start: 'after Implementierung', duration: '3d' },
      ],
    },
  ];

  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-wizard';
  modal.innerHTML = '<h3>Gantt-Diagramm</h3>';

  const body = document.createElement('div');
  body.className = 'wizard-body';

  const leftPanel = document.createElement('div');
  leftPanel.className = 'wizard-left';

  const titleRow = document.createElement('div');
  titleRow.className = 'wizard-row';
  const titleInput = document.createElement('input');
  titleInput.type = 'text';
  titleInput.value = ganttTitle;
  titleInput.style.flex = '1';
  titleInput.placeholder = 'Titel';
  titleInput.addEventListener('input', () => { ganttTitle = titleInput.value; updatePreview(); });
  titleRow.innerHTML = '<label style="font-size:13px;margin-right:8px;">Titel:</label>';
  titleRow.appendChild(titleInput);
  leftPanel.appendChild(titleRow);

  const fmtRow = document.createElement('div');
  fmtRow.className = 'wizard-row';
  fmtRow.style.marginTop = '4px';
  const fmtSel = document.createElement('select');
  [['YYYY-MM-DD', 'YYYY-MM-DD'], ['DD.MM.YYYY', 'DD.MM.YYYY'], ['MM/DD/YYYY', 'MM/DD/YYYY']].forEach(([v, t]) => {
    const o = document.createElement('option');
    o.value = v; o.textContent = t;
    if (v === dateFormat) o.selected = true;
    fmtSel.appendChild(o);
  });
  fmtSel.addEventListener('change', () => { dateFormat = fmtSel.value; updatePreview(); });
  fmtRow.innerHTML = '<label style="font-size:13px;margin-right:8px;">Format:</label>';
  fmtRow.appendChild(fmtSel);
  leftPanel.appendChild(fmtRow);

  const sectionsDiv = document.createElement('div');
  sectionsDiv.style.marginTop = '12px';
  leftPanel.appendChild(sectionsDiv);

  const addSectionBtn = document.createElement('button');
  addSectionBtn.textContent = '+ Abschnitt';
  addSectionBtn.className = 'wizard-add-btn';
  addSectionBtn.style.marginTop = '8px';
  addSectionBtn.addEventListener('click', () => {
    sections.push({ name: 'Neuer Abschnitt', tasks: [{ name: 'Aufgabe', status: '', start: '2024-01-01', duration: '5d' }] });
    renderSections();
    updatePreview();
  });
  leftPanel.appendChild(addSectionBtn);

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

  renderSections();
  updatePreview();

  function renderSections() {
    sectionsDiv.innerHTML = '';
    sections.forEach((section, si) => {
      const sBlock = document.createElement('div');
      sBlock.className = 'gantt-section';

      const sHeader = document.createElement('div');
      sHeader.className = 'wizard-row';
      const sNameInput = document.createElement('input');
      sNameInput.type = 'text';
      sNameInput.value = section.name;
      sNameInput.style.flex = '1';
      sNameInput.style.fontWeight = '600';
      sNameInput.addEventListener('input', () => { section.name = sNameInput.value; updatePreview(); });
      const sDelBtn = document.createElement('button');
      sDelBtn.textContent = 'x';
      sDelBtn.className = 'wizard-del-btn';
      sDelBtn.addEventListener('click', () => { sections.splice(si, 1); renderSections(); updatePreview(); });
      sHeader.append(sNameInput, sDelBtn);
      sBlock.appendChild(sHeader);

      const taskLabels = document.createElement('div');
      taskLabels.className = 'gantt-task-header';
      taskLabels.innerHTML = '<span>Aufgabe</span><span>Status</span><span>Start</span><span>Dauer</span><span></span>';
      sBlock.appendChild(taskLabels);

      section.tasks.forEach((task, ti) => {
        const tRow = document.createElement('div');
        tRow.className = 'gantt-task-row';

        const nameIn = document.createElement('input');
        nameIn.type = 'text';
        nameIn.value = task.name;
        nameIn.addEventListener('input', () => { task.name = nameIn.value; updatePreview(); });

        const statusSel = document.createElement('select');
        [['', '-'], ['done', 'Fertig'], ['active', 'Aktiv'], ['crit', 'Kritisch']].forEach(([v, t]) => {
          const o = document.createElement('option');
          o.value = v; o.textContent = t;
          if (v === task.status) o.selected = true;
          statusSel.appendChild(o);
        });
        statusSel.addEventListener('change', () => { task.status = statusSel.value; updatePreview(); });

        const startIn = document.createElement('input');
        startIn.type = 'text';
        startIn.value = task.start;
        startIn.placeholder = 'Datum/after X';
        startIn.addEventListener('input', () => { task.start = startIn.value; updatePreview(); });

        const durIn = document.createElement('input');
        durIn.type = 'text';
        durIn.value = task.duration;
        durIn.placeholder = '5d';
        durIn.style.width = '50px';
        durIn.addEventListener('input', () => { task.duration = durIn.value; updatePreview(); });

        const delBtn = document.createElement('button');
        delBtn.textContent = 'x';
        delBtn.className = 'wizard-del-btn';
        delBtn.addEventListener('click', () => { section.tasks.splice(ti, 1); renderSections(); updatePreview(); });

        tRow.append(nameIn, statusSel, startIn, durIn, delBtn);
        sBlock.appendChild(tRow);
      });

      const addTaskBtn = document.createElement('button');
      addTaskBtn.textContent = '+ Aufgabe';
      addTaskBtn.className = 'wizard-add-btn';
      addTaskBtn.style.fontSize = '11px';
      addTaskBtn.addEventListener('click', () => {
        section.tasks.push({ name: 'Neue Aufgabe', status: '', start: '2024-01-01', duration: '5d' });
        renderSections();
        updatePreview();
      });
      sBlock.appendChild(addTaskBtn);

      sectionsDiv.appendChild(sBlock);
    });
  }

  function generateCode() {
    const lines = ['gantt', `  title ${ganttTitle}`, `  dateFormat ${dateFormat}`];
    for (const section of sections) {
      lines.push(`  section ${section.name}`);
      for (const task of section.tasks) {
        const parts = [task.name, ' :'];
        if (task.status) parts.push(task.status + ',');
        parts.push(task.start + ',');
        parts.push(task.duration);
        lines.push('    ' + parts.join(' '));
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
      const id = 'gantt-preview-' + Math.random().toString(36).slice(2, 6);
      const { svg } = await mermaid.render(id, code);
      previewDiv.innerHTML = svg;
    } catch {
      previewDiv.innerHTML = '<span style="opacity:0.5">Vorschau nicht verfuegbar</span>';
    }
  }
}
