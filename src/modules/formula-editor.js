import { register, execute } from '../command-bus.js';
import katex from 'katex';

const CATEGORIES = [
  {
    id: 'greek', label: 'Griechisch',
    symbols: [
      { d: 'α', l: '\\alpha' }, { d: 'β', l: '\\beta' }, { d: 'γ', l: '\\gamma' },
      { d: 'δ', l: '\\delta' }, { d: 'ε', l: '\\epsilon' }, { d: 'ζ', l: '\\zeta' },
      { d: 'η', l: '\\eta' }, { d: 'θ', l: '\\theta' }, { d: 'ι', l: '\\iota' },
      { d: 'κ', l: '\\kappa' }, { d: 'λ', l: '\\lambda' }, { d: 'μ', l: '\\mu' },
      { d: 'ν', l: '\\nu' }, { d: 'ξ', l: '\\xi' }, { d: 'π', l: '\\pi' },
      { d: 'ρ', l: '\\rho' }, { d: 'σ', l: '\\sigma' }, { d: 'τ', l: '\\tau' },
      { d: 'φ', l: '\\phi' }, { d: 'χ', l: '\\chi' }, { d: 'ψ', l: '\\psi' },
      { d: 'ω', l: '\\omega' },
      { d: 'Γ', l: '\\Gamma' }, { d: 'Δ', l: '\\Delta' }, { d: 'Θ', l: '\\Theta' },
      { d: 'Λ', l: '\\Lambda' }, { d: 'Ξ', l: '\\Xi' }, { d: 'Π', l: '\\Pi' },
      { d: 'Σ', l: '\\Sigma' }, { d: 'Φ', l: '\\Phi' }, { d: 'Ψ', l: '\\Psi' },
      { d: 'Ω', l: '\\Omega' },
    ],
  },
  {
    id: 'ops', label: 'Operatoren',
    symbols: [
      { d: '±', l: '\\pm' }, { d: '∓', l: '\\mp' }, { d: '×', l: '\\times' },
      { d: '÷', l: '\\div' }, { d: '·', l: '\\cdot' }, { d: '∗', l: '\\ast' },
      { d: '∘', l: '\\circ' }, { d: '∑', l: '\\sum' }, { d: '∏', l: '\\prod' },
      { d: '∫', l: '\\int' }, { d: '∬', l: '\\iint' }, { d: '∮', l: '\\oint' },
      { d: 'lim', l: '\\lim' }, { d: '∂', l: '\\partial' }, { d: '∇', l: '\\nabla' },
      { d: '∞', l: '\\infty' }, { d: '√', l: '\\sqrt{}' },
    ],
  },
  {
    id: 'rel', label: 'Relationen',
    symbols: [
      { d: '≠', l: '\\neq' }, { d: '≤', l: '\\leq' }, { d: '≥', l: '\\geq' },
      { d: '≈', l: '\\approx' }, { d: '≡', l: '\\equiv' }, { d: '∼', l: '\\sim' },
      { d: '∝', l: '\\propto' }, { d: '∈', l: '\\in' }, { d: '∉', l: '\\notin' },
      { d: '⊂', l: '\\subset' }, { d: '⊃', l: '\\supset' }, { d: '⊆', l: '\\subseteq' },
      { d: '⊇', l: '\\supseteq' }, { d: '∪', l: '\\cup' }, { d: '∩', l: '\\cap' },
    ],
  },
  {
    id: 'struct', label: 'Strukturen',
    symbols: [
      { d: 'a/b', l: '\\frac{a}{b}' }, { d: '√x', l: '\\sqrt{x}' },
      { d: 'ⁿ√x', l: '\\sqrt[n]{x}' }, { d: '(n k)', l: '\\binom{n}{k}' },
      { d: 'x̄', l: '\\overline{x}' }, { d: 'x̲', l: '\\underline{x}' },
      { d: 'x̂', l: '\\hat{x}' }, { d: 'x⃗', l: '\\vec{x}' },
      { d: 'ẋ', l: '\\dot{x}' }, { d: 'x̃', l: '\\tilde{x}' },
      { d: 'x_n', l: 'x_{n}' }, { d: 'x^n', l: 'x^{n}' },
      { d: 'x_n^m', l: 'x_{n}^{m}' },
    ],
  },
  {
    id: 'arrows', label: 'Pfeile',
    symbols: [
      { d: '→', l: '\\rightarrow' }, { d: '←', l: '\\leftarrow' },
      { d: '↔', l: '\\leftrightarrow' }, { d: '⇒', l: '\\Rightarrow' },
      { d: '⇐', l: '\\Leftarrow' }, { d: '⇔', l: '\\Leftrightarrow' },
      { d: '↑', l: '\\uparrow' }, { d: '↓', l: '\\downarrow' },
      { d: '↦', l: '\\mapsto' }, { d: '↪', l: '\\hookrightarrow' },
    ],
  },
  {
    id: 'matrix', label: 'Matrizen',
    symbols: [
      { d: '(matrix)', l: '\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}' },
      { d: '[matrix]', l: '\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}' },
      { d: '|matrix|', l: '\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}' },
      { d: '{cases}', l: '\\begin{cases} a & x > 0 \\\\ b & x \\leq 0 \\end{cases}' },
    ],
  },
];

