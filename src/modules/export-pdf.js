import katexCss from 'katex/dist/katex.min.css?inline';
import hljsCss from 'highlight.js/styles/github.min.css?inline';
import { register, execute } from '../command-bus.js';
import { getPreviewElement } from './renderer.js';
import { extractHeadings } from '../logic/headings.js';

export function initExportPdf() {
  register('export:pdf', async () => {
    await openPrintWindow(true);
  });

  register('file:print', async () => {
    await openPrintWindow(false);
  });
}

async function openPrintWindow(includeToc) {
  const content = await execute('editor:get-content');
  const tab = await execute('tabs:get-active');
  const title = tab?.name?.replace(/\.md$/i, '') || 'Dokument';
  const filename = tab?.name || 'Dokument.md';

  const previewEl = getPreviewElement();
  const bodyHtml = previewEl ? collectPreviewHtml(previewEl) : '';

  const headings = extractHeadings(content);
  const tocHtml = includeToc && headings.length > 0 ? buildTocHtml(headings) : '';

  const html = buildPrintDocument(title, filename, bodyHtml, tocHtml);

  const blob = new Blob([html], { type: 'text/html;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const win = window.open(url, '_blank');

  if (win) {
    win.addEventListener('load', () => {
      // Verzögerung damit Schriften und Stile geladen sind
      setTimeout(() => {
        win.print();
        win.addEventListener('afterprint', () => {
          win.close();
          URL.revokeObjectURL(url);
        });
      }, 400);
    });
  } else {
    URL.revokeObjectURL(url);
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

export function buildPrintDocument(title, filename, bodyHtml, tocHtml) {
  return `<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<title>${escapeHtml(title)}</title>
<style>
${katexCss}
${hljsCss}

*, *::before, *::after { box-sizing: border-box; }

/* Seitenformat */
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
}

html, body {
  margin: 0;
  padding: 0;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
  font-size: 11pt;
  color: #24292f;
  background: #fff;
}

/* Kopfzeile — position:fixed wiederholt sich auf jeder Druckseite */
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
.katex-display { margin: 0.8em 0; overflow-x: auto; }

@media screen {
  body {
    max-width: 800px;
    margin: 0 auto;
    padding: 2rem;
  }
  .print-header, .print-footer { display: none; }
  .print-content { margin: 0; padding: 0; }
}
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
