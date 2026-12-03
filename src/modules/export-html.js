import { register, execute } from '../command-bus.js';
import { renderMarkdown } from './renderer.js';

export function initExportHtml() {
  register('export:html', async () => {
    const content = await execute('editor:get-content');
    const tab = await execute('tabs:get-active');
    const title = tab?.name?.replace(/\.md$/i, '') || 'Dokument';
    const html = buildHtmlDocument(title, renderMarkdown(content));

    if (window.__TAURI_INTERNALS__) {
      await exportTauri(html, title);
    } else {
      exportBrowser(html, title);
    }
  });
}

function buildHtmlDocument(title, bodyHtml) {
  return `<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>${escapeHtml(title)}</title>
<style>
body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif; max-width: 800px; margin: 0 auto; padding: 2rem; line-height: 1.6; color: #24292f; }
h1, h2, h3, h4, h5, h6 { margin-top: 1.5em; margin-bottom: 0.5em; font-weight: 600; }
h1 { font-size: 2em; border-bottom: 1px solid #d0d7de; padding-bottom: 0.3em; }
h2 { font-size: 1.5em; border-bottom: 1px solid #d0d7de; padding-bottom: 0.3em; }
pre { background: #f6f8fa; padding: 16px; border-radius: 6px; overflow-x: auto; }
code { background: #f6f8fa; padding: 0.2em 0.4em; border-radius: 3px; font-size: 85%; }
pre code { background: none; padding: 0; }
blockquote { border-left: 4px solid #d0d7de; margin: 0; padding: 0 1em; color: #57606a; }
table { border-collapse: collapse; width: 100%; margin: 1em 0; }
th, td { border: 1px solid #d0d7de; padding: 8px 12px; text-align: left; }
th { background: #f6f8fa; font-weight: 600; }
img { max-width: 100%; }
hr { border: none; border-top: 1px solid #d0d7de; margin: 2em 0; }
input[type="checkbox"] { margin-right: 0.5em; }
.footnotes { border-top: 1px solid #d0d7de; margin-top: 2em; padding-top: 1em; font-size: 0.9em; }
@media (prefers-color-scheme: dark) {
  body { background: #0d1117; color: #e6edf3; }
  pre, code, th { background: #161b22; }
  blockquote, hr, h1, h2, table th, table td { border-color: #30363d; }
  blockquote { color: #8b949e; }
}
</style>
</head>
<body>
${bodyHtml}
</body>
</html>`;
}

function escapeHtml(str) {
  return str.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

async function exportTauri(html, title) {
  try {
    const { save } = await import(/* @vite-ignore */ '@tauri-apps/plugin-dialog');
    const { writeTextFile } = await import(/* @vite-ignore */ '@tauri-apps/plugin-fs');
    const path = await save({
      filters: [{ name: 'HTML', extensions: ['html'] }],
      defaultPath: title + '.html',
    });
    if (path) {
      await writeTextFile(path, html);
    }
  } catch {
    // Abgebrochen
  }
}

function exportBrowser(html, title) {
  const blob = new Blob([html], { type: 'text/html' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = title + '.html';
  a.click();
  URL.revokeObjectURL(url);
}
