//! Vorbild: src/modules/formula-editor.js (Symbol-Kategorien und Standard-Formeln, rein als Daten)
//! Test-Vorbild: test/formula-editor-standard.test.js
//! (test/formula-editor.test.js prueft nur KaTeX selbst und entfaellt hier.)

/// Ein Symbol-Knopf: `d` = Anzeige, `l` = LaTeX
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub d: &'static str,
    pub l: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct SymbolCategory {
    pub id: &'static str,
    pub label: &'static str,
    pub symbols: &'static [Symbol],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardFormula {
    pub name: &'static str,
    pub latex: &'static str,
    pub description: &'static str,
}

/// `CATEGORIES` (Reihenfolge wie im Original)
pub const CATEGORIES: &[SymbolCategory] = &[
    SymbolCategory {
        id: r"greek",
        label: r"Griechisch",
        symbols: &[
            Symbol { d: r"α", l: r"\alpha" },
            Symbol { d: r"β", l: r"\beta" },
            Symbol { d: r"γ", l: r"\gamma" },
            Symbol { d: r"δ", l: r"\delta" },
            Symbol { d: r"ε", l: r"\epsilon" },
            Symbol { d: r"ζ", l: r"\zeta" },
            Symbol { d: r"η", l: r"\eta" },
            Symbol { d: r"θ", l: r"\theta" },
            Symbol { d: r"ι", l: r"\iota" },
            Symbol { d: r"κ", l: r"\kappa" },
            Symbol { d: r"λ", l: r"\lambda" },
            Symbol { d: r"μ", l: r"\mu" },
            Symbol { d: r"ν", l: r"\nu" },
            Symbol { d: r"ξ", l: r"\xi" },
            Symbol { d: r"π", l: r"\pi" },
            Symbol { d: r"ρ", l: r"\rho" },
            Symbol { d: r"σ", l: r"\sigma" },
            Symbol { d: r"τ", l: r"\tau" },
            Symbol { d: r"φ", l: r"\phi" },
            Symbol { d: r"χ", l: r"\chi" },
            Symbol { d: r"ψ", l: r"\psi" },
            Symbol { d: r"ω", l: r"\omega" },
            Symbol { d: r"Γ", l: r"\Gamma" },
            Symbol { d: r"Δ", l: r"\Delta" },
            Symbol { d: r"Θ", l: r"\Theta" },
            Symbol { d: r"Λ", l: r"\Lambda" },
            Symbol { d: r"Ξ", l: r"\Xi" },
            Symbol { d: r"Π", l: r"\Pi" },
            Symbol { d: r"Σ", l: r"\Sigma" },
            Symbol { d: r"Φ", l: r"\Phi" },
            Symbol { d: r"Ψ", l: r"\Psi" },
            Symbol { d: r"Ω", l: r"\Omega" },
        ],
    },
    SymbolCategory {
        id: r"ops",
        label: r"Operatoren",
        symbols: &[
            Symbol { d: r"±", l: r"\pm" },
            Symbol { d: r"∓", l: r"\mp" },
            Symbol { d: r"×", l: r"\times" },
            Symbol { d: r"÷", l: r"\div" },
            Symbol { d: r"·", l: r"\cdot" },
            Symbol { d: r"∗", l: r"\ast" },
            Symbol { d: r"∘", l: r"\circ" },
            Symbol { d: r"∑", l: r"\sum" },
            Symbol { d: r"∏", l: r"\prod" },
            Symbol { d: r"∫", l: r"\int" },
            Symbol { d: r"∬", l: r"\iint" },
            Symbol { d: r"∮", l: r"\oint" },
            Symbol { d: r"lim", l: r"\lim" },
            Symbol { d: r"∂", l: r"\partial" },
            Symbol { d: r"∇", l: r"\nabla" },
            Symbol { d: r"∞", l: r"\infty" },
            Symbol { d: r"√", l: r"\sqrt{}" },
        ],
    },
    SymbolCategory {
        id: r"rel",
        label: r"Relationen",
        symbols: &[
            Symbol { d: r"≠", l: r"\neq" },
            Symbol { d: r"≤", l: r"\leq" },
            Symbol { d: r"≥", l: r"\geq" },
            Symbol { d: r"≈", l: r"\approx" },
            Symbol { d: r"≡", l: r"\equiv" },
            Symbol { d: r"∼", l: r"\sim" },
            Symbol { d: r"∝", l: r"\propto" },
            Symbol { d: r"∈", l: r"\in" },
            Symbol { d: r"∉", l: r"\notin" },
            Symbol { d: r"⊂", l: r"\subset" },
            Symbol { d: r"⊃", l: r"\supset" },
            Symbol { d: r"⊆", l: r"\subseteq" },
            Symbol { d: r"⊇", l: r"\supseteq" },
            Symbol { d: r"∪", l: r"\cup" },
            Symbol { d: r"∩", l: r"\cap" },
        ],
    },
    SymbolCategory {
        id: r"struct",
        label: r"Strukturen",
        symbols: &[
            Symbol { d: r"a/b", l: r"\frac{a}{b}" },
            Symbol { d: r"√x", l: r"\sqrt{x}" },
            Symbol { d: r"ⁿ√x", l: r"\sqrt[n]{x}" },
            Symbol { d: r"(n k)", l: r"\binom{n}{k}" },
            Symbol { d: r"x̄", l: r"\overline{x}" },
            Symbol { d: r"x̲", l: r"\underline{x}" },
            Symbol { d: r"x̂", l: r"\hat{x}" },
            Symbol { d: r"x⃗", l: r"\vec{x}" },
            Symbol { d: r"ẋ", l: r"\dot{x}" },
            Symbol { d: r"x̃", l: r"\tilde{x}" },
            Symbol { d: r"x_n", l: r"x_{n}" },
            Symbol { d: r"x^n", l: r"x^{n}" },
            Symbol { d: r"x_n^m", l: r"x_{n}^{m}" },
        ],
    },
    SymbolCategory {
        id: r"arrows",
        label: r"Pfeile",
        symbols: &[
            Symbol { d: r"→", l: r"\rightarrow" },
            Symbol { d: r"←", l: r"\leftarrow" },
            Symbol { d: r"↔", l: r"\leftrightarrow" },
            Symbol { d: r"⇒", l: r"\Rightarrow" },
            Symbol { d: r"⇐", l: r"\Leftarrow" },
            Symbol { d: r"⇔", l: r"\Leftrightarrow" },
            Symbol { d: r"↑", l: r"\uparrow" },
            Symbol { d: r"↓", l: r"\downarrow" },
            Symbol { d: r"↦", l: r"\mapsto" },
            Symbol { d: r"↪", l: r"\hookrightarrow" },
        ],
    },
    SymbolCategory {
        id: r"matrix",
        label: r"Matrizen",
        symbols: &[
            Symbol { d: r"(matrix)", l: r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}" },
            Symbol { d: r"[matrix]", l: r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}" },
            Symbol { d: r"|matrix|", l: r"\begin{vmatrix} a & b \\ c & d \end{vmatrix}" },
            Symbol { d: r"{cases}", l: r"\begin{cases} a & x > 0 \\ b & x \leq 0 \end{cases}" },
        ],
    },
];

