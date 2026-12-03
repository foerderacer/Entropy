// Datenmodell der Notebooks.
// Notebook: { name, entries: [{ type: 'file' | 'folder', path }] }
// Alte Notebooks mit `files: string[]` werden beim Laden umgewandelt.

export function migrateNotebook(nb) {
  if (Array.isArray(nb.entries)) return { name: nb.name, entries: nb.entries };
  const files = Array.isArray(nb.files) ? nb.files : [];
  return { name: nb.name, entries: files.map(path => ({ type: 'file', path })) };
}

export function migrateNotebooks(list) {
  return (Array.isArray(list) ? list : []).map(migrateNotebook);
}

/** Fuegt einen Eintrag hinzu, wenn derselbe Pfad noch nicht vorhanden ist. */
export function addEntry(nb, type, path) {
  if (nb.entries.some(e => e.path === path)) return false;
  nb.entries.push({ type, path });
  return true;
}

export function removeEntry(nb, index) {
  nb.entries.splice(index, 1);
}

/** Ordner zuerst, dann Dateien – jeweils in Reihenfolge des Hinzufuegens. */
export function orderedEntries(nb) {
  return nb.entries
    .map((e, index) => ({ ...e, index }))
    .sort((a, b) => (a.type === b.type ? a.index - b.index : a.type === 'folder' ? -1 : 1));
}
