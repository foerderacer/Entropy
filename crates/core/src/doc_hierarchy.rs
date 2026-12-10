//! Vorbild: src/logic/doc-hierarchy.js
use crate::stats::is_js_space;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelatedDocuments {
    pub parents: Vec<String>,
    pub children: Vec<String>,
}

/// JS `source.slice(0, n)` mit n in UTF-16-Einheiten. Ein halbes Surrogatpaar wird weggelassen.
fn js_slice_prefix(s: &str, n: usize) -> &str {
    let mut acc = 0;
    for (i, c) in s.char_indices() {
        acc += c.len_utf16();
        if acc > n {
            return &s[..i];
        }
    }
    s
}

/// `^[a-z][a-z0-9+.-]*:` (ohne Beachtung der Gross-/Kleinschreibung) – absolute URL mit Schema.
fn has_scheme(target: &str) -> bool {
    let mut cs = target.chars();
    match cs.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    for c in cs {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

/// Ziel endet auf `.md` oder `.mds` (ASCII-case-insensitiv) und hat davor mindestens ein Zeichen.
fn is_md_target(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    let ext_len = if lower.ends_with(".mds") {
        4
    } else if lower.ends_with(".md") {
        3
    } else {
        return false;
    };
    target.chars().count() > ext_len
}

/// Sammelt `(ziel.md)` (bzw. mit `after_bracket` `](ziel.md)`) aus `text`.
/// Entspricht `\(([^)\s]+\.mds?)\)` bzw. `\]\(([^)\s]+\.mds?)\)` mit Flag gi.
/// Ziele mit Schema (z. B. `https:`) werden verworfen.
fn md_targets(text: &str, after_bracket: bool) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut p = 0;
    while p < n {
        let open = if after_bracket {
            (c[p] == ']' && p + 1 < n && c[p + 1] == '(').then_some(p + 1)
        } else {
            (c[p] == '(').then_some(p)
        };
        if let Some(open) = open {
            let mut j = open + 1;
            while j < n && c[j] != ')' && !is_js_space(c[j]) {
                j += 1;
            }
            if j < n && c[j] == ')' && j > open + 1 {
                let target: String = c[open + 1..j].iter().collect();
                if is_md_target(&target) {
                    if !has_scheme(&target) {
                        out.push(target);
                    }
                    p = j + 1;
                    continue;
                }
            }
        }
        p += 1;
    }
    out
}

/// Sucht `**Label:**` bzw. `**Label**` (Label ohne Gross-/Kleinschreibung) und liefert die Zeile danach.
fn label_rest<'a>(head: &'a str, label: &str) -> Option<&'a str> {
    let b = head.as_bytes();
    let lab = label.as_bytes();
    for i in 0..b.len() {
        if !b[i..].starts_with(b"**") {
            continue;
        }
        let start = i + 2;
        let Some(name) = b.get(start..start + lab.len()) else { continue };
        if !name.eq_ignore_ascii_case(lab) {
            continue;
        }
        let mut j = start + lab.len();
        if b.get(j) == Some(&b':') {
            j += 1;
        }
        if b.get(j..j + 2) == Some(b"**".as_slice()) {
            let rest_start = j + 2;
            let rest_end = head[rest_start..].find('\n').map_or(head.len(), |k| rest_start + k);
            return Some(&head[rest_start..rest_end]);
        }
    }
    None
}

fn explicit(head: &str, label: &str) -> Vec<String> {
    label_rest(head, label).map(|r| md_targets(r, false)).unwrap_or_default()
}

/// Eltern- und Kind-Dokumente eines Markdown-Textes. Explizite `**Eltern:**`/`**Kinder:**`-Zeilen
/// (in den ersten 2000 Zeichen) haben Vorrang; sonst gilt jeder Link mit `../` als Eltern,
/// alle uebrigen als Kinder.
pub fn extract_related_documents(source: &str) -> RelatedDocuments {
    let head = js_slice_prefix(source, 2000);
    let parents = explicit(head, "Eltern");
    let children = explicit(head, "Kinder");
    if !parents.is_empty() || !children.is_empty() {
        return RelatedDocuments { parents, children };
    }

    let mut fallback = RelatedDocuments::default();
    let mut seen: Vec<String> = Vec::new();
    for target in md_targets(source, true) {
        if seen.contains(&target) {
            continue;
        }
        seen.push(target.clone());
        if target.starts_with("../") {
            fallback.parents.push(target);
        } else {
            fallback.children.push(target);
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erkennt_explizite_eltern_links() {
        let r = extract_related_documents("**Eltern:** [Parent](../parent.md)\n\nText");
        assert_eq!(r.parents, vec!["../parent.md"]);
        assert!(r.children.is_empty());
    }

    #[test]
    fn erkennt_explizite_kinder_links() {
        let r = extract_related_documents("**Kinder:** [Kind](sub/kind.md)\n\nText");
        assert_eq!(r.children, vec!["sub/kind.md"]);
        assert!(r.parents.is_empty());
    }

    #[test]
    fn explizite_eltern_und_kinder_zusammen() {
        let r = extract_related_documents("**Eltern:** [P](../p.md)\n**Kinder:** [K](k.md)\nText");
        assert_eq!(r.parents, vec!["../p.md"]);
        assert_eq!(r.children, vec!["k.md"]);
    }

    #[test]
    fn fallback_dotdot_gilt_als_eltern() {
        let r = extract_related_documents("Siehe [hoch](../oben.md) und [runter](sub/unten.md)");
        assert_eq!(r.parents, vec!["../oben.md"]);
        assert_eq!(r.children, vec!["sub/unten.md"]);
    }

    #[test]
    fn dedupliziert_links() {
        let r = extract_related_documents("[A](same.md) und [B](same.md)");
        assert_eq!(r.children.len(), 1);
    }

    #[test]
    fn ignoriert_absolute_urls() {
        let r = extract_related_documents("[Web](https://example.com/page.md)");
        assert!(r.parents.is_empty());
        assert!(r.children.is_empty());
    }

    #[test]
    fn leerer_inhalt_ergibt_leere_listen() {
        let r = extract_related_documents("");
        assert!(r.parents.is_empty());
        assert!(r.children.is_empty());
    }
}
