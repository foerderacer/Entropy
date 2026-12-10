// Erzeugt ../crates/ui/vendor/ (wird mit ausgeliefert; Node ist zum Bauen der App nicht noetig).
import { build } from 'esbuild';
import fs from 'node:fs';
const out = '../crates/ui/vendor';
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const common = { bundle: true, minify: true, format: 'iife', target: ['es2021', 'chrome100', 'safari15'], legalComments: 'linked', logLevel: 'warning' };
await build({ ...common, entryPoints: ['src/core.js'], outfile: `${out}/core.js` });
await build({ ...common, entryPoints: ['src/mermaid.js'], outfile: `${out}/mermaid.js` });
await build({ ...common, entryPoints: ['src/pdfjs.js'], outfile: `${out}/pdfjs.js` });
await build({ bundle: true, minify: true, entryPoints: ['src/styles.css'], outfile: `${out}/styles.css`,
  loader: { '.woff2': 'file', '.woff': 'file', '.ttf': 'file' }, assetNames: 'fonts/[name]', logLevel: 'warning' });
// Fuer Export/Druck (export-pdf.js: helles Code-Thema und KaTeX-CSS als Text)
fs.copyFileSync('node_modules/highlight.js/styles/github.min.css', `${out}/hljs-github.min.css`);
fs.copyFileSync('node_modules/highlight.js/styles/github-dark.min.css', `${out}/hljs-github-dark.min.css`);
fs.copyFileSync('node_modules/katex/dist/katex.min.css', `${out}/katex.min.css`);
fs.copyFileSync('node_modules/pdfjs-dist/legacy/build/pdf.worker.min.mjs', `${out}/pdf.worker.min.mjs`);
console.log('vendor gebaut:', fs.readdirSync(out).join(', '));
