import { register, execute } from './command-bus.js';
import { initEditor } from './modules/editor.js';
import { initRenderer } from './modules/renderer.js';
import { initSyncScroll } from './modules/sync-scroll.js';
import { initToolbar } from './modules/toolbar.js';
import { initSettings } from './modules/settings.js';
import { initTheme } from './modules/theme.js';
import { initZoom } from './modules/zoom.js';
import { initToc } from './modules/toc.js';
import { initTabs } from './modules/tabs.js';
import { initDocHierarchy } from './modules/doc-hierarchy.js';
import { initInsertHelpers } from './modules/insert-helpers.js';
import { initAutoSave } from './modules/auto-save.js';
import { initExportHtml } from './modules/export-html.js';
import { initExportPdf } from './modules/export-pdf.js';
import { initUpdater } from './modules/updater.js';
import { initSplitter } from './modules/splitter.js';
import { initSettingsWindow } from './modules/settings-window.js';
import { initIconToolbar } from './modules/icon-toolbar.js';
import { initFormulaEditor } from './modules/formula-editor.js';
import { initTableWizard } from './modules/table-wizard.js';
import { initFlowchartWizard } from './modules/flowchart-wizard.js';
import { initGanttWizard } from './modules/gantt-wizard.js';
import { initFootnoteTool } from './modules/footnote-tool.js';
import { initNotebooks } from './modules/notebooks.js';
import { initStatusBar } from './modules/status-bar.js';
import { initNewFile } from './modules/new-file.js';
import { initDragDrop } from './modules/drag-drop.js';
import { initOutlineNumbering } from './modules/outline-numbering.js';
import { initFormulaLibrary } from './modules/formula-library.js';
import { initExcelWizard, onFileOpened as excelOnFileOpened } from './modules/excel-wizard.js';
import { initContextMenu } from './modules/context-menu.js';
import { initPlugins } from 'entropy:plugins';
import { initFileOpen } from './modules/file-open.js';
import { initViewer } from './modules/viewer.js';
import { initMdHeader } from './modules/md-header.js';
import { showMessage } from './modules/dialogs.js';

const DEMO_CONTENT = `# Willkommen in Entropy

> Ein schlanker Markdown-Editor und -Viewer.

## Funktionen

- [x] Geteilte Ansicht
- [ ] Synchrones Scrollen
- [ ] Kontrollkaestchen anklickbar

### Codeblock

\`\`\`javascript
function hello() {
  console.log("Hallo Welt");
}
\`\`\`

### Mathematik

Inline: $E = mc^2$

Block:

$$
\\int_0^\\infty e^{-x^2} dx = \\frac{\\sqrt{\\pi}}{2}
$$

### Tabelle

| Spalte A | Spalte B |
|----------|----------|
| Wert 1   | Wert 2   |
| Wert 3   | Wert 4   |

### Fussnoten

Hier ist ein Satz mit einer Fussnote[^1].

[^1]: Das ist die Fussnote.

### Diagramm

\`\`\`mermaid
graph LR
  A[Editor] --> B[Renderer]
  B --> C[Preview]
\`\`\`

---

*Ende des Dokuments.*
`;

let currentContent = DEMO_CONTENT;
let currentViewModeGlobal = 'split';