export const STANDARD_FORMULAS = {
  Mathematik: [
    { name: 'Quadratische Formel', latex: 'x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}', description: 'Loesung quadratischer Gleichungen' },
    { name: 'Binomialkoeffizient', latex: '\\binom{n}{k} = \\frac{n!}{k!(n-k)!}', description: 'Anzahl k-Teilmengen' },
    { name: 'Euler-Identitaet', latex: 'e^{i\\pi} + 1 = 0', description: 'Fundamentale Beziehung' },
    { name: 'Potenzreihe', latex: 'e^x = \\sum_{n=0}^{\\infty} \\frac{x^n}{n!}', description: 'Taylor-Reihe der Exponentialfunktion' },
    { name: 'Integral (Grundform)', latex: '\\int x^n \\, dx = \\frac{x^{n+1}}{n+1} + C', description: 'Potenzregel der Integration' },
  ],
  Physik: [
    { name: 'Newtons zweites Gesetz', latex: 'F = ma', description: 'Kraft gleich Masse mal Beschleunigung' },
    { name: 'Aequivalenz Masse-Energie', latex: 'E = mc^2', description: 'Einstein' },
    { name: 'Coulomb-Kraft', latex: 'F = k_e \\frac{q_1 q_2}{r^2}', description: 'Elektrische Kraft zwischen Ladungen' },
    { name: 'Wellengleichung', latex: '\\frac{\\partial^2 u}{\\partial t^2} = c^2 \\frac{\\partial^2 u}{\\partial x^2}', description: 'Ausbreitung von Wellen' },
    { name: 'Gravitationsgesetz', latex: 'F = G \\frac{m_1 m_2}{r^2}', description: 'Newton-Gravitation' },
  ],
  Mechanik: [
    { name: 'Hooke\'sches Gesetz', latex: 'F = -kx', description: 'Federkraft' },
    { name: 'Biegemoment', latex: 'M = F \\cdot l', description: 'Moment einer Einzellast' },
    { name: 'Traegheitsmoment (Rechteck)', latex: 'I = \\frac{b h^3}{12}', description: 'Flaechentraegheitsmoment' },
    { name: 'Schubspannung', latex: '\\tau = \\frac{V Q}{I b}', description: 'Schubformel nach Zhurawski' },
    { name: 'Torsionsspannung', latex: '\\tau_{max} = \\frac{M_t}{W_t}', description: 'Maximale Torsionsspannung' },
  ],
  Stroemungsmechanik: [
    { name: 'Bernoulli-Gleichung', latex: 'p + \\frac{1}{2}\\rho v^2 + \\rho g h = \\text{const}', description: 'Energieerhaltung in Stroemungen' },
    { name: 'Reynolds-Zahl', latex: 'Re = \\frac{\\rho v L}{\\mu}', description: 'Verhaeltnis Traegheit zu Viskositaet' },
    { name: 'Kontinuitaetsgleichung', latex: '\\frac{\\partial \\rho}{\\partial t} + \\nabla \\cdot (\\rho \\mathbf{v}) = 0', description: 'Massenerhaltung' },
    { name: 'Druckverlust (Rohr)', latex: '\\Delta p = \\lambda \\frac{L}{D} \\frac{\\rho v^2}{2}', description: 'Darcy-Weisbach' },
    { name: 'Navier-Stokes (vereinfacht)', latex: '\\rho \\left(\\frac{\\partial v}{\\partial t} + v \\nabla v\\right) = -\\nabla p + \\mu \\nabla^2 v', description: 'Impulserhaltung viskoeser Stroemungen' },
  ],
  Ingenieur: [
    { name: 'Sicherheitsfaktor', latex: 'S = \\frac{R}{E}', description: 'Widerstand durch Beanspruchung' },
    { name: 'Waermeuebergang', latex: 'q = h \\cdot A \\cdot \\Delta T', description: 'Konvektiver Waermestrom' },
    { name: 'Wirkungsgrad', latex: '\\eta = \\frac{P_{ab}}{P_{zu}}', description: 'Nutzleistung durch Eingangsleistung' },
    { name: 'Zugfestigkeit', latex: '\\sigma = \\frac{F}{A}', description: 'Normalspannung' },
    { name: 'Woehler-Kurve', latex: 'N \\cdot \\sigma^k = C', description: 'Ermuedungsfestigkeit' },
  ],
  Schiffbau: [
    { name: 'Froude-Zahl', latex: 'Fr = \\frac{v}{\\sqrt{g L}}', description: 'Verhaeltnis Traegheit zu Schwerkraft' },
    { name: 'Auftrieb (Archimedes)', latex: 'F_A = \\rho g V', description: 'Verdraeungskraft' },
    { name: 'Stabilitaetsmass GM', latex: 'GM = KB + BM - KG', description: 'Metacentrische Hoehe' },
    { name: 'Rumpfgeschwindigkeit', latex: 'v_{hull} = 1{,}34 \\sqrt{L_{WL}}', description: 'Knoten, L in Fuss' },
    { name: 'Widerstandsbeiwert', latex: 'C_T = \\frac{R_T}{\\frac{1}{2}\\rho v^2 S}', description: 'Dimensionsloser Gesamtwiderstand' },
  ],
  Biomechanik: [
    { name: 'Hill-Gleichung', latex: '(F + a)(v + b) = (F_0 + a) b', description: 'Kraft-Geschwindigkeit Muskel' },
    { name: 'Knochen-Biegespannung', latex: '\\sigma = \\frac{M c}{I}', description: 'Biegespannung im Knochen' },
    { name: 'Gelenkmoment', latex: 'M_J = F_m \\cdot d_m', description: 'Muskelkraft mal Hebelarm' },
    { name: 'Blutstroemung (Poiseuille)', latex: 'Q = \\frac{\\pi r^4 \\Delta p}{8 \\mu L}', description: 'Laminare Stroemung im Blutgefaess' },
    { name: 'Muskelelastizitaet', latex: 'k_{eff} = k_{CE} + k_{PE}', description: 'Paralleles Federelement-Modell' },
  ],
};

