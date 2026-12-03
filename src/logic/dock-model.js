// Layout-Baum der Datei-Bereiche (reine Logik, ohne DOM).
//
// Knoten: { type: 'leaf', id } oder { type: 'split', dir: 'row' | 'col', children, sizes }.
// 'row' = Kinder nebeneinander, 'col' = Kinder untereinander. sizes sind relative Anteile.
// Alle Funktionen liefern neue Baeume und veraendern die Eingabe nicht.

export const EDGES = ['left', 'right', 'top', 'bottom'];

export function leaf(id) {
  return { type: 'leaf', id };
}

function mkSplit(dir, children, sizes) {
  return { type: 'split', dir, children, sizes: sizes || children.map(() => 1) };
}

export function leaves(node, out = []) {
  if (!node) return out;
  if (node.type === 'leaf') out.push(node.id);
  else for (const c of node.children) leaves(c, out);
  return out;
}

export function hasLeaf(node, id) {
  return leaves(node).includes(id);
}

// Verschachtelte Splits gleicher Richtung zu einem zusammenfassen.
function flatten(node) {
  if (!node || node.type === 'leaf') return node;
  const kids = [];
  const sizes = [];
  node.children.forEach((c, i) => {
    const size = node.sizes[i] ?? 1;
    const child = flatten(c);
    if (child.type === 'split' && child.dir === node.dir) {
      const total = child.sizes.reduce((a, b) => a + b, 0) || 1;
      child.children.forEach((cc, j) => {
        kids.push(cc);
        sizes.push(size * (child.sizes[j] ?? 1) / total);
      });
    } else {
      kids.push(child);
      sizes.push(size);
    }
  });
  return mkSplit(node.dir, kids, sizes);
}

export function removeLeaf(node, id) {
  if (!node) return null;
  if (node.type === 'leaf') return node.id === id ? null : node;
  const kids = [];
  const sizes = [];
  node.children.forEach((c, i) => {
    const r = removeLeaf(c, id);
    if (r) {
      kids.push(r);
      sizes.push(node.sizes[i] ?? 1);
    }
  });
  if (!kids.length) return null;
  if (kids.length === 1) return kids[0];
  return flatten(mkSplit(node.dir, kids, sizes));
}

const dirOf = (edge) => (edge === 'left' || edge === 'right' ? 'row' : 'col');
const isBefore = (edge) => edge === 'left' || edge === 'top';

/** Setzt newId an die Kante des Blattes targetId. */
export function insertAt(node, targetId, newId, edge) {
  if (!node) return leaf(newId);
  const dir = dirOf(edge);
  const before = isBefore(edge);
  let done = false;
  const rec = (n) => {
    if (n.type === 'leaf') {
      if (n.id !== targetId || done) return n;
      done = true;
      return mkSplit(dir, before ? [leaf(newId), n] : [n, leaf(newId)]);
    }
    if (n.dir === dir && !done) {
      const idx = n.children.findIndex(c => c.type === 'leaf' && c.id === targetId);
      if (idx >= 0) {
        done = true;
        const kids = [...n.children];
        const sizes = [...n.sizes];
        const half = (sizes[idx] ?? 1) / 2;
        sizes[idx] = half;
        const at = before ? idx : idx + 1;
        kids.splice(at, 0, leaf(newId));
        sizes.splice(at, 0, half);
        return mkSplit(n.dir, kids, sizes);
      }
    }
    return mkSplit(n.dir, n.children.map(rec), n.sizes);
  };
  const out = rec(node);
  return done ? flatten(out) : insertAtRoot(node, newId, edge);
}

/** Setzt newId an den Rand des ganzen Baums. */
export function insertAtRoot(node, newId, edge) {
  if (!node) return leaf(newId);
  const dir = dirOf(edge);
  const before = isBefore(edge);
  if (node.type === 'split' && node.dir === dir) {
    const total = node.sizes.reduce((a, b) => a + b, 0);
    const share = total / node.children.length;
    const kids = before ? [leaf(newId), ...node.children] : [...node.children, leaf(newId)];
    const sizes = before ? [share, ...node.sizes] : [...node.sizes, share];
    return mkSplit(dir, kids, sizes);
  }
  return mkSplit(dir, before ? [leaf(newId), node] : [node, leaf(newId)]);
}

/** Verschiebt das Blatt id an die Kante von targetId (oder an den Rand des Baums, wenn targetId fehlt). */
export function moveLeaf(node, id, targetId, edge) {
  if (targetId === id) return node;
  const rest = removeLeaf(node, id);
  if (!rest) return leaf(id);
  if (targetId && hasLeaf(rest, targetId)) return insertAt(rest, targetId, id, edge);
  return insertAtRoot(rest, id, edge);
}

/** Entfernt unbekannte Blaetter und haengt fehlende hinten an. */
export function normalize(node, validIds) {
  let out = node;
  for (const id of leaves(node)) {
    if (!validIds.includes(id)) out = removeLeaf(out, id);
  }
  for (const id of validIds) {
    if (!hasLeaf(out, id)) out = insertAtRoot(out, id, 'right');
  }
  return out ? flatten(out) : null;
}

/** Prueft eine aus den Einstellungen gelesene Struktur. */
export function isValidTree(node) {
  if (!node || typeof node !== 'object') return false;
  if (node.type === 'leaf') return typeof node.id === 'string';
  if (node.type !== 'split') return false;
  if (node.dir !== 'row' && node.dir !== 'col') return false;
  if (!Array.isArray(node.children) || node.children.length < 2) return false;
  if (!Array.isArray(node.sizes) || node.sizes.length !== node.children.length) return false;
  if (!node.sizes.every(s => typeof s === 'number' && s > 0)) return false;
  return node.children.every(isValidTree);
}

/** Pfad (Liste von Indizes) zum Split, der das Blatt direkt enthaelt, plus Index des Blatts. */
export function setSizesAt(node, path, sizes) {
  if (!path.length) return node.type === 'split' ? { ...node, sizes: [...sizes] } : node;
  const [i, ...rest] = path;
  return {
    ...node,
    children: node.children.map((c, k) => (k === i ? setSizesAt(c, rest, sizes) : c)),
  };
}

/** Gleiche Anordnung der Bereiche? Die Groessenanteile zaehlen nicht. */
export function sameStructure(a, b) {
  if (!a || !b) return a === b;
  if (a.type !== b.type) return false;
  if (a.type === 'leaf') return a.id === b.id;
  if (a.dir !== b.dir || a.children.length !== b.children.length) return false;
  return a.children.every((c, i) => sameStructure(c, b.children[i]));
}

/**
 * Ergibt das Ablegen von id an Platz p1 dieselbe Anordnung wie an Platz p2?
 * Ein Platz ist { targetId (oder null fuer den Rand des Baums), edge }. id darf neu sein.
 * Dient dazu, bei gleichem Ergebnis nur einen Vorschlag zu zeigen.
 */
export function sameLayout(tree, id, p1, p2) {
  return sameStructure(
    moveLeaf(tree, id, p1.targetId ?? null, p1.edge),
    moveLeaf(tree, id, p2.targetId ?? null, p2.edge),
  );
}
