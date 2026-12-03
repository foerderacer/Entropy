// Kopfzeile mit hoechstens zwei Zeilen (reine Logik, ohne DOM).
//
// Die Elemente einer Kopfzeile laufen wie in einem umbrechenden Flex-Container von
// links nach rechts. Passt alles in maxRows Zeilen, bleibt alles sichtbar. Sonst
// bleiben so viele Elemente sichtbar, dass dahinter noch der Knopf "mehr" (Pfeil)
// in die letzte Zeile passt; der Rest kommt hinter den Pfeil.

/** Anzahl der Zeilen, wenn die Elemente (Breiten in px) in eine Zeile der Breite maxWidth umbrechen. */
export function countRows(widths, gap, maxWidth) {
  if (!widths.length) return 0;
  let rows = 1;
  let x = 0;
  let first = true;
  for (const w of widths) {
    if (first) { x = w; first = false; continue; }
    if (x + gap + w > maxWidth) { rows++; x = w; } else { x += gap + w; }
  }
  return rows;
}

/**
 * Wie viele der Elemente bleiben sichtbar?
 * widths: Breiten in Reihenfolge; die ersten `fixed` Elemente (z. B. der Titel) bleiben immer.
 * moreWidth: Breite des Pfeil-Knopfes.
 */
export function fitCount({ widths, gap = 6, maxWidth, maxRows = 2, moreWidth = 24, fixed = 1 }) {
  const n = widths.length;
  if (n <= fixed || maxWidth <= 0) return n;
  if (countRows(widths, gap, maxWidth) <= maxRows) return n;
  for (let k = n - 1; k >= fixed; k--) {
    if (countRows([...widths.slice(0, k), moreWidth], gap, maxWidth) <= maxRows) return k;
  }
  return fixed;
}