/// `STANDARD_FORMULAS` (Reihenfolge der Kategorien wie im Original)
pub const STANDARD_FORMULAS: &[(&str, &[StandardFormula])] = &[
    (r"Mathematik", &[
        StandardFormula { name: r"Quadratische Formel", latex: r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}", description: r"Loesung quadratischer Gleichungen" },
        StandardFormula { name: r"Binomialkoeffizient", latex: r"\binom{n}{k} = \frac{n!}{k!(n-k)!}", description: r"Anzahl k-Teilmengen" },
        StandardFormula { name: r"Euler-Identitaet", latex: r"e^{i\pi} + 1 = 0", description: r"Fundamentale Beziehung" },
        StandardFormula { name: r"Potenzreihe", latex: r"e^x = \sum_{n=0}^{\infty} \frac{x^n}{n!}", description: r"Taylor-Reihe der Exponentialfunktion" },
        StandardFormula { name: r"Integral (Grundform)", latex: r"\int x^n \, dx = \frac{x^{n+1}}{n+1} + C", description: r"Potenzregel der Integration" },
    ]),
    (r"Physik", &[
        StandardFormula { name: r"Newtons zweites Gesetz", latex: r"F = ma", description: r"Kraft gleich Masse mal Beschleunigung" },
        StandardFormula { name: r"Aequivalenz Masse-Energie", latex: r"E = mc^2", description: r"Einstein" },
        StandardFormula { name: r"Coulomb-Kraft", latex: r"F = k_e \frac{q_1 q_2}{r^2}", description: r"Elektrische Kraft zwischen Ladungen" },
        StandardFormula { name: r"Wellengleichung", latex: r"\frac{\partial^2 u}{\partial t^2} = c^2 \frac{\partial^2 u}{\partial x^2}", description: r"Ausbreitung von Wellen" },
        StandardFormula { name: r"Gravitationsgesetz", latex: r"F = G \frac{m_1 m_2}{r^2}", description: r"Newton-Gravitation" },
    ]),
    (r"Mechanik", &[
        StandardFormula { name: r"Hooke'sches Gesetz", latex: r"F = -kx", description: r"Federkraft" },
        StandardFormula { name: r"Biegemoment", latex: r"M = F \cdot l", description: r"Moment einer Einzellast" },
        StandardFormula { name: r"Traegheitsmoment (Rechteck)", latex: r"I = \frac{b h^3}{12}", description: r"Flaechentraegheitsmoment" },
        StandardFormula { name: r"Schubspannung", latex: r"\tau = \frac{V Q}{I b}", description: r"Schubformel nach Zhurawski" },
        StandardFormula { name: r"Torsionsspannung", latex: r"\tau_{max} = \frac{M_t}{W_t}", description: r"Maximale Torsionsspannung" },
    ]),
    (r"Stroemungsmechanik", &[
        StandardFormula { name: r"Bernoulli-Gleichung", latex: r"p + \frac{1}{2}\rho v^2 + \rho g h = \text{const}", description: r"Energieerhaltung in Stroemungen" },
        StandardFormula { name: r"Reynolds-Zahl", latex: r"Re = \frac{\rho v L}{\mu}", description: r"Verhaeltnis Traegheit zu Viskositaet" },
        StandardFormula { name: r"Kontinuitaetsgleichung", latex: r"\frac{\partial \rho}{\partial t} + \nabla \cdot (\rho \mathbf{v}) = 0", description: r"Massenerhaltung" },
        StandardFormula { name: r"Druckverlust (Rohr)", latex: r"\Delta p = \lambda \frac{L}{D} \frac{\rho v^2}{2}", description: r"Darcy-Weisbach" },
        StandardFormula { name: r"Navier-Stokes (vereinfacht)", latex: r"\rho \left(\frac{\partial v}{\partial t} + v \nabla v\right) = -\nabla p + \mu \nabla^2 v", description: r"Impulserhaltung viskoeser Stroemungen" },
    ]),
    (r"Ingenieur", &[
        StandardFormula { name: r"Sicherheitsfaktor", latex: r"S = \frac{R}{E}", description: r"Widerstand durch Beanspruchung" },
        StandardFormula { name: r"Waermeuebergang", latex: r"q = h \cdot A \cdot \Delta T", description: r"Konvektiver Waermestrom" },
        StandardFormula { name: r"Wirkungsgrad", latex: r"\eta = \frac{P_{ab}}{P_{zu}}", description: r"Nutzleistung durch Eingangsleistung" },
        StandardFormula { name: r"Zugfestigkeit", latex: r"\sigma = \frac{F}{A}", description: r"Normalspannung" },
        StandardFormula { name: r"Woehler-Kurve", latex: r"N \cdot \sigma^k = C", description: r"Ermuedungsfestigkeit" },
    ]),
    (r"Schiffbau", &[
        StandardFormula { name: r"Froude-Zahl", latex: r"Fr = \frac{v}{\sqrt{g L}}", description: r"Verhaeltnis Traegheit zu Schwerkraft" },
        StandardFormula { name: r"Auftrieb (Archimedes)", latex: r"F_A = \rho g V", description: r"Verdraeungskraft" },
        StandardFormula { name: r"Stabilitaetsmass GM", latex: r"GM = KB + BM - KG", description: r"Metacentrische Hoehe" },
        StandardFormula { name: r"Rumpfgeschwindigkeit", latex: r"v_{hull} = 1{,}34 \sqrt{L_{WL}}", description: r"Knoten, L in Fuss" },
        StandardFormula { name: r"Widerstandsbeiwert", latex: r"C_T = \frac{R_T}{\frac{1}{2}\rho v^2 S}", description: r"Dimensionsloser Gesamtwiderstand" },
    ]),
    (r"Biomechanik", &[
        StandardFormula { name: r"Hill-Gleichung", latex: r"(F + a)(v + b) = (F_0 + a) b", description: r"Kraft-Geschwindigkeit Muskel" },
        StandardFormula { name: r"Knochen-Biegespannung", latex: r"\sigma = \frac{M c}{I}", description: r"Biegespannung im Knochen" },
        StandardFormula { name: r"Gelenkmoment", latex: r"M_J = F_m \cdot d_m", description: r"Muskelkraft mal Hebelarm" },
        StandardFormula { name: r"Blutstroemung (Poiseuille)", latex: r"Q = \frac{\pi r^4 \Delta p}{8 \mu L}", description: r"Laminare Stroemung im Blutgefaess" },
        StandardFormula { name: r"Muskelelastizitaet", latex: r"k_{eff} = k_{CE} + k_{PE}", description: r"Paralleles Federelement-Modell" },
    ]),
];

