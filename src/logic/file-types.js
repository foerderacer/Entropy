// Zuordnung von Dateiendungen zu Ansichten.

const KINDS = {
  markdown: ['md', 'markdown'],
  text: ['txt', 'log', 'json', 'yaml', 'yml', 'toml', 'ini', 'cfg', 'xml', 'js', 'ts', 'py', 'rs', 'sh', 'css', 'html', 'tex', 'bib'],
  pdf: ['pdf'],
  sheet: ['xlsx', 'xlsm', 'xls', 'ods', 'csv'],
};

export function extOf(path) {
  const name = baseName(path);
  const i = name.lastIndexOf('.');
  return i > 0 ? name.slice(i + 1).toLowerCase() : '';
}

export function baseName(path) {
  return String(path).split(/[\\/]/).pop() || String(path);
}

export function dirName(path) {
  const p = String(path).replace(/[\\/]+$/, '');
  const i = Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\'));
  return i > 0 ? p.slice(0, i) : p;
}

/** markdown | text | pdf | sheet | external */
export function fileKind(path) {
  const ext = extOf(path);
  for (const [kind, exts] of Object.entries(KINDS)) {
    if (exts.includes(ext)) return kind;
  }
  return 'external';
}

export function isEditorKind(kind) {
  return kind === 'markdown' || kind === 'text';
}

/** Eintraege, die im Ordner-Baum nicht erscheinen. */
export function isHiddenEntry(name) {
  return name.startsWith('.') || name === 'node_modules' || /^99_Archiv/.test(name);
}

export function fileIcon(path) {
  switch (fileKind(path)) {
    case 'markdown': return '☰';
    case 'pdf': return '▤';
    case 'sheet': return '▦';
    case 'text': return '≡';
    default: return '•';
  }
}

/** Sortiert Verzeichniseintraege: Ordner zuerst, dann alphabetisch (natuerlich). */
export function sortEntries(entries) {
  return [...entries].sort((a, b) => {
    if (!!a.isDirectory !== !!b.isDirectory) return a.isDirectory ? -1 : 1;
    return a.name.localeCompare(b.name, 'de', { numeric: true, sensitivity: 'base' });
  });
}

export function joinPath(dir, name) {
  const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/';
  return dir.replace(/[\\/]+$/, '') + sep + name;
}
