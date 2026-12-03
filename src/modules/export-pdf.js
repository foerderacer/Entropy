import katexCss from 'katex/dist/katex.min.css?inline';
import hljsCss from 'highlight.js/styles/github.min.css?inline';
import { register, execute } from '../command-bus.js';
import { getPreviewElement } from './renderer.js';
import { extractHeadings } from '../logic/headings.js';

export function initExportPdf() {
  register('export:pdf', async () => {
    await printInPlace(true);
  });

  register('file:print', async () => {
    await printInPlace(false);
  });
}

/**
 * Setzt ein Stylesheet aus flachen Regeln auf einen Bereich ein: jeder Selektor bekommt
 * das Praefix scope. Kommentare werden entfernt. (Nur fuer einfache Regeln ohne @-Bloecke.)
 */
export function scopeCss(css, scope) {
  return css
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/(^|\})\s*([^{}@]+)\{/g, (m, brace, selectors) => {
      const list = selectors.split(',').map(sel => `${scope} ${sel.trim()}`).join(', ');
      return `${brace}\n${list} {`;
    });
}

/**
 * Gestaltung fuer den Druck im selben Fenster: Auf dem Bildschirm bleibt der Druckbereich
 * unsichtbar; beim Drucken wird die Oberflaeche ausgeblendet und nur er gezeigt.
 */
export function buildInPageCss() {
  return `
@page { size: A4; margin: 0; }
#print-root { display: none; }
@media print {
  html, body { display: block !important; height: auto !important; overflow: visible !important;
    margin: 0 !important; padding: 0 !important; background: #fff !important; }
  body > *:not(#print-root) { display: none !important; }
  #print-root { display: block !important; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 11pt; color: #24292f; background: #fff; }
${hljsCss}
${scopeCss(BOX_CSS, '#print-root')}
${scopeCss(TYPO_CSS, '#print-root')}
}
`;
}

function removePrintRoot() {
  document.getElementById('print-root')?.remove();
  document.getElementById('print-style')?.remove();
}

function waitForImages(root, timeout = 3000) {
  const pending = [...root.querySelectorAll('img')].filter(img => !img.complete);
  if (!pending.length) return Promise.resolve();
  return Promise.race([
    Promise.all(pending.map(img => new Promise((resolve) => {
      img.addEventListener('load', resolve, { once: true });
      img.addEventListener('error', resolve, { once: true });
    }))),
    new Promise(resolve => setTimeout(resolve, timeout)),
  ]);
}

/**
 * Druckt im selben Fenster (ein zweites Fenster oeffnet die Desktop-App nicht): Die
 * formatierte Seite wird kurz ausgeblendet eingefuegt, das Druckfenster des Systems geht
 * auf ("Als PDF speichern" gibt es dort), danach wird zurueckgebaut.
 * includeToc: Export PDF mit Inhaltsverzeichnis, Drucken ohne.
 */
async function printInPlace(includeToc) {
  const content = await execute('editor:get-content');
  const tab = await execute('tabs:get-active');
  const title = tab?.name?.replace(/\.md$/i, '') || 'Dokument';
  const filename = tab?.name || 'Dokument.md';

  const previewEl = getPreviewElement();
  const bodyHtml = previewEl ? collectPreviewHtml(previewEl) : '';
  const headings = extractHeadings(content);
  const tocHtml = includeToc && headings.length > 0 ? buildTocHtml(headings) : '';

  removePrintRoot();
  const style = document.createElement('style');
  style.id = 'print-style';
  style.textContent = buildInPageCss();
  const root = document.createElement('div');
  root.id = 'print-root';
  root.innerHTML = `<header class="print-header"><span>${escapeHtml(title)}</span><span>${escapeHtml(filename)}</span></header>`
    + '<footer class="print-footer"><span></span><span></span></footer>'
    + `<main class="print-content">\n${tocHtml}${bodyHtml}\n</main>`;
  document.head.appendChild(style);
  document.body.appendChild(root);

  // Der Dateiname des PDF kommt vom Titel der Seite
  const oldTitle = document.title;
  document.title = title;
  const cleanup = () => {
    document.title = oldTitle;
    removePrintRoot();
  };
  window.addEventListener('afterprint', cleanup, { once: true });

  try {
    await waitForImages(root);
    // Schriften und Stile setzen lassen
    await new Promise(resolve => requestAnimationFrame(() => setTimeout(resolve, 150)));
    window.print();
  } catch (err) {
    window.removeEventListener('afterprint', cleanup);
    cleanup();
    throw err;
  }
}

function collectPreviewHtml(previewEl) {
  const clone = previewEl.cloneNode(true);

  // Checkboxen für Print deaktivieren (kein onClick mehr nötig)
  clone.querySelectorAll('input[type="checkbox"]').forEach(cb => {
    cb.removeAttribute('onclick');
    cb.setAttribute('disabled', '');
  });

  // Mermaid: Wenn noch nicht gerendert (nur Text), div-Inhalt beibehalten
  // Falls gerendert (SVG vorhanden), SVG bleibt durch cloneNode erhalten

  return clone.innerHTML;
}

export function buildTocHtml(headings) {
  if (!headings.length) return '';

  let html = '<nav class="toc" aria-label="Inhaltsverzeichnis">\n';
  html += '<p class="toc-title">Inhaltsverzeichnis</p>\n<ul class="toc-list">\n';

  for (const h of headings) {
    const indent = h.level - 1;
    const anchor = titleToAnchor(h.title);
    html += `<li class="toc-item toc-level-${h.level}" style="padding-left:${indent * 1.2}em">`;
    html += `<a href="#${anchor}">${escapeHtml(h.title)}</a></li>\n`;
  }

  html += '</ul>\n</nav>\n<hr class="toc-separator">\n';
  return html;
}

