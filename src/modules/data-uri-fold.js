// Kuerzt eingebettete Bilddaten (data:image/...;base64,...) im Editor zu einer
// Marke wie `data:image/png;base64,…(142 KB)`. Die Daten bleiben unveraendert im
// Dokument (Speichern, Kopieren, Vorschau); nur die Anzeige ist gekuerzt. Dadurch
// muss der Editor weder die lange Zeile umbrechen noch Syntax hervorheben.

import { StateField } from '@codemirror/state';
import { Decoration, EditorView, WidgetType } from '@codemirror/view';
import { shortDataLabel } from '../logic/image-paths.js';

const MIN_PAYLOAD = 512;
const DATA_RE = new RegExp(
  `data:[A-Za-z0-9.+-]+/[A-Za-z0-9.+-]+(?:;[A-Za-z0-9=.+-]+)*;base64,[A-Za-z0-9+/=]{${MIN_PAYLOAD},}`,
  'g',
);

class DataUriWidget extends WidgetType {
  constructor(label) {
    super();
    this.label = label;
  }

  eq(other) {
    return other.label === this.label;
  }

  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-data-uri';
    el.textContent = this.label;
    el.title = 'Eingebettete Bilddaten (im Editor gekuerzt, die Datei bleibt unveraendert)';
    return el;
  }

  ignoreEvent() {
    return false;
  }
}

/** Alle data:-Ranges zwischen from und to (Zeilengrenzen), sortiert. */
function scan(doc, from, to) {
  const out = [];
  let pos = from;
  while (pos <= to) {
    const line = doc.lineAt(pos);
    if (line.length >= MIN_PAYLOAD) {
      DATA_RE.lastIndex = 0;
      let m;
      while ((m = DATA_RE.exec(line.text))) {
        const comma = m[0].indexOf(',');
        const label = shortDataLabel(m[0].slice(0, comma), m[0].length - comma - 1);
        out.push(Decoration.replace({ widget: new DataUriWidget(label) })
          .range(line.from + m.index, line.from + m.index + m[0].length));
      }
    }
    if (line.to >= to) break;
    pos = line.to + 1;
  }
  return out;
}

const field = StateField.define({
  create(state) {
    return Decoration.set(scan(state.doc, 0, state.doc.length), true);
  },
  update(deco, tr) {
    if (!tr.docChanged) return deco;
    deco = deco.map(tr.changes);
    // nur die Zeilen neu pruefen, die sich geaendert haben
    tr.changes.iterChangedRanges((_fa, _ta, fromB, toB) => {
      const doc = tr.state.doc;
      const from = doc.lineAt(fromB).from;
      const to = doc.lineAt(toB).to;
      deco = deco.update({
        filter: (f, t) => t <= from || f >= to,
        add: scan(doc, from, to),
        sort: true,
      });
    });
    return deco;
  },
  provide: f => [
    EditorView.decorations.from(f),
    EditorView.atomicRanges.of(view => view.state.field(f)),
  ],
});

export const dataUriFold = [field];
