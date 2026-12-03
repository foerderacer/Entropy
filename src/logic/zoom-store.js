// Zoom pro Datei (Pfad), reine Logik. Der Zoom gehoert zum Reiter; damit er nach dem
// Schliessen und nach einem Neustart wiederkommt, wird er je Pfad gemerkt.
//
// - 100 % loescht den Eintrag (100 ist der Normalfall).
// - Dateien ohne Pfad (neue, ungespeicherte) haben immer 100 %.
// - Die Liste ist begrenzt; die aeltesten Eintraege fallen zuerst heraus.

import { clampZoom } from './zoom-model.js';

export const MAX_REMEMBERED = 500;

export function recallZoom(map, path) {
  if (!path) return 100;
  const v = map?.[path];
  return Number.isFinite(v) ? clampZoom(v) : 100;
}

export function rememberZoom(map, path, percent, max = MAX_REMEMBERED) {
  const out = { ...(map || {}) };
  if (!path) return out;
  const z = clampZoom(percent);
  delete out[path];
  if (z !== 100) out[path] = z;
  const keys = Object.keys(out);
  if (keys.length > max) for (const k of keys.slice(0, keys.length - max)) delete out[k];
  return out;
}
