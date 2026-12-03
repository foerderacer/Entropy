// Zeilenanker der Vorschau (reine Logik): zu einer Zeile im Editor das passende
// Element der Vorschau finden. anchors = [{ start, end, el? }] nach start sortiert.

export function sortAnchors(anchors) {
  return anchors.sort((a, b) => a.start - b.start);
}

export function findAnchor(anchors, line) {
  if (!anchors.length) return null;
  let lo = 0;
  let hi = anchors.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (anchors[mid].start <= line) { idx = mid; lo = mid + 1; } else hi = mid - 1;
  }
  if (idx < 0) return anchors[0];
  // Enthaltendes Element: das zuletzt beginnende (innerste) vor der Zeile
  for (let i = idx; i >= 0 && i > idx - 60; i--) {
    if (line < anchors[i].end) return anchors[i];
  }
  const a = anchors[idx];
  const b = anchors[idx + 1];
  if (b && Math.abs(b.start - line) < Math.abs(a.start - line)) return b;
  return a;
}
