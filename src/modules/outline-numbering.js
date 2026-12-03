import { register, execute } from '../command-bus.js';
import { getSetting, setSetting } from './settings.js';
import { getEditorView } from './editor.js';

// --- Pure logic (exported for tests) ---

export function detectNumericPrefix(line) {
  const m = line.match(/^(\s*)((?:\d+\.)+)\s/);
  if (!m) return null;
  return { indent: m[1], prefix: m[2] };
}

export function incrementNumericPrefix(prefix) {
  const clean = prefix.endsWith('.') ? prefix.slice(0, -1) : prefix;
  const parts = clean.split('.');
  parts[parts.length - 1] = String(Number(parts[parts.length - 1]) + 1);
  return parts.join('.') + '.';
}

export function deepenNumericPrefix(prefix) {
  return prefix + '1.';
}

export function shallowNumericPrefix(prefix) {
  const clean = prefix.endsWith('.') ? prefix.slice(0, -1) : prefix;
  const parts = clean.split('.');
  if (parts.length <= 1) return null;
  parts.pop();
  return parts.join('.') + '.';
}

export function buildNumericLinePrefix(prefix) {
  return prefix + ' ';
}

const ROMAN_UPPER = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];
const ALPHA_LOWER = 'abcdefghijklmnopqrstuvwxyz';

export function detectMixedPrefix(line) {
  const m1 = line.match(/^(\s*)(\d+)\.\s/);
  if (m1) return { indent: m1[1], prefix: m1[2] + '.', type: 'numeric' };
  const m2 = line.match(/^(\s+)([a-z])\)\s/);
  if (m2) return { indent: m2[1], prefix: m2[2] + ')', type: 'alpha' };
  const m3 = line.match(/^(\s{4,})(i{1,3}|iv|vi{0,3}|ix)\.\s/i);
  if (m3) return { indent: m3[1], prefix: m3[2].toLowerCase() + '.', type: 'roman' };
  return null;
}

export function incrementMixedPrefix(prefix, type) {
  if (type === 'numeric') {
    const n = parseInt(prefix, 10);
    return (n + 1) + '.';
  }
  if (type === 'alpha') {
    const ch = prefix[0];
    const idx = ALPHA_LOWER.indexOf(ch);
    return (idx >= 0 && idx < ALPHA_LOWER.length - 1 ? ALPHA_LOWER[idx + 1] : ch) + ')';
  }
  if (type === 'roman') {
    const val = prefix.replace('.', '').toLowerCase();
    const idx = ROMAN_UPPER.map(r => r.toLowerCase()).indexOf(val);
    const next = idx >= 0 && idx < ROMAN_UPPER.length - 1 ? ROMAN_UPPER[idx + 1].toLowerCase() : val;
    return next + '.';
  }
  return prefix;
}

// --- Module state ---

let outlineActive = false;
let outlineSchema = 'numeric';
let outlineBtn = null;

export function initOutlineNumbering() {
  outlineActive = getSetting('outlineActive') || false;
  outlineSchema = getSetting('outlineSchema') || 'numeric';

  register('outline:toggle', () => {
    outlineActive = !outlineActive;
    setSetting('outlineActive', outlineActive);
    updateButtonState();
  });

  register('outline:set-schema', (schema) => {
    outlineSchema = schema;
    setSetting('outlineSchema', schema);
    if (schema !== 'none') {
      outlineActive = true;
      setSetting('outlineActive', true);
    }
    updateButtonState();
  });

  register('outline:get-state', () => ({ active: outlineActive, schema: outlineSchema }));

  document.addEventListener('DOMContentLoaded', () => {
    addOutlineToolbarButton();
    hookEditorKeydown();
  });

  if (document.readyState !== 'loading') {
    addOutlineToolbarButton();
    hookEditorKeydown();
  }
}

function updateButtonState() {
  if (outlineBtn) {
    outlineBtn.classList.toggle('active', outlineActive && outlineSchema !== 'none');
  }
  const sbOutline = document.getElementById('sb-outline');
  if (sbOutline) {
    sbOutline.classList.toggle('active', outlineActive && outlineSchema !== 'none');
  }
}

function addOutlineToolbarButton() {
  const toolbar = document.getElementById('icon-toolbar');
  if (!toolbar || document.getElementById('outline-schema-btn')) return;

  outlineBtn = document.createElement('button');
  outlineBtn.id = 'outline-schema-btn';
  outlineBtn.className = 'icon-toolbar-btn' + (outlineActive ? ' active' : '');
  outlineBtn.title = 'Nummerierungsschema';
  outlineBtn.textContent = '1.1';
  outlineBtn.addEventListener('click', (e) => {
    e.stopPropagation();
    showSchemaMenu(outlineBtn);
  });
  toolbar.appendChild(outlineBtn);
}

