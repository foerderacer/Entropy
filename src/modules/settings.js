import { register } from '../command-bus.js';

const STORAGE_KEY = 'entropy-settings';

const DEFAULTS = {
  headerTheme: 'light',
  notebookTheme: 'light',
  editorTheme: 'dark',
  previewTheme: 'dark',
  pluginMenuStyle: 'flat',
  zoom: 100,
  autoSaveDelay: 120,
  viewMode: 'split',
  splitRatio: '50-50',
  splitPosition: null,
  lineNumbers: true,
  wordWrap: true,
  iconToolbarOrder: null,
  notebooks: [],
  notebookSide: 'left',
  notebooksWidth: 260,
  dockLayout: null,
  colWidthLeft: 260,
  colWidthRight: 260,
  rowHeightTop: 160,
  rowHeightBottom: 160,
  stackSplit: 0.6,
  notebooksVisible: false,
  templateFolder: '',
  tutorialFile: '',
  tocSide: 'right',
  tocVisible: false,
  outlineSchema: 'none',
  outlineActive: false,
  formulaLibrary: [],
  autoUpdate: true,
};

let current = { ...DEFAULTS };

function load() {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const parsed = JSON.parse(stored);
      current = { ...DEFAULTS, ...parsed };
    }
  } catch {
    current = { ...DEFAULTS };
  }
}

function save() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(current));
  } catch {
    // Storage nicht verfuegbar
  }
}

// Erweiterungen melden eigene Standardwerte an (vor initSettings oder danach).
export function registerDefaults(defaults) {
  for (const [key, value] of Object.entries(defaults)) {
    if (!(key in DEFAULTS)) DEFAULTS[key] = value;
    if (current[key] === undefined) current[key] = value;
  }
}

export function getSetting(key) {
  return current[key];
}

export function setSetting(key, value) {
  current[key] = value;
  save();
}

export function getAllSettings() {
  return { ...current };
}

export function initSettings() {
  load();

  register('settings:get', async (key) => getSetting(key));
  register('settings:set', async (key, value) => {
    setSetting(key, value);
  });
  register('settings:get-all', async () => getAllSettings());
}