function titleToAnchor(title) {
  return title
    .toLowerCase()
    .replace(/\s+/g, '-')
    .replace(/[^a-z0-9\-äöüß]/g, '')
    .replace(/^-+|-+$/g, '');
}

function escapeHtml(s) {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

// ---------- Gestaltung (gemeinsam fuer das eigene Dokument und den Druck im Fenster) ----------

const BOX_CSS = `*, *::before, *::after { box-sizing: border-box; }`;

const PAGE_CSS = `/* Seitenformat */
@page {
  size: A4;
  margin: 0;
}

/* Seitenzahlen über CSS-Paged-Media (Firefox und headless Chrome) */
@page {
  @bottom-right {
    content: counter(page) " / " counter(pages);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 9pt;
    color: #666;
  }
  @top-right {
    content: string(doc-title);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
    font-size: 9pt;
    color: #666;
  }
}`;

const BASE_CSS = `html, body {
  margin: 0;
  padding: 0;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
  font-size: 11pt;
  color: #24292f;
  background: #fff;
}`;

const TYPO_CSS = `/* Kopfzeile — position:fixed wiederholt sich auf jeder Druckseite */
.print-header {
  position: fixed;
  top: 0; left: 0; right: 0;
  height: 1.4cm;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0 2.5cm;
  border-bottom: 1px solid #d0d7de;
  font-size: 9pt;
  color: #666;
  background: #fff;
  string-set: doc-title content();
}

/* Fußzeile */
.print-footer {
  position: fixed;
  bottom: 0; left: 0; right: 0;
  height: 1.4cm;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0 2.5cm;
  border-top: 1px solid #d0d7de;
  font-size: 9pt;
  color: #666;
  background: #fff;
}

/* Inhalt: Rand für Kopf- und Fusszeile */
.print-content {
  margin: 1.6cm 2.5cm 1.6cm 2.5cm;
  padding-top: 0.4cm;
  padding-bottom: 0.4cm;
}

/* Typografie */
h1, h2, h3, h4, h5, h6 {
  margin-top: 1.2em;
  margin-bottom: 0.4em;
  font-weight: 600;
  page-break-after: avoid;
}
h1 { font-size: 20pt; border-bottom: 1px solid #d0d7de; padding-bottom: 0.2em; }
h2 { font-size: 15pt; border-bottom: 1px solid #d0d7de; padding-bottom: 0.2em; }
h3 { font-size: 13pt; }
h4, h5, h6 { font-size: 11pt; }
p { margin: 0.3em 0 0.7em; line-height: 1.65; }
ul, ol { padding-left: 2em; margin: 0.3em 0; }
li { margin: 0.15em 0; line-height: 1.5; }

pre {
  background: #f6f8fa;
  padding: 10px 14px;
  border-radius: 4px;
  white-space: pre-wrap;
  word-break: break-all;
  page-break-inside: avoid;
  font-size: 9pt;
  line-height: 1.4;
}
code {
  background: #f6f8fa;
  padding: 0.1em 0.3em;
  border-radius: 2px;
  font-size: 9pt;
}
pre code { background: none; padding: 0; }

blockquote {
  border-left: 3px solid #d0d7de;
  margin: 0.5em 0;
  padding: 0.3em 1em;
  color: #57606a;
}
table {
  border-collapse: collapse;
  width: 100%;
  margin: 0.7em 0;
  page-break-inside: avoid;
  font-size: 10pt;
}
th, td {
  border: 1px solid #d0d7de;
  padding: 5px 10px;
  text-align: left;
}
th { background: #f6f8fa; font-weight: 600; }
img { max-width: 100%; page-break-inside: avoid; }
hr { border: none; border-top: 1px solid #d0d7de; margin: 1.2em 0; }
a { color: #0969da; }
input[type="checkbox"] { margin-right: 0.35em; }

.footnotes {
  border-top: 1px solid #d0d7de;
  margin-top: 1.5em;
  padding-top: 0.7em;
  font-size: 9pt;
}

/* Inhaltsverzeichnis */
.toc {
  margin-bottom: 1.5em;
  padding: 0.8em 1.2em;
  border: 1px solid #d0d7de;
  border-radius: 4px;
  page-break-inside: avoid;
  background: #fafafa;
}
.toc-title {
  margin: 0 0 0.6em;
  font-size: 12pt;
  font-weight: 600;
}
.toc-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.toc-item {
  margin: 0.2em 0;
}
.toc-item a {
  color: #24292f;
  text-decoration: none;
  font-size: 10pt;
}
.toc-separator {
  margin-bottom: 1.5em;
}

/* Mermaid-SVG */
.mermaid svg { max-width: 100%; height: auto; }

/* KaTeX-Anzeige */
.katex-display { margin: 0.8em 0; overflow-x: auto; }`;

const SCREEN_CSS = `@media screen {
  body {
    max-width: 800px;
    margin: 0 auto;
    padding: 2rem;
  }
  .print-header, .print-footer { display: none; }
  .print-content { margin: 0; padding: 0; }
}`;

export function buildPrintDocument(title, filename, bodyHtml, tocHtml) {
  return `<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<title>${escapeHtml(title)}</title>
<style>
${katexCss}
${hljsCss}

${BOX_CSS}

${PAGE_CSS}

${BASE_CSS}

${TYPO_CSS}

${SCREEN_CSS}
</style>
</head>
<body>
<header class="print-header">
  <span>${escapeHtml(title)}</span>
  <span>${escapeHtml(filename)}</span>
</header>
<footer class="print-footer">
  <span></span>
  <span></span>
</footer>
<main class="print-content">
${tocHtml}${bodyHtml}
</main>
</body>
</html>`;
}
