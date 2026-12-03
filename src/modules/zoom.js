import { register } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import { getActiveArea, areaOfElement, setActiveArea, activeTabOf, emit } from './area-registry.js';
import { clampZoom, stepZoom, wheelDirection, zoomFontPx } from '../logic/zoom-model.js';
import { rememberZoom } from '../logic/zoom-store.js';

// Zoom pro Reiter. Es zoomt nur der Inhalt der Datei (Text, Vorschau, PDF-Seite,
// Tabelle); Menues, Leisten und Seitenpanels bleiben gleich gross. Ein neuer Reiter
// hat 100 %; der Zoom wird je Datei (Pfad) gemerkt, auch nach einem Neustart.
// Dateien ohne Pfad haben immer 100 %.

/** Merkt den Zoom einer Datei (100 % loescht den Eintrag). */
export function persistFileZoom(tab) {
  const path = tab?.meta?.path;
  if (!path) return;
  setSetting('fileZoom', rememberZoom(getSetting('fileZoom'), path, tab.zoom ?? 100));
}

export function createZoom(area) {
  // Zeigt den Zoom des aktiven Reiters (Text, Vorschau, Viewer, Fussleiste)
  area.applyZoom = (percent) => {
    area.zoom = clampZoom(percent);
    const px = zoomFontPx(area.zoom) + 'px';
    area.editorPane.style.fontSize = px;
    area.previewPane.style.fontSize = px;
    area.viewer?.applyZoom?.();
    area.footer?.setZoom(area.zoom);
  };

  // Setzt den Zoom eines Reiters (Standard: der aktive Reiter des Bereichs)
  area.setZoom = (percent, persist = true, tab = activeTabOf(area)) => {
    const z = clampZoom(percent);
    if (tab) tab.zoom = z;
    if (!tab || tab.id === area.activeTabId) area.applyZoom(z);
    else area.viewer?.applyZoom?.();
    if (persist) {
      persistFileZoom(tab);
      emit('entropy:layout-changed');
    }
  };
  area.zoom = 100;
  area.applyZoom(100);
}

function zoomActive(fn) {
  const area = getActiveArea();
  if (!area) return null;
  area.setZoom(fn(area.zoom));
  return area.zoom;
}

export function initZoom() {
  // Die Oberflaeche selbst bleibt bei 15 px (100 %), nur Dateiinhalte zoomen.
  document.documentElement.style.fontSize = '15px';

  register('zoom:in', async () => zoomActive(z => stepZoom(z, 1)));
  register('zoom:out', async () => zoomActive(z => stepZoom(z, -1)));
  register('zoom:reset', async () => zoomActive(() => 100));
  register('zoom:get', async () => getActiveArea()?.zoom ?? 100);
  register('zoom:set', async (value) => zoomActive(() => clampZoom(value)));
  // Frueher Panel-Zoom; gilt jetzt wie der Bereichs-Zoom.
  register('zoom:panel-in', async () => zoomActive(z => stepZoom(z, 1)));
  register('zoom:panel-out', async () => zoomActive(z => stepZoom(z, -1)));

  // Strg+Mausrad: zoomt den Bereich unter dem Mauszeiger (nach oben hinein).
  let acc = 0;
  document.addEventListener('wheel', (e) => {
    if (!(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    const area = areaOfElement(e.target);
    if (!area) return;
    if (Math.sign(acc) !== Math.sign(e.deltaY)) acc = 0;
    acc += e.deltaY;
    if (Math.abs(acc) < 40) return;
    acc = 0;
    if (area !== getActiveArea()) setActiveArea(area);
    area.setZoom(stepZoom(area.zoom, wheelDirection(e.deltaY)));
  }, { passive: false, capture: true });
}