export function initFormulaEditor() {
  register('formula:open', async () => showFormulaDialog());
}

function showFormulaDialog() {
  const overlay = document.createElement('div');
  overlay.className = 'modal-overlay';
  const modal = document.createElement('div');
  modal.className = 'modal modal-large';

  const title = document.createElement('h3');
  title.textContent = 'Formel-Editor';
  modal.appendChild(title);

  const tabBar = document.createElement('div');
  tabBar.className = 'formula-tabs';
  CATEGORIES.forEach((cat, i) => {
    const btn = document.createElement('button');
    btn.textContent = cat.label;
    btn.className = 'formula-tab' + (i === 0 ? ' active' : '');
    btn.addEventListener('click', () => {
      tabBar.querySelectorAll('.formula-tab').forEach(b => b.classList.remove('active'));
      btn.classList.add('active');
      symbolGrid.style.display = '';
      showCategory(cat.id);
    });
    tabBar.appendChild(btn);
  });

  const stdBtn = document.createElement('button');
  stdBtn.textContent = 'Formeln';
  stdBtn.className = 'formula-tab';
  stdBtn.addEventListener('click', () => {
    tabBar.querySelectorAll('.formula-tab').forEach(b => b.classList.remove('active'));
    stdBtn.classList.add('active');
    showStandardFormulas();
  });
  tabBar.appendChild(stdBtn);
  modal.appendChild(tabBar);

  const symbolGrid = document.createElement('div');
  symbolGrid.className = 'formula-grid';
  symbolGrid.id = 'formula-symbols';
  modal.appendChild(symbolGrid);

  const inputLabel = document.createElement('label');
  inputLabel.textContent = 'LaTeX:';
  inputLabel.style.cssText = 'display:block;font-size:13px;margin-top:12px;';
  modal.appendChild(inputLabel);

  const latexInput = document.createElement('input');
  latexInput.type = 'text';
  latexInput.className = 'formula-input';
  latexInput.placeholder = 'z.B. \\frac{a}{b} + \\sqrt{c}';
  latexInput.addEventListener('input', updatePreview);
  modal.appendChild(latexInput);

  const previewLabel = document.createElement('label');
  previewLabel.textContent = 'Vorschau:';
  previewLabel.style.cssText = 'display:block;font-size:13px;margin-top:8px;';
  modal.appendChild(previewLabel);

  const previewDiv = document.createElement('div');
  previewDiv.className = 'formula-preview';
  modal.appendChild(previewDiv);

  const actions = document.createElement('div');
  actions.className = 'modal-actions';

  const saveLibBtn = document.createElement('button');
  saveLibBtn.textContent = 'In Bibliothek speichern';
  saveLibBtn.addEventListener('click', () => {
    const latex = latexInput.value.trim();
    if (latex) execute('formula:library-save-latex', latex).catch(() => {});
  });
  actions.appendChild(saveLibBtn);

  const fromLibBtn = document.createElement('button');
  fromLibBtn.textContent = 'Aus Bibliothek';
  fromLibBtn.addEventListener('click', () => execute('formula:library-open').catch(() => {}));
  actions.appendChild(fromLibBtn);

  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = 'Abbrechen';
  cancelBtn.addEventListener('click', () => overlay.remove());
  actions.appendChild(cancelBtn);

  const inlineBtn = document.createElement('button');
  inlineBtn.textContent = 'Inline $...$';
  inlineBtn.addEventListener('click', async () => {
    const latex = latexInput.value.trim();
    if (latex) {
      await execute('editor:insert-at-cursor', `$${latex}$`);
      overlay.remove();
    }
  });
  actions.appendChild(inlineBtn);

  const blockBtn = document.createElement('button');
  blockBtn.className = 'primary';
  blockBtn.textContent = 'Block $$...$$';
  blockBtn.addEventListener('click', async () => {
    const latex = latexInput.value.trim();
    if (latex) {
      await execute('editor:insert-at-cursor', `\n$$\n${latex}\n$$\n`);
      overlay.remove();
    }
  });
  actions.appendChild(blockBtn);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.addEventListener('click', (e) => { if (e.target === overlay) overlay.remove(); });
  document.addEventListener('keydown', function esc(e) {
    if (e.key === 'Escape') { overlay.remove(); document.removeEventListener('keydown', esc); }
  });
  document.body.appendChild(overlay);

  showCategory('greek');

  function showCategory(catId) {
    const cat = CATEGORIES.find(c => c.id === catId);
    if (!cat) return;
    symbolGrid.innerHTML = '';
    cat.symbols.forEach(sym => {
      const btn = document.createElement('button');
      btn.className = 'formula-symbol';
      btn.textContent = sym.d;
      btn.title = sym.l;
      btn.addEventListener('click', () => {
        const pos = latexInput.selectionStart || latexInput.value.length;
        const before = latexInput.value.slice(0, pos);
        const after = latexInput.value.slice(pos);
        latexInput.value = before + sym.l + after;
        latexInput.focus();
        latexInput.selectionStart = latexInput.selectionEnd = pos + sym.l.length;
        updatePreview();
      });
      symbolGrid.appendChild(btn);
    });
  }

  function updatePreview() {
    const latex = latexInput.value.trim();
    if (!latex) {
      previewDiv.innerHTML = '<span style="opacity:0.5">Formel eingeben...</span>';
      return;
    }
    try {
      previewDiv.innerHTML = katex.renderToString(latex, { displayMode: true, throwOnError: false });
    } catch {
      previewDiv.innerHTML = '<span style="color:red">Ungueltige Formel</span>';
    }
  }

  function showStandardFormulas() {
    symbolGrid.innerHTML = '';
    symbolGrid.style.display = 'block';

    let expandedCat = null;

    Object.entries(STANDARD_FORMULAS).forEach(([catName, formulas]) => {
      const header = document.createElement('div');
      header.style.cssText = 'padding:6px 8px;font-weight:bold;font-size:13px;cursor:pointer;border-bottom:1px solid var(--border);display:flex;justify-content:space-between;align-items:center;';
      header.textContent = catName;
      const arrow = document.createElement('span');
      arrow.textContent = '▶';
      arrow.style.fontSize = '10px';
      header.appendChild(arrow);
      symbolGrid.appendChild(header);

      const body = document.createElement('div');
      body.style.cssText = 'display:none;';

      formulas.forEach(f => {
        const row = document.createElement('div');
        row.style.cssText = 'display:flex;align-items:center;gap:12px;padding:6px 12px;cursor:pointer;border-bottom:1px solid var(--border);';
        row.addEventListener('mouseenter', () => row.style.background = 'var(--bg-secondary)');
        row.addEventListener('mouseleave', () => row.style.background = '');

        const nameSpan = document.createElement('span');
        nameSpan.style.cssText = 'flex:0 0 160px;font-size:12px;';
        nameSpan.textContent = f.name;
        row.appendChild(nameSpan);

        const preview = document.createElement('span');
        preview.style.cssText = 'flex:1;overflow:hidden;';
        try {
          preview.innerHTML = katex.renderToString(f.latex, { displayMode: false, throwOnError: false });
        } catch {
          preview.textContent = f.latex;
        }
        row.appendChild(preview);

        row.addEventListener('click', () => {
          latexInput.value = f.latex;
          updatePreview();
        });
        body.appendChild(row);
      });

      header.addEventListener('click', () => {
        if (expandedCat && expandedCat !== body) {
          expandedCat.style.display = 'none';
          expandedCat.previousSibling?.querySelector?.('span:last-child') && (expandedCat.previousSibling.querySelector('span:last-child').textContent = '▶');
        }
        const open = body.style.display !== 'none';
        body.style.display = open ? 'none' : 'block';
        arrow.textContent = open ? '▶' : '▼';
        expandedCat = open ? null : body;
      });

      symbolGrid.appendChild(body);
    });
  }
}
