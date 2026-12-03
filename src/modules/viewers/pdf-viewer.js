// PDF-Reader auf Basis von pdf.js: Seiten werden erst gezeichnet, wenn sie
// sichtbar werden. Text ist markierbar; Suche markiert Treffer.

import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export class PdfViewer {
  constructor(host, opts = {}) {
    this.host = host;
    this.opts = opts;
    this.scale = 1;
    this.fitWidth = false;
    this.pages = [];
    this.query = '';
    this.matches = [];
    this.matchIndex = -1;
    this.build();
  }

  build() {
    const root = el('div', 'pdf-viewer');
    const tb = el('div', 'sheet-toolbar pdf-toolbar');
    const btn = (label, title, fn) => {
      const b = el('button', 'sheet-btn', label);
      b.title = title;
      b.addEventListener('click', fn);
      tb.appendChild(b);
      return b;
    };
    btn('◀', 'Vorherige Seite', () => this.goTo(this.currentPage() - 1));
    this.pageInput = el('input', 'pdf-page-input');
    this.pageInput.addEventListener('keydown', (e) => { if (e.key === 'Enter') this.goTo(parseInt(this.pageInput.value, 10)); });
    this.pageCount = el('span', 'pdf-page-count');
    tb.append(this.pageInput, this.pageCount);
    btn('▶', 'Naechste Seite', () => this.goTo(this.currentPage() + 1));
    tb.appendChild(el('span', 'sheet-sep'));
    btn('Breite', 'Zoom des Bereichs an die Fensterbreite anpassen (Zoom: Fussleiste oder Strg+Mausrad)', () => this.fitZoom());
    tb.appendChild(el('span', 'sheet-sep'));
    this.searchInput = el('input', 'pdf-search');
    this.searchInput.placeholder = 'Im PDF suchen';
    this.searchInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') this.search(this.searchInput.value, e.shiftKey ? -1 : 1);
    });
    tb.appendChild(this.searchInput);
    btn('↓', 'Naechster Treffer', () => this.search(this.searchInput.value, 1));
    btn('↑', 'Vorheriger Treffer', () => this.search(this.searchInput.value, -1));
    this.searchInfo = el('span', 'sheet-search-info');
    tb.appendChild(this.searchInfo);
    root.appendChild(tb);

    this.scrollEl = el('div', 'pdf-scroll');
    this.pagesEl = el('div', 'pdf-pages');
    this.scrollEl.appendChild(this.pagesEl);
    root.appendChild(this.scrollEl);
    this.host.appendChild(root);
    this.root = root;

    this.scrollEl.addEventListener('scroll', () => this.updatePageInput());
    this.root.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        e.stopPropagation();
        this.searchInput.focus();
        this.searchInput.select();
      }
    });
    this.root.tabIndex = 0;
    this.observer = new IntersectionObserver((entries) => {
      for (const en of entries) if (en.isIntersecting) this.renderPage(en.target._pageIndex);
    }, { root: this.scrollEl, rootMargin: '600px 0px' });
    this.resizeObs = new ResizeObserver(() => { if (this.fitWidth) this.applyFit(); });
    this.resizeObs.observe(this.scrollEl);
  }

  async load(bytes) {
    const keepPage = this.doc ? this.currentPage() : 1;
    if (this.doc) await this.doc.destroy();
    // pdf.js uebernimmt den Puffer; daher eine Kopie uebergeben.
    this.doc = await pdfjs.getDocument({ data: bytes.slice(), isEvalSupported: false }).promise;
    this.textCache = new Map();
    this.pagesEl.textContent = '';
    this.pages = [];
    const first = await this.doc.getPage(1);
    this.baseSize = first.getViewport({ scale: 1 });
    for (let i = 0; i < this.doc.numPages; i++) {
      const wrap = el('div', 'pdf-page');
      wrap._pageIndex = i;
      this.pagesEl.appendChild(wrap);
      this.pages.push({ wrap, rendered: 0, task: null });
      this.observer.observe(wrap);
    }
    this.pageCount.textContent = '/ ' + this.doc.numPages;
    if (this.fitWidth) this.applyFit(); else this.setScale(this.scale);
    if (keepPage > 1) this.goTo(keepPage);
    this.updatePageInput();
  }

  applyFit() {
    if (!this.baseSize) return;
    const w = this.scrollEl.clientWidth - 40;
    if (w > 100) this.setScale(w / this.baseSize.width, true);
  }

  /** "Breite": setzt den Zoom des Bereichs einmalig auf die passende Groesse (50-200 %). */
  fitZoom() {
    if (!this.baseSize) return;
    const w = this.scrollEl.clientWidth - 40;
    if (w <= 100) return;
    this.opts.onFitZoom?.(Math.round((w / this.baseSize.width) * 100));
  }

  /** Zoom kommt vom Datei-Bereich; 100 % ist die Originalgroesse. */
  setZoomPercent(pct, rescale = true) {
    const scale = pct / 100;
    if (Math.abs(scale - this.scale) < 0.001) return;
    if (this.baseSize && rescale) this.setScale(scale);
    else this.scale = scale;
  }

  setScale(s, keepFit = false) {
    if (!keepFit) this.fitWidth = false;
    this.scale = Math.min(5, Math.max(0.25, s));
    const page = this.currentPage();
    for (const p of this.pages) {
      p.wrap.style.width = this.baseSize.width * this.scale + 'px';
      p.wrap.style.height = this.baseSize.height * this.scale + 'px';
      p.rendered = 0;
      p.wrap.textContent = '';
    }
    this.goTo(page, true);
    // sichtbare Seiten neu zeichnen
    for (const p of this.pages) { this.observer.unobserve(p.wrap); this.observer.observe(p.wrap); }
  }

  async renderPage(i) {
    const p = this.pages[i];
    if (!p || p.rendered === this.scale) return;
    const scale = this.scale;
    p.rendered = scale;
    const page = await this.doc.getPage(i + 1);
    const vp = page.getViewport({ scale });
    const ratio = window.devicePixelRatio || 1;
    const canvas = el('canvas');
    canvas.width = Math.floor(vp.width * ratio);
    canvas.height = Math.floor(vp.height * ratio);
    canvas.style.width = vp.width + 'px';
    canvas.style.height = vp.height + 'px';
    p.wrap.style.width = vp.width + 'px';
    p.wrap.style.height = vp.height + 'px';
    const textDiv = el('div', 'textLayer');
    textDiv.style.setProperty('--scale-factor', String(scale));
    textDiv.style.setProperty('--total-scale-factor', String(scale));
    try {
      if (p.task) p.task.cancel();
      p.task = page.render({ canvasContext: canvas.getContext('2d'), viewport: vp, transform: ratio !== 1 ? [ratio, 0, 0, ratio, 0, 0] : null });
      await p.task.promise;
    } catch {
      return; // abgebrochen
    }
    if (p.rendered !== scale) return;
    p.wrap.textContent = '';
    p.wrap.append(canvas, textDiv);
    const textContent = await page.getTextContent();
    const tl = new pdfjs.TextLayer({ textContentSource: textContent, container: textDiv, viewport: vp });
    await tl.render();
    this.highlight(i);
  }

  currentPage() {
    const top = this.scrollEl.scrollTop + 10;
    for (let i = 0; i < this.pages.length; i++) {
      const w = this.pages[i].wrap;
      if (w.offsetTop + w.offsetHeight > top) return i + 1;
    }
    return 1;
  }

  updatePageInput() {
    if (document.activeElement !== this.pageInput) this.pageInput.value = String(this.currentPage());
  }

  goTo(n, instant) {
    if (!this.pages.length || Number.isNaN(n)) return;
    const i = Math.min(this.pages.length, Math.max(1, n)) - 1;
    this.scrollEl.scrollTo({ top: this.pages[i].wrap.offsetTop - 8, behavior: instant ? 'instant' : 'auto' });
    this.updatePageInput();
  }

  async pageText(i) {
    if (!this.textCache.has(i)) {
      const page = await this.doc.getPage(i + 1);
      const tc = await page.getTextContent();
      this.textCache.set(i, tc.items.map(it => it.str || '').join(' ').toLowerCase());
    }
    return this.textCache.get(i);
  }

  async search(q, dir) {
    q = q.trim().toLowerCase();
    if (!q || !this.doc) return;
    if (q !== this.query) {
      this.query = q;
      this.matches = [];
      for (let i = 0; i < this.pages.length; i++) {
        const t = await this.pageText(i);
        let from = 0, idx;
        while ((idx = t.indexOf(q, from)) >= 0) { this.matches.push(i); from = idx + q.length; }
      }
      this.matchIndex = -1;
      this.pages.forEach((_, i) => this.highlight(i));
    }
    if (!this.matches.length) { this.searchInfo.textContent = 'Nicht gefunden'; return; }
    this.matchIndex = (this.matchIndex + dir + this.matches.length) % this.matches.length;
    this.searchInfo.textContent = `${this.matchIndex + 1} / ${this.matches.length}`;
    this.goTo(this.matches[this.matchIndex] + 1);
  }

  highlight(i) {
    const spans = this.pages[i]?.wrap.querySelectorAll('.textLayer span') || [];
    for (const s of spans) {
      s.classList.toggle('pdf-hit', !!this.query && s.textContent.toLowerCase().includes(this.query));
    }
  }

  destroy() {
    this.observer.disconnect();
    this.resizeObs.disconnect();
    this.doc?.destroy();
    this.root.remove();
  }
}
