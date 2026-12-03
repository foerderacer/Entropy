// Zeilen, Woerter und Zeichen eines Textes (Fussleiste).

export function computeStats(content) {
  const text = String(content ?? '');
  const lines = text.split('\n').length;
  const trimmed = text.trim();
  const words = trimmed === '' ? 0 : trimmed.split(/\s+/).length;
  return { lines, words, chars: text.length };
}
