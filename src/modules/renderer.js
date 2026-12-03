import MarkdownIt from 'markdown-it';
import footnotePlugin from 'markdown-it-footnote';
import hljs from 'highlight.js/lib/core';
import javascript from 'highlight.js/lib/languages/javascript';
import python from 'highlight.js/lib/languages/python';
import css from 'highlight.js/lib/languages/css';
import xml from 'highlight.js/lib/languages/xml';
import json from 'highlight.js/lib/languages/json';
import bash from 'highlight.js/lib/languages/bash';
import typescript from 'highlight.js/lib/languages/typescript';
import markdown from 'highlight.js/lib/languages/markdown';
import rust from 'highlight.js/lib/languages/rust';
import sql from 'highlight.js/lib/languages/sql';
import yaml from 'highlight.js/lib/languages/yaml';
import java from 'highlight.js/lib/languages/java';
import csharp from 'highlight.js/lib/languages/csharp';
import cpp from 'highlight.js/lib/languages/cpp';
import go from 'highlight.js/lib/languages/go';
import 'highlight.js/styles/github-dark.min.css';
import 'katex/dist/katex.min.css';
import { register, execute } from '../command-bus.js';
import { getActiveArea, activeTabOf } from './area-registry.js';
import { sortAnchors } from '../logic/scroll-anchors.js';
import { katexPlugin } from '../logic/katex-plugin.js';
import { docDir, fileUrlToPath, BIG_DATA_URI, hashString, bigDataStore } from '../logic/image-paths.js';
import { applyLocalImages } from './local-images.js';

hljs.registerLanguage('javascript', javascript);
hljs.registerLanguage('js', javascript);
hljs.registerLanguage('python', python);
hljs.registerLanguage('py', python);
hljs.registerLanguage('css', css);
hljs.registerLanguage('html', xml);
hljs.registerLanguage('xml', xml);
hljs.registerLanguage('json', json);
hljs.registerLanguage('bash', bash);
hljs.registerLanguage('sh', bash);
hljs.registerLanguage('typescript', typescript);
hljs.registerLanguage('ts', typescript);
hljs.registerLanguage('markdown', markdown);
hljs.registerLanguage('md', markdown);
hljs.registerLanguage('rust', rust);
hljs.registerLanguage('rs', rust);
hljs.registerLanguage('sql', sql);
hljs.registerLanguage('yaml', yaml);
hljs.registerLanguage('yml', yaml);
hljs.registerLanguage('java', java);
hljs.registerLanguage('csharp', csharp);
hljs.registerLanguage('cs', csharp);
hljs.registerLanguage('cpp', cpp);
hljs.registerLanguage('c', cpp);
hljs.registerLanguage('go', go);

let md;

