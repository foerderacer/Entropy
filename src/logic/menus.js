// Menueaufteilung: Das obere Menue enthaelt nur allgemeine Funktionen,
// alles nur fuer Markdown Geltende sitzt in der Markdown-Kopfzeile (md-header.js).
// Eintraege: { label, cmd, shortcut } oder { type: 'separator' }.

const SEP = { type: 'separator' };

// Menue fuer Erweiterungen, steht immer rechts neben Extras (toolbar.js).
export const PLUGIN_MENU_LABEL = 'Plugins';

/** Eintraege des Menues "Plugins". Ohne Erweiterungen bleibt es leer. */
export function buildPluginItems(groups, style) {
  if (style === 'submenu') {
    return groups.map(g => ({ label: g.label, submenu: g.items }));
  }
  const items = [];
  groups.forEach((g, i) => {
    if (i > 0) items.push({ type: 'separator' });
    items.push({ type: 'heading', label: g.label });
    for (const it of g.items) items.push(it.type ? it : { ...it, indent: true });
  });
  return items;
}

export const GLOBAL_MENUS = [
  {
    label: 'Datei',
    items: [
      { label: 'Neue Datei', cmd: 'file:new', shortcut: 'Strg+N' },
      { label: 'Neue aus Vorlage', cmd: 'file:new-from-template', shortcut: 'Strg+Shift+N' },
      { label: 'Oeffnen', cmd: 'file:open', shortcut: 'Strg+O' },
      { label: 'Speichern', cmd: 'file:save', shortcut: 'Strg+S' },
      { label: 'Speichern unter', cmd: 'file:save-as' },
      SEP,
      { label: 'Updates pruefen', cmd: 'update:check' },
    ],
  },
  {
    label: 'Ansicht',
    items: [
      { label: 'Thema', cmd: 'theme:open-settings', shortcut: 'Strg+Shift+T' },
      { label: 'Notebooks', cmd: 'notebooks:toggle' },
      SEP,
      { label: 'Zurueck', cmd: 'history:back', shortcut: 'Alt+Links' },
      { label: 'Vorwaerts', cmd: 'history:forward', shortcut: 'Alt+Rechts' },
    ],
  },
  {
    label: 'Extras',
    items: [
      { label: 'Einstellungen', cmd: 'settings:open-window' },
      { label: 'Tutorial', cmd: 'tutorial:open' },
    ],
  },
];

export const MD_MENUS = [
  {
    label: 'Bearbeiten',
    items: [
      { label: 'Rueckgaengig', cmd: 'editor:undo', shortcut: 'Strg+Z' },
      { label: 'Wiederholen', cmd: 'editor:redo', shortcut: 'Strg+Y' },
      SEP,
      { label: 'Zeile nach oben', cmd: 'editor:move-line-up', shortcut: 'Alt+Shift+Hoch' },
      { label: 'Zeile nach unten', cmd: 'editor:move-line-down', shortcut: 'Alt+Shift+Runter' },
      SEP,
      { label: 'Suchen/Ersetzen', cmd: 'search:toggle', shortcut: 'Strg+F' },
    ],
  },
  {
    label: 'Einfuegen',
    items: [
      { label: 'Tabelle', cmd: 'table:wizard' },
      { label: 'Formel', cmd: 'formula:open' },
      { label: 'Formel-Bibliothek', cmd: 'formula:library' },
      SEP,
      { label: 'Flowchart', cmd: 'flowchart:wizard' },
      { label: 'Gantt-Diagramm', cmd: 'gantt:wizard' },
      SEP,
      { label: 'Bild', cmd: 'insert:image' },
      { label: 'Link', cmd: 'insert:link' },
      { label: 'Fussnote', cmd: 'footnote:insert' },
      { label: 'Checkbox', cmd: 'insert:checkbox' },
      { label: 'Trennlinie', cmd: 'format:hr' },
      SEP,
      { label: 'Excel-Import', cmd: 'excel:import' },
    ],
  },
  {
    label: 'Format',
    items: [
      { label: 'Fett', cmd: 'format:bold', shortcut: 'Strg+B' },
      { label: 'Kursiv', cmd: 'format:italic', shortcut: 'Strg+I' },
      { label: 'Durchgestrichen', cmd: 'format:strikethrough' },
      { label: 'Code', cmd: 'format:code' },
      SEP,
      { label: 'Ueberschrift H1', cmd: 'format:heading-h1' },
      { label: 'Ueberschrift H2', cmd: 'format:heading-h2' },
      { label: 'Ueberschrift H3', cmd: 'format:heading-h3' },
      { label: 'Ueberschrift H4', cmd: 'format:heading-h4' },
      { label: 'Ueberschrift H5', cmd: 'format:heading-h5' },
      { label: 'Ueberschrift H6', cmd: 'format:heading-h6' },
      SEP,
      { label: 'Blockzitat', cmd: 'format:quote' },
      { label: 'Nummerierung', cmd: 'format:ordered-list' },
    ],
  },
  {
    label: 'Ansicht',
    items: [
      { label: 'Ansichtsmodus wechseln', cmd: 'view:cycle-mode', shortcut: 'Strg+Shift+M' },
      { label: 'Aufteilung wechseln', cmd: 'view:cycle-split' },
      SEP,
      { label: 'Zoom +', cmd: 'zoom:in', shortcut: 'Strg+Plus' },
      { label: 'Zoom -', cmd: 'zoom:out', shortcut: 'Strg+Minus' },
      { label: 'Zoom 100%', cmd: 'zoom:reset', shortcut: 'Strg+0' },
      SEP,
      { label: 'Inhaltsverzeichnis', cmd: 'toc:toggle', shortcut: 'Strg+Alt+B' },
      { label: 'Dok. hoch', cmd: 'doc:go-up', shortcut: 'Alt+Hoch' },
      { label: 'Dok. runter', cmd: 'doc:go-down', shortcut: 'Alt+Runter' },
    ],
  },
  {
    label: 'Dokument',
    items: [
      { label: 'Export HTML', cmd: 'export:html', shortcut: 'Strg+Shift+E' },
      { label: 'Export PDF', cmd: 'export:pdf', shortcut: 'Strg+Shift+P' },
      { label: 'Drucken', cmd: 'file:print', shortcut: 'Strg+P' },
    ],
  },
];

const MD_COMMANDS = new Set(MD_MENUS.flatMap(g => g.items.filter(i => i.cmd).map(i => i.cmd)));
// Kuerzel ohne Menueeintrag, die ebenfalls nur fuer Markdown gelten
for (const cmd of ['zoom:panel-in', 'zoom:panel-out']) MD_COMMANDS.add(cmd);

/** Gilt der Befehl nur fuer Markdown-Tabs? */
export function isMdOnlyCommand(cmd) {
  return MD_COMMANDS.has(cmd);
}
