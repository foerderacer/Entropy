// Kopfzeile mit hoechstens zwei Zeilen: was nicht mehr passt, steht hinter einem Pfeil
// am Ende der zweiten Zeile. Die Aufteilung folgt der Breite laufend.
// Die Rechnung steht in logic/bar-fit.js; hier wird nur gemessen und gesetzt.

import { fitCount } from '../logic/bar-fit.js';
import { showMenuAt } from './popup-menu.js';

/**
 * bar:   Kopfzeile (Flex, umbrechend). Feste Elemente (Titel, Status, Abstandshalter) stehen
 *        vor den Elementen aus items.
 * items: [{ el, menuItem(anchor) }] in der Reihenfolge der Leiste; menuItem liefert den
 *        Eintrag fuer das Pfeil-Menue ({ label, action } oder { label, submenu }).
 * Gibt { refresh() } zurueck; refresh() nach Aenderung des Titels aufrufen.
 */
export function setupBarOverflow(bar, items) {
  const more = document.createElement('button');
  more.className = 'sheet-btn bar-more';
  more.textContent = '▾';
  more.title = 'Weitere Eintraege';
  more.style.display = 'none';
  more.addEventListener('mousedown', e => e.preventDefault());
  let hidden = [];
  more.addEventListener('click', () => {
    showMenuAt(more, hidden.map(it => it.menuItem(more)));
  });
  bar.appendChild(more);

  let lastWidth = -1;

  const relayout = (force) => {
    const width = bar.clientWidth;
    if (!width) return; // ausgeblendet; kommt wieder, sobald die Leiste sichtbar wird
    if (!force && Math.abs(width - lastWidth) < 1) return;
    lastWidth = width;

    for (const it of items) it.el.style.display = '';
    more.style.display = '';

    const cs = getComputedStyle(bar);
    const inner = width - (parseFloat(cs.paddingLeft) || 0) - (parseFloat(cs.paddingRight) || 0);
    const gap = parseFloat(cs.columnGap) || 6;
    const itemEls = new Set(items.map(it => it.el));
    const fixedEls = [...bar.children].filter(c => c !== more && !itemEls.has(c));
    const widths = [
      ...fixedEls.map(c => (c.classList.contains('viewer-spacer') ? 0 : c.getBoundingClientRect().width)),
      ...items.map(it => it.el.getBoundingClientRect().width),
    ];
    const keep = fitCount({
      widths, gap, maxWidth: inner, maxRows: 2,
      moreWidth: more.getBoundingClientRect().width || 24,
      fixed: fixedEls.length,
    }) - fixedEls.length;

    hidden = items.slice(Math.max(0, keep));
    items.forEach((it, i) => { it.el.style.display = i < keep ? '' : 'none'; });
    more.style.display = hidden.length ? '' : 'none';
  };

  let timer = 0;
  const schedule = (force) => {
    clearTimeout(timer);
    timer = setTimeout(() => relayout(force), 16);
  };

  if (typeof ResizeObserver !== 'undefined') new ResizeObserver(() => schedule(false)).observe(bar);
  schedule(true);
  return { refresh: () => schedule(true) };
}
