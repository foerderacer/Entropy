// Reiter: Reihenfolge (Angeheftete zuerst, Gruppen nebeneinander), Mehrfachauswahl,
// Schliessen-Ziele. Reine Logik ohne DOM. Ein Reiter ist { id, pinned?, group? }.

export const GROUP_COLORS = [
  { id: 'blue', label: 'Blau', color: '#3b82f6' },
  { id: 'green', label: 'Gruen', color: '#22a06b' },
  { id: 'yellow', label: 'Gelb', color: '#e0a800' },
  { id: 'red', label: 'Rot', color: '#e5484d' },
  { id: 'violet', label: 'Violett', color: '#8b5cf6' },
];

export function groupColor(id) {
  return GROUP_COLORS.find(g => g.id === id)?.color || null;
}

/**
 * Anzeigereihenfolge: Angeheftete zuerst (in ihrer Reihenfolge), danach die uebrigen.
 * Reiter derselben Gruppe stehen nebeneinander, an der Stelle ihres ersten Mitglieds.
 */
export function orderTabs(tabs) {
  const pinned = tabs.filter(t => t.pinned);
  const rest = tabs.filter(t => !t.pinned);
  const placed = new Set();
  const out = [];
  for (const t of rest) {
    if (placed.has(t.id)) continue;
    if (t.group) {
      for (const m of rest) {
        if (m.group === t.group && !placed.has(m.id)) {
          out.push(m);
          placed.add(m.id);
        }
      }
    } else {
      out.push(t);
      placed.add(t.id);
    }
  }
  return [...pinned, ...out];
}

/** Ids von anchor bis target (beide eingeschlossen) in der Reihenfolge der Liste. */
export function selectRange(tabs, anchorId, targetId) {
  const ids = tabs.map(t => t.id);
  const a = ids.indexOf(anchorId);
  const b = ids.indexOf(targetId);
  if (a < 0 || b < 0) return b >= 0 ? [targetId] : [];
  const [from, to] = a <= b ? [a, b] : [b, a];
  return ids.slice(from, to + 1);
}

export function toggleId(selection, id) {
  return selection.includes(id) ? selection.filter(x => x !== id) : [...selection, id];
}

/**
 * Welche Reiter schliesst ein Menuepunkt?
 * 'self'   – der angeklickte Reiter bzw. die ganze Auswahl, wenn er dazugehoert
 * 'others' – alle ausser dem angeklickten bzw. der Auswahl; Angeheftete bleiben
 * 'all'    – alle; Angeheftete bleiben
 */
export function closeTargets(tabs, mode, tabId, selection = []) {
  const group = selection.includes(tabId) ? selection : [tabId];
  if (mode === 'self') return tabs.filter(t => group.includes(t.id)).map(t => t.id);
  if (mode === 'others') return tabs.filter(t => !group.includes(t.id) && !t.pinned).map(t => t.id);
  return tabs.filter(t => !t.pinned).map(t => t.id);
}

/** Welcher Reiter wird aktiv, wenn closedIds geschlossen werden? */
export function nextActive(tabs, closedIds, activeId) {
  const remaining = tabs.filter(t => !closedIds.includes(t.id));
  if (!remaining.length) return null;
  if (!closedIds.includes(activeId)) return activeId;
  const idx = tabs.findIndex(t => t.id === activeId);
  for (let i = idx; i < tabs.length; i++) if (!closedIds.includes(tabs[i].id)) return tabs[i].id;
  for (let i = idx; i >= 0; i--) if (!closedIds.includes(tabs[i].id)) return tabs[i].id;
  return remaining[0].id;
}

/** Name, der in einem angehefteten (schmalen) Reiter steht. */
export function shortName(name, max = 8) {
  const s = String(name || '');
  if (s.length <= max) return s;
  return s.slice(0, max - 1) + '…';
}