/// `STANDARD_FORMULAS[name]`
pub fn standard_formulas(category: &str) -> Option<&'static [StandardFormula]> {
    STANDARD_FORMULAS.iter().find(|(n, _)| *n == category).map(|(_, f)| *f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<&'static str> {
        STANDARD_FORMULAS.iter().map(|(k, _)| *k).collect()
    }

    #[test]
    fn enthaelt_alle_sieben_kategorien() {
        let k = keys();
        for n in ["Mathematik", "Physik", "Mechanik", "Stroemungsmechanik", "Ingenieur", "Schiffbau", "Biomechanik"] {
            assert!(k.contains(&n), "{n}");
        }
        assert_eq!(k.len(), 7);
    }
    #[test]
    fn jede_kategorie_mindestens_fuenf() {
        for (cat, formulas) in STANDARD_FORMULAS {
            assert!(formulas.len() >= 5, "Kategorie {cat}");
        }
    }
    #[test]
    fn jede_formel_hat_name_und_latex() {
        for (_, formulas) in STANDARD_FORMULAS {
            for f in *formulas {
                assert!(!f.name.is_empty());
                assert!(!f.latex.is_empty());
            }
        }
    }
    #[test]
    fn mathematik_quadratische_formel() {
        assert!(standard_formulas("Mathematik").unwrap().iter().any(|f| f.latex.contains("frac{-b")));
    }
    #[test]
    fn physik_emc2() {
        assert!(standard_formulas("Physik").unwrap().iter().any(|f| f.latex.contains("mc^2")));
    }
    #[test]
    fn schiffbau_froude() {
        assert!(standard_formulas("Schiffbau").unwrap().iter().any(|f| f.name.to_lowercase().contains("froude")));
    }
    #[test]
    fn biomechanik_hill() {
        assert!(standard_formulas("Biomechanik").unwrap().iter().any(|f| f.name.to_lowercase().contains("hill")));
    }
    #[test]
    fn symbol_kategorien() {
        let ids: Vec<&str> = CATEGORIES.iter().map(|c| c.id).collect();
        assert_eq!(ids, ["greek", "ops", "rel", "struct", "arrows", "matrix"]);
        let counts: Vec<usize> = CATEGORIES.iter().map(|c| c.symbols.len()).collect();
        assert_eq!(counts, [32, 17, 15, 13, 10, 4]);
        assert_eq!(CATEGORIES[5].symbols[0].l, "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}");
        assert_eq!(CATEGORIES[1].symbols[16], Symbol { d: "√", l: "\\sqrt{}" });
    }
}
