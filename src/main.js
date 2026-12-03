import { register, execute } from './command-bus.js';
import { initEditorCommands } from './modules/editor.js';
import { registerPreviewCommands } from './modules/renderer.js';
import { registerSyncScrollCommands } from './modules/sync-scroll.js';
import { registerSplitterCommands } from './modules/splitter.js';
import { initToolbar } from './modules/toolbar.js';
import { initSettings, getSetting, setSetting } from './modules/settings.js';
import { initTheme } from './modules/theme.js';
import { initZoom } from './modules/zoom.js';
import { initToc } from './modules/toc.js';
import { initTabs } from './modules/tabs.js';
import { initFileSync } from './modules/file-sync.js';
import { initDocHierarchy } from './modules/doc-hierarchy.js';
import { initInsertHelpers } from './modules/insert-helpers.js';
import { initExportHtml } from './modules/export-html.js';
import { initExportPdf } from './modules/export-pdf.js';
import { initUpdater } from './modules/updater.js';
import { initSettingsWindow } from './modules/settings-window.js';
import { registerIconToolbarCommands } from './modules/icon-toolbar.js';
import { initFormulaEditor } from './modules/formula-editor.js';
import { initTableWizard } from './modules/table-wizard.js';
import { initFlowchartWizard } from './modules/flowchart-wizard.js';
import { initGanttWizard } from './modules/gantt-wizard.js';
import { initFootnoteTool } from './modules/footnote-tool.js';
import { initNotebooks } from './modules/notebooks.js';
import { registerStatusCommands } from './modules/status-bar.js';
import { initNewFile } from './modules/new-file.js';
import { initDragDrop } from './modules/drag-drop.js';
import { initOutlineNumbering } from './modules/outline-numbering.js';
import { initFormulaLibrary } from './modules/formula-library.js';
import { initExcelWizard, onFileOpened as excelOnFileOpened } from './modules/excel-wizard.js';
import { initContextMenu } from './modules/context-menu.js';
import { initPlugins } from 'entropy:plugins';
import { initFileOpen } from './modules/file-open.js';
import { initViewer } from './modules/viewer.js';
import { registerMdHeaderCommands } from './modules/md-header.js';
import { registerViewCommands } from './modules/areas.js';
import { initDock, restoreSession } from './modules/dock.js';
import { initExitGuard } from './modules/exit-guard.js';
import { allTabs } from './modules/area-registry.js';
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

async function init() {
  const toolbar = document.getElementById('toolbar');
  initSettings();
  migrateOldSettings();

  // Befehle, die auf den aktiven Datei-Bereich wirken
  initZoom();
  initEditorCommands();
  registerPreviewCommands();
  registerSyncScrollCommands();
  registerSplitterCommands();
  registerStatusCommands();
  registerMdHeaderCommands();
  registerIconToolbarCommands();
  registerViewCommands();
  initViewer();
  initTabs();
  initFileSync();

  // Datei-Bereiche aufbauen (Andock-System)
  initDock();

  initTheme();
  initToc();
  initDocHierarchy();
  initInsertHelpers();
  initExportHtml();
  initExportPdf();
  initUpdater();
  initSettingsWindow();
  initTableWizard();
  initFormulaEditor();
  initFlowchartWizard();
  initGanttWizard();
  initFootnoteTool();
  initFileOpen();
  initNotebooks();
  initNewFile();
  initDragDrop();
  initOutlineNumbering();
  initFormulaLibrary();
  initExcelWizard();
  initContextMenu();
  await initPlugins();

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

  initToolbar(toolbar);
  initExitGuard();

  await restoreSession();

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
  }
  if (allTabs().length === 0) {
    await execute('tabs:open', 'Willkommen.md', DEMO_CONTENT, {});
  }

  // Oberflaeche ist gezeichnet: Wayland-Versuch des AppImage gilt als bestanden
  if (window.__TAURI_INTERNALS__) {
    requestAnimationFrame(() => requestAnimationFrame(() => {
      window.__TAURI_INTERNALS__.invoke('display_backend_ready').catch(() => {});
    }));
  }
}

/** Einstellungen frueherer Versionen uebernehmen. */
function migrateOldSettings() {
  // Content liegt nur links oder rechts (frueher auch oben und unten)
  if (getSetting('tocSide') !== 'left' && getSetting('tocSide') !== 'right') setSetting('tocSide', 'right');
  if (getSetting('dockLayout')) return;
  const width = Number(getSetting('notebooksWidth'));
  if (width && width !== 260) {
    setSetting(getSetting('notebookSide') === 'right' ? 'colWidthRight' : 'colWidthLeft', width);
  }
}

init().catch(console.error);