async function init() {
  const editorPane = document.getElementById('editor-pane');
  const previewPane = document.getElementById('preview-pane');
  const toolbar = document.getElementById('toolbar');
  initSettings();
  initTheme();
  initZoom();
  initTabs();
  initToc();
  initDocHierarchy();
  initInsertHelpers();
  initAutoSave();
  initExportHtml();
  initExportPdf();
  initUpdater();
  initSplitter();
  initSettingsWindow();
  initTableWizard();
  initFormulaEditor();
  initFlowchartWizard();
  initGanttWizard();
  initFootnoteTool();
  initFileOpen();
  initViewer();
  initMdHeader();
  initNotebooks();
  initStatusBar();
  initNewFile();
  initDragDrop();
  initOutlineNumbering();
  initFormulaLibrary();
  initExcelWizard();
  initContextMenu();
  await initPlugins();

  register('view:cycle-mode', async () => {
    const modes = ['split', 'editor', 'preview'];
    const current = await execute('view:get-mode').catch(() => 'split');
    const next = modes[(modes.indexOf(current) + 1) % modes.length];
    await execute('view:set-mode', next);
    return next;
  });

  register('view:get-mode', async () => currentViewModeGlobal);

  register('view:set-mode', async (mode) => {
    const editorEl = document.getElementById('editor-pane');
    const divider = document.getElementById('divider');
    const previewEl = document.getElementById('preview-pane');

    switch (mode) {
      case 'editor':
        editorEl.style.display = 'block';
        editorEl.style.flex = '1';
        divider.style.display = 'none';
        previewEl.style.display = 'none';
        break;
      case 'preview':
        editorEl.style.display = 'none';
        divider.style.display = 'none';
        previewEl.style.display = 'block';
        previewEl.style.flex = '1';
        break;
      case 'split':
      default:
        editorEl.style.display = 'block';
        divider.style.display = 'block';
        previewEl.style.display = 'block';
        applySplit('50-50');
        break;
    }
    currentViewModeGlobal = mode;
  });

  register('view:set-split', async (ratio) => {
    applySplit(ratio);
  });

  register('file:open', async () => {
    if (window.__TAURI_INTERNALS__) {
      const { open } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
      const path = await open({
        filters: [
          { name: 'Unterstuetzte Dateien', extensions: ['md', 'markdown', 'txt', 'pdf', 'xlsx', 'xlsm', 'xls', 'ods', 'csv'] },
          { name: 'Markdown', extensions: ['md', 'markdown'] },
          { name: 'Alle Dateien', extensions: ['*'] },
        ],
      });
      if (path) {
        await execute('files:open', path);
        excelOnFileOpened(path).catch(() => {});
      }
    } else {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = '.md,.markdown';
      input.addEventListener('change', async () => {
        const file = input.files[0];
        if (!file) return;
        const content = await file.text();
        await execute('tabs:open', file.name, content, {});
      });
      input.click();
    }
  });

  register('file:save', async () => {
    if (await execute('viewer:is-active')) {
      await execute('viewer:save');
      return;
    }
    // Neue Datei ohne Speicherort: erst Ort und Namen waehlen
    const tab = await execute('tabs:get-active');
    if (tab && !tab.meta?.path) {
      await execute('file:save-as');
      return;
    }
    await execute('auto-save:save-now');
  });

  register('file:export-html', async () => {
    await execute('export:html');
  });

  // excel:import wird von initExcelWizard() registriert

  register('tutorial:open', async () => {
    const { getSetting } = await import('./modules/settings.js');
    const path = getSetting('tutorialFile');
    if (!path) {
      showMessage('Keine Tutorial-Datei konfiguriert. Bitte unter Extras → Einstellungen festlegen.');
      return;
    }
    if (window.__TAURI_INTERNALS__) {
      const { readTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
      const content = await readTextFile(path).catch(() => null);
      if (content !== null) {
        const name = path.split('/').pop();
        await execute('tabs:open', name, content, { path });
      }
    }
  });

  register('formula:library', async () => {
    await execute('formula:library-open');
  });

  const onCheckboxToggle = async (line, _currentChecked) => {
    await execute('editor:toggle-checkbox', line);
  };

  initRenderer(previewPane, onCheckboxToggle);
  const editorView = initEditor(editorPane, async (newContent) => {
    currentContent = newContent;
    await execute('preview:render', newContent);
    await execute('auto-save:mark-dirty');
    execute('status:update', newContent).catch(() => {});
  });
  initSyncScroll(editorView, previewPane);
  initToolbar(toolbar);
  initIconToolbar();

  let startupFiles = [];
  if (window.__TAURI_INTERNALS__) {
    startupFiles = await window.__TAURI_INTERNALS__.invoke('get_startup_files').catch(() => []);
  }
  if (startupFiles.length > 0) {
    for (const path of startupFiles) {
      try {
        await execute('files:open', path);
        excelOnFileOpened(path).catch(() => {});
      } catch { /* nicht lesbar */ }
    }
  } else {
    await execute('tabs:open', 'Willkommen.md', DEMO_CONTENT, {});
  }

  // Oberflaeche ist gezeichnet: Wayland-Versuch des AppImage gilt als bestanden
  if (window.__TAURI_INTERNALS__) {
    requestAnimationFrame(() => requestAnimationFrame(() => {
      window.__TAURI_INTERNALS__.invoke('display_backend_ready').catch(() => {});
    }));
  }
}

function applySplit(ratio) {
  const editorEl = document.getElementById('editor-pane');
  const previewEl = document.getElementById('preview-pane');
  const [left, right] = ratio.split('-').map(Number);
  editorEl.style.flex = String(left);
  previewEl.style.flex = String(right);
}

init().catch(console.error);
