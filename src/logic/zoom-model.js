// Zoom pro Datei-Bereich (reine Logik).

export const MIN_ZOOM = 50;
export const MAX_ZOOM = 200;
export const ZOOM_STEP = 10;

export function clampZoom(value) {
  const n = Math.round(Number(value));
  if (!Number.isFinite(n)) return 100;
  return Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, n));
}

/** dir: +1 hinein, -1 hinaus. */
export function stepZoom(current, dir) {
  return clampZoom(clampZoom(current) + (dir > 0 ? ZOOM_STEP : -ZOOM_STEP));
}

/** Mausrad: nach oben (negatives deltaY) zoomt hinein. */
export function wheelDirection(deltaY) {
  return deltaY < 0 ? 1 : -1;
}

/** Schriftgroesse in px fuer Editor und Vorschau bei 100 % = 15 px. */
export function zoomFontPx(percent) {
  return clampZoom(percent) * 0.15;
}