function showSchemaMenu(anchor) {
  const existing = document.getElementById('outline-schema-menu');
  if (existing) { existing.remove(); return; }

  const menu = document.createElement('div');
  menu.id = 'outline-schema-menu';
  menu.className = 'dropdown-menu';
  menu.style.cssText = 'position:absolute;z-index:1000;background:var(--bg);border:1px solid var(--border);border-radius:4px;box-shadow:0 4px 12px rgba(0,0,0,.3);min-width:180px;';

  const schemas = [
    { id: 'numeric', label: 'Numerisch: 1. / 1.1 / 1.1.1' },
    { id: 'mixed', label: 'Gemischt: 1. / a) / i)' },
    { id: 'roman', label: 'Roemisch: I. / A. / 1.' },
    { id: 'none', label: 'Aus' },
  ];

  schemas.forEach(s => {
    const item = document.createElement('div');
    item.className = 'dropdown-item';
    item.textContent = s.label;
    item.style.cssText = 'padding:8px 14px;cursor:pointer;font-size:13px;';
    if (outlineSchema === s.id) item.style.fontWeight = 'bold';
    item.addEventListener('mouseenter', () => item.style.background = 'var(--bg-secondary)');
    item.addEventListener('mouseleave', () => item.style.background = '');
    item.addEventListener('click', () => {
      execute('outline:set-schema', s.id);
      menu.remove();
    });
    menu.appendChild(item);
  });

  const rect = anchor.getBoundingClientRect();
  menu.style.top = (rect.bottom + window.scrollY + 2) + 'px';
  menu.style.left = (rect.left + window.scrollX) + 'px';
  document.body.appendChild(menu);

  const closeMenu = (e) => {
    if (!menu.contains(e.target) && e.target !== anchor) {
      menu.remove();
      document.removeEventListener('click', closeMenu);
    }
  };
  setTimeout(() => document.addEventListener('click', closeMenu), 0);
}

function hookEditorKeydown() {
  const editorPane = document.getElementById('editor-pane');
  if (!editorPane) return;

  editorPane.addEventListener('keydown', handleEditorKeydown, true);
}

function handleEditorKeydown(e) {
  if (!outlineActive || outlineSchema === 'none') return;

  const view = getEditorViewSafe();
  if (!view) return;

  const state = view.state;
  const sel = state.selection.main;
  const lineObj = state.doc.lineAt(sel.head);
  const lineText = lineObj.text;

  if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey) {
    if (outlineSchema === 'numeric') {
      const parsed = detectNumericPrefix(lineText);
      if (parsed && sel.head === lineObj.to) {
        e.preventDefault();
        e.stopPropagation();
        const nextPrefix = buildNumericLinePrefix(incrementNumericPrefix(parsed.prefix));
        const indent = parsed.indent;
        view.dispatch({
          changes: { from: sel.head, to: sel.head, insert: '\n' + indent + nextPrefix },
          selection: { anchor: sel.head + 1 + indent.length + nextPrefix.length },
        });
      }
    }
    return;
  }

  if (e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.metaKey) {
    if (outlineSchema === 'numeric') {
      const parsed = detectNumericPrefix(lineText);
      if (parsed) {
        e.preventDefault();
        e.stopPropagation();
        const deeper = deepenNumericPrefix(parsed.prefix);
        const newText = parsed.indent + '  ' + buildNumericLinePrefix(deeper);
        const rest = lineText.slice(parsed.indent.length + parsed.prefix.length + 1);
        const fullNew = newText + rest;
        view.dispatch({
          changes: { from: lineObj.from, to: lineObj.to, insert: fullNew },
          selection: { anchor: lineObj.from + fullNew.length },
        });
      }
    }
    return;
  }

  if (e.key === 'Tab' && e.shiftKey && !e.ctrlKey && !e.metaKey) {
    if (outlineSchema === 'numeric') {
      const parsed = detectNumericPrefix(lineText);
      if (parsed) {
        const shallower = shallowNumericPrefix(parsed.prefix);
        if (shallower !== null) {
          e.preventDefault();
          e.stopPropagation();
          const newIndent = parsed.indent.slice(0, Math.max(0, parsed.indent.length - 2));
          const newText = newIndent + buildNumericLinePrefix(shallower);
          const rest = lineText.slice(parsed.indent.length + parsed.prefix.length + 1);
          const fullNew = newText + rest;
          view.dispatch({
            changes: { from: lineObj.from, to: lineObj.to, insert: fullNew },
            selection: { anchor: lineObj.from + fullNew.length },
          });
        }
      }
    }
    return;
  }

  if (e.key === 'Backspace' && !e.shiftKey && !e.ctrlKey && !e.metaKey) {
    if (outlineSchema === 'numeric') {
      const parsed = detectNumericPrefix(lineText);
      if (parsed) {
        const prefixEnd = lineObj.from + parsed.indent.length + parsed.prefix.length + 1;
        if (sel.head === lineObj.from || sel.head === lineObj.from + parsed.indent.length) {
          e.preventDefault();
          e.stopPropagation();
          const rest = lineText.slice(parsed.indent.length + parsed.prefix.length + 1);
          view.dispatch({
            changes: { from: lineObj.from, to: lineObj.to, insert: parsed.indent + rest },
            selection: { anchor: lineObj.from + parsed.indent.length },
          });
        }
      }
    }
  }
}

function getEditorViewSafe() {
  try {
    return getEditorView?.();
  } catch {
    return null;
  }
}
