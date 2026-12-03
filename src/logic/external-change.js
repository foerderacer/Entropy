// Aenderung einer Datei durch ein anderes Programm (reine Logik).
//
// known  – Inhalt, den Entropy zuletzt von der Platte gelesen oder dorthin geschrieben hat
// disk   – Inhalt, der jetzt auf der Platte liegt
// dirty  – der Reiter hat ungespeicherte eigene Aenderungen
//
// 'ignore'   – nichts zu tun (gleicher Inhalt, z. B. Echo des eigenen Speicherns)
// 'reload'   – still neu laden
// 'conflict' – Hinweis zeigen: "Neu laden" oder "Meine Version behalten"

export function decideExternalChange({ known, disk, dirty }) {
  if (disk === known) return 'ignore';
  return dirty ? 'conflict' : 'reload';
}

/** Darf gespeichert werden, ohne eine fremde Aenderung zu ueberschreiben? */
export function canOverwrite({ known, disk }) {
  return known == null || disk == null || disk === known;
}