// Vorschau: Bildquellen, die der Browser nicht selbst laden kann (lokale Dateien,
// file:-URLs, grosse data:-URIs), werden nicht als src ausgegeben. Stattdessen
// traegt das <img> data-entropy-src bzw. data-entropy-data; local-images.js
// liefert danach das Bild (als Blob), ohne dass die Markdown-Datei angefasst wird.
function markPreviewImage(token) {
  const src = token.attrGet('src') || '';
  const drop = () => { token.attrs = token.attrs.filter(a => a[0] !== 'src'); };
  if (/^data:/i.test(src)) {
    if (src.length < BIG_DATA_URI) return;
    const id = hashString(src);
    bigDataStore.set(id, src);
    token.attrSet('data-entropy-data', id);
    drop();
    return;
  }
  if (/^(https?:)?\/\//i.test(src) || /^blob:/i.test(src)) return;
  token.attrSet('data-entropy-src', src);
  drop();
}

function createRenderer() {
  const instance = new MarkdownIt({
    html: true,
    linkify: true,
    typographer: false,
    breaks: false,
    highlight: (str, lang) => {
      if (lang && hljs.getLanguage(lang)) {
        try {
          return hljs.highlight(str, { language: lang }).value;
        } catch { /* fallback */ }
      }
      return '';
    },
  });

  instance.enable('table');
  instance.use(footnotePlugin);

  instance.use(katexPlugin);
  instance.validateLink = validateLink;

  const defaultFence = instance.renderer.rules.fence ||
    function (tokens, idx, options, env, self) {
      return self.renderToken(tokens, idx, options);
    };

  instance.renderer.rules.fence = (tokens, idx, options, env, self) => {
    const token = tokens[idx];
    if (token.map) {
      token.attrSet('data-line-start', String(token.map[0]));
      token.attrSet('data-line-end', String(token.map[1]));
    }

    if (token.info?.trim() === 'mermaid') {
      const lineAttrs = token.map
        ? ` data-line-start="${token.map[0]}" data-line-end="${token.map[1]}"`
        : '';
      return `<div class="mermaid"${lineAttrs}>${instance.utils.escapeHtml(token.content)}</div>\n`;
    }

    return defaultFence(tokens, idx, options, env, self);
  };

  // Ueberschriften-IDs (GitHub-Stil), damit Anker-Links eines Inhaltsverzeichnisses greifen
  instance.core.ruler.push('heading_ids', (state) => {
    const used = new Map();
    const tokens = state.tokens;
    for (let i = 0; i < tokens.length; i++) {
      if (tokens[i].type !== 'heading_open') continue;
      const text = tokens[i + 1]?.content || '';
      const base = slugify(text);
      const n = used.get(base) || 0;
      used.set(base, n + 1);
      tokens[i].attrSet('id', n ? `${base}-${n}` : base);
    }
  });

  addDataLineRule(instance, 'paragraph_open');
  addDataLineRule(instance, 'heading_open');
  addDataLineRule(instance, 'blockquote_open');
  addDataLineRule(instance, 'bullet_list_open');
  addDataLineRule(instance, 'ordered_list_open');
  addDataLineRule(instance, 'list_item_open');
  addDataLineRule(instance, 'table_open');
  addDataLineRule(instance, 'hr');
  addDataLineRule(instance, 'html_block');

  const defaultImage = instance.renderer.rules.image ||
    function (tokens, idx, options, env, self) {
      return self.renderToken(tokens, idx, options);
    };
  instance.renderer.rules.image = (tokens, idx, options, env, self) => {
    const token = tokens[idx];
    if (env._parentMap) {
      token.attrSet('data-line-start', String(env._parentMap[0]));
      token.attrSet('data-line-end', String(env._parentMap[1]));
    }
    if (env.preview) markPreviewImage(token);
    return defaultImage(tokens, idx, options, env, self);
  };

  addCheckboxPlugin(instance);

  return instance;
}

// Erlaubt gegenueber markdown-it zusaetzlich file:-Links (lokale Bilder) und
// data:image/*-Quellen; blockiert weiterhin javascript:, vbscript: und
// sonstige data:-Inhalte.
const GOOD_DATA = /^data:image\/(png|jpe?g|gif|webp|bmp|avif|x-icon)[;,]/i;
export function validateLink(url) {
  const s = String(url).trim();
  if (/^(javascript|vbscript):/i.test(s)) return false;
  if (/^data:/i.test(s)) return GOOD_DATA.test(s);
  return true;
}

export function slugify(text) {
  return text
    .toLowerCase()
    .replace(/[`*_~]/g, '')
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .trim()
    .replace(/\s/g, '-');
}

function handleAnchorClick(event) {
  const a = event.target.closest?.('a[href^="#"]');
  if (!a) return;
  const previewEl = event.currentTarget;
  event.preventDefault();
  let id = a.getAttribute('href').slice(1);
  try { id = decodeURIComponent(id); } catch { /* unveraendert lassen */ }
  const target = id && (previewEl.querySelector(`[id="${CSS.escape(id)}"]`)
    || previewEl.querySelector(`[id="${CSS.escape(slugify(id))}"]`));
  if (target) target.scrollIntoView({ block: 'start' });
}

// file:-Links duerfen das App-Fenster nicht wegnavigieren; sie werden in Entropy geoeffnet.
function handleFileLinkClick(event) {
  const a = event.target.closest?.('a[href^="file:"]');
  if (!a) return;
  event.preventDefault();
  const href = a.getAttribute('href');
  const r = fileUrlToPath(href);
  if (r.path) execute('files:open', r.path).catch(() => {});
}

function addDataLineRule(instance, ruleName) {
  const original = instance.renderer.rules[ruleName] ||
    function (tokens, idx, options, env, self) {
      return self.renderToken(tokens, idx, options);
    };

  instance.renderer.rules[ruleName] = (tokens, idx, options, env, self) => {
    const token = tokens[idx];
    if (token.map) {
      token.attrSet('data-line-start', String(token.map[0]));
      token.attrSet('data-line-end', String(token.map[1]));
      if (ruleName === 'paragraph_open') {
        env._parentMap = token.map;
      }
    }
    return original(tokens, idx, options, env, self);
  };
}

function addCheckboxPlugin(instance) {
  instance.core.ruler.after('inline', 'checkbox', (state) => {
    const tokens = state.tokens;
    const lines = state.src.split('\n');

    for (let i = 0; i < tokens.length; i++) {
      if (tokens[i].type !== 'list_item_open') continue;

      const lineStart = tokens[i].map ? tokens[i].map[0] : -1;
      if (lineStart < 0 || lineStart >= lines.length) continue;

      const srcLine = lines[lineStart];
      const cbMatch = /^\s*[-*+]\s+\[([ xX])\]/.exec(srcLine);
      if (!cbMatch) continue;

      const checked = cbMatch[1] !== ' ';

      const inlineIdx = i + 1;
      if (inlineIdx >= tokens.length) continue;

      let inline = tokens[inlineIdx];
      if (inline.type === 'paragraph_open') {
        if (inlineIdx + 1 < tokens.length && tokens[inlineIdx + 1].type === 'inline') {
          inline = tokens[inlineIdx + 1];
        } else {
          continue;
        }
      }

      if (inline.type !== 'inline' || !inline.children) continue;

      const first = inline.children[0];
      if (!first) continue;
      if (first.type === 'text') {
        first.content = first.content.replace(/^\[([ xX])\]\s*/, '');
      }

      const cbToken = new state.Token('checkbox_input', 'input', 0);
      cbToken.attrSet('type', 'checkbox');
      cbToken.attrSet('data-checkbox-line', String(lineStart));
      if (checked) cbToken.attrSet('checked', '');

      inline.children.unshift(cbToken);
    }
  });

  instance.renderer.rules.checkbox_input = (tokens, idx) => {
    const token = tokens[idx];
    const line = token.attrGet('data-checkbox-line');
    const checked = token.attrGet('checked') !== null;
    return `<input type="checkbox" data-checkbox-line="${line}" ${checked ? 'checked' : ''} />`;
  };
}

/** options.preview: Bildquellen fuer den lokalen Loader vorbereiten (nur in der Vorschau). */
export function renderMarkdown(source, options = {}) {
  if (!md) md = createRenderer();
  if (options.preview) bigDataStore.clear();
  return md.render(source, { preview: !!options.preview });
}

let mermaidSandbox = null;

function getMermaidSandbox() {
  if (!mermaidSandbox || !document.body.contains(mermaidSandbox)) {
    mermaidSandbox = document.createElement('div');
    mermaidSandbox.id = 'mermaid-sandbox';
    mermaidSandbox.style.cssText = 'position:fixed;left:-9999px;top:-9999px;width:1px;height:1px;overflow:hidden;';
    document.body.appendChild(mermaidSandbox);
  }
  return mermaidSandbox;
}

// Fertige Diagramme, ueber ihren Quelltext wiedererkannt (je Thema). Unveraenderte
// Diagramme werden sofort aus dem Speicher gesetzt und nicht neu gezeichnet.
const MAX_DIAGRAMS = 60;
const diagramCache = new Map();
let mermaidLib = null;
let mermaidTheme = null;

function currentMermaidTheme() {
  return document.documentElement.getAttribute('data-theme') === 'light'
    ? 'default'
    : (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'default');
}

async function getMermaid() {
  if (!mermaidLib) mermaidLib = (await import('mermaid')).default;
  const theme = currentMermaidTheme();
  if (theme !== mermaidTheme) {
    mermaidLib.initialize({ startOnLoad: false, theme, securityLevel: 'strict' });
    mermaidTheme = theme;
    diagramCache.clear();
  }
  return mermaidLib;
}

function rememberDiagram(key, svg) {
  diagramCache.delete(key);
  diagramCache.set(key, svg);
  while (diagramCache.size > MAX_DIAGRAMS) diagramCache.delete(diagramCache.keys().next().value);
}

async function renderMermaidBlocks(container) {
  const blocks = [...container.querySelectorAll('.mermaid')];
  if (!blocks.length) return;
  const theme = currentMermaidTheme();
  const open = [];
  for (const block of blocks) {
    const cached = theme === mermaidTheme ? diagramCache.get(block.textContent) : null;
    if (cached) block.innerHTML = cached;
    else open.push(block);
  }
  if (!open.length) return;

  try {
    const mermaid = await getMermaid();
    const sandbox = getMermaidSandbox();
    for (const block of open) {
      if (!block.isConnected) continue;
      const source = block.textContent;
      const id = 'mermaid-' + Math.random().toString(36).slice(2, 8);
      try {
        const { svg } = await mermaid.render(id, source, sandbox);
        rememberDiagram(source, svg);
        if (block.isConnected) block.innerHTML = svg;
      } catch {
        block.innerHTML = `<pre style="color:red;">Mermaid-Fehler</pre>`;
      }
    }
  } catch {
    // Mermaid nicht verfuegbar
  }
}

/** Zeilenanker der Vorschau: [{ el, start, end }] in Dokumentreihenfolge. */
function buildAnchors(previewEl) {
  const out = [];
  for (const el of previewEl.querySelectorAll('[data-line-start]')) {
    const start = parseInt(el.getAttribute('data-line-start'), 10);
    const end = parseInt(el.getAttribute('data-line-end') || start, 10);
    if (Number.isFinite(start)) out.push({ el, start, end: Number.isFinite(end) ? end : start });
  }
  return sortAnchors(out);
}

/**
 * Vorschau eines Datei-Bereichs. render() baut die Vorschau neu auf und
 * aktualisiert danach lokale Bilder, Diagramme und die Zeilenanker.
 */
export function createPreview(area) {
  const previewEl = area.previewPane;

  previewEl.addEventListener('click', (event) => {
    const cb = event.target;
    if (cb.tagName !== 'INPUT' || cb.type !== 'checkbox' || !cb.hasAttribute('data-checkbox-line')) return;
    event.preventDefault();
    const line = parseInt(cb.getAttribute('data-checkbox-line'), 10);
    area.toggleCheckbox?.(line);
  });
  previewEl.addEventListener('click', handleAnchorClick);
  previewEl.addEventListener('click', handleFileLinkClick);
  // Linksklick setzt den Cursor im Editor an die Stelle (Zeile des Blocks). Ausnahmen:
  // Kontrollkaestchen (schalten nur um) und Links; auch nicht bei markiertem Text.
  previewEl.addEventListener('click', (event) => {
    if (event.button !== 0 || event.defaultPrevented) return;
    const t = event.target;
    if (!t?.closest || t.closest('a') || t.tagName === 'INPUT') return;
    if (window.getSelection?.()?.toString()) return;
    const block = t.closest('[data-line-start]');
    if (!block || !previewEl.contains(block)) return;
    const line = parseInt(block.getAttribute('data-line-start'), 10);
    if (Number.isFinite(line)) area.placeCursorAtLine?.(line);
  });

  area.anchors = [];
  area.renderPreview = async (source, tab) => {
    previewEl.innerHTML = renderMarkdown(source, { preview: true });
    area.anchors = buildAnchors(previewEl);
    applyLocalImages(previewEl, docDir(tab?.meta?.path));
    await renderMermaidBlocks(previewEl);
    area.anchors = buildAnchors(previewEl);
  };
}

export function getPreviewElement() {
  return getActiveArea()?.previewPane || null;
}

export function registerPreviewCommands() {
  // Gibt es fuer andere Module weiterhin: rendert in den aktiven Bereich.
  register('preview:render', async (source) => {
    const area = getActiveArea();
    if (area) await area.renderPreview(source, activeTabOf(area));
  });
}
