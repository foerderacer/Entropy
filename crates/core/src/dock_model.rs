//! Vorbild: src/logic/dock-model.js
//!
//! Layout-Baum der Datei-Bereiche (reine Logik, ohne DOM).
//!
//! Knoten: `{ "type": "leaf", "id" }` oder `{ "type": "split", "dir": "row" | "col", "children", "sizes" }`.
//! `row` = Kinder nebeneinander, `col` = Kinder untereinander. `sizes` sind relative Anteile.
//! Alle Funktionen liefern neue Baeume und veraendern die Eingabe nicht.
//!
//! ABWEICHUNG: Die JS-Funktionen `insertAt`/`insertAtRoot` akzeptieren auch `null` als Baum
//! (Ergebnis: ein Blatt). Hier nehmen die oeffentlichen Funktionen `&Node`; der `null`-Fall
//! kommt nur intern (`normalize`) vor und ist dort abgedeckt.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const EDGES: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Row,
    Col,
}

/// JSON-Form exakt wie im JS-Original (Einstellung `dockLayout`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Node {
    Leaf { id: String },
    Split {
        dir: Dir,
        children: Vec<Node>,
        #[serde(serialize_with = "ser_sizes")]
        sizes: Vec<f64>,
    },
}

/// Ganze Zahlen werden wie in JS als `1` (nicht `1.0`) geschrieben.
fn ser_sizes<S: serde::Serializer>(sizes: &[f64], ser: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeSeq;
    let mut seq = ser.serialize_seq(Some(sizes.len()))?;
    for &s in sizes {
        if s.is_finite() && s.fract() == 0.0 && s.abs() < 9.0e15 {
            seq.serialize_element(&(s as i64))?;
        } else {
            seq.serialize_element(&s)?;
        }
    }
    seq.end()
}

pub fn leaf(id: &str) -> Node {
    Node::Leaf { id: id.to_string() }
}

fn mk_split(dir: Dir, children: Vec<Node>, sizes: Option<Vec<f64>>) -> Node {
    let sizes = sizes.unwrap_or_else(|| children.iter().map(|_| 1.0).collect());
    Node::Split { dir, children, sizes }
}

/// `sizes[i] ?? 1`
fn size_at(sizes: &[f64], i: usize) -> f64 {
    sizes.get(i).copied().unwrap_or(1.0)
}

fn collect_leaves(node: &Node, out: &mut Vec<String>) {
    match node {
        Node::Leaf { id } => out.push(id.clone()),
        Node::Split { children, .. } => {
            for c in children {
                collect_leaves(c, out);
            }
        }
    }
}

pub fn leaves(node: &Node) -> Vec<String> {
    let mut out = Vec::new();
    collect_leaves(node, &mut out);
    out
}

pub fn has_leaf(node: &Node, id: &str) -> bool {
    leaves(node).iter().any(|l| l == id)
}

fn has_leaf_opt(node: Option<&Node>, id: &str) -> bool {
    node.map_or(false, |n| has_leaf(n, id))
}

// Verschachtelte Splits gleicher Richtung zu einem zusammenfassen.
fn flatten(node: &Node) -> Node {
    let (dir, children, sizes) = match node {
        Node::Leaf { .. } => return node.clone(),
        Node::Split { dir, children, sizes } => (*dir, children, sizes),
    };
    let mut kids = Vec::new();
    let mut out_sizes = Vec::new();
    for (i, c) in children.iter().enumerate() {
        let size = size_at(sizes, i);
        let child = flatten(c);
        match child {
            Node::Split { dir: cdir, children: cc, sizes: csizes } if cdir == dir => {
                let sum: f64 = csizes.iter().sum();
                let total = if sum == 0.0 { 1.0 } else { sum };
                for (j, c2) in cc.into_iter().enumerate() {
                    kids.push(c2);
                    out_sizes.push(size * size_at(&csizes, j) / total);
                }
            }
            other => {
                kids.push(other);
                out_sizes.push(size);
            }
        }
    }
    mk_split(dir, kids, Some(out_sizes))
}

pub fn remove_leaf(node: &Node, id: &str) -> Option<Node> {
    match node {
        Node::Leaf { id: nid } => {
            if nid == id {
                None
            } else {
                Some(node.clone())
            }
        }
        Node::Split { dir, children, sizes } => {
            let mut kids = Vec::new();
            let mut out_sizes = Vec::new();
            for (i, c) in children.iter().enumerate() {
                if let Some(r) = remove_leaf(c, id) {
                    kids.push(r);
                    out_sizes.push(size_at(sizes, i));
                }
            }
            if kids.is_empty() {
                return None;
            }
            if kids.len() == 1 {
                return kids.pop();
            }
            Some(flatten(&mk_split(*dir, kids, Some(out_sizes))))
        }
    }
}

fn dir_of(edge: Edge) -> Dir {
    if matches!(edge, Edge::Left | Edge::Right) {
        Dir::Row
    } else {
        Dir::Col
    }
}

fn is_before(edge: Edge) -> bool {
    matches!(edge, Edge::Left | Edge::Top)
}

fn insert_rec(n: &Node, target_id: &str, new_id: &str, dir: Dir, before: bool, done: &mut bool) -> Node {
    match n {
        Node::Leaf { id } => {
            if id != target_id || *done {
                return n.clone();
            }
            *done = true;
            let kids = if before { vec![leaf(new_id), n.clone()] } else { vec![n.clone(), leaf(new_id)] };
            mk_split(dir, kids, None)
        }
        Node::Split { dir: ndir, children, sizes } => {
            if *ndir == dir && !*done {
                let idx = children
                    .iter()
                    .position(|c| matches!(c, Node::Leaf { id } if id == target_id));
                if let Some(idx) = idx {
                    *done = true;
                    let mut kids = children.clone();
                    let mut sz = sizes.clone();
                    let half = size_at(sizes, idx) / 2.0;
                    // JS: sizes[idx] = half (bei fehlendem Eintrag wird die Liste aufgefuellt)
                    if idx < sz.len() {
                        sz[idx] = half;
                    } else {
                        sz.resize(idx, f64::NAN);
                        sz.push(half);
                    }
                    let at = if before { idx } else { idx + 1 };
                    kids.insert(at, leaf(new_id));
                    sz.insert(at.min(sz.len()), half);
                    return mk_split(*ndir, kids, Some(sz));
                }
            }
            let kids: Vec<Node> = children
                .iter()
                .map(|c| insert_rec(c, target_id, new_id, dir, before, done))
                .collect();
            mk_split(*ndir, kids, Some(sizes.clone()))
        }
    }
}

/// Setzt `new_id` an die Kante des Blattes `target_id`.
pub fn insert_at(node: &Node, target_id: &str, new_id: &str, edge: Edge) -> Node {
    let dir = dir_of(edge);
    let before = is_before(edge);
    let mut done = false;
    let out = insert_rec(node, target_id, new_id, dir, before, &mut done);
    if done {
        flatten(&out)
    } else {
        insert_at_root(node, new_id, edge)
    }
}

fn insert_root_opt(node: Option<&Node>, new_id: &str, edge: Edge) -> Node {
    let node = match node {
        None => return leaf(new_id),
        Some(n) => n,
    };
    let dir = dir_of(edge);
    let before = is_before(edge);
    if let Node::Split { dir: ndir, children, sizes } = node {
        if *ndir == dir {
            let total: f64 = sizes.iter().sum();
            let share = total / children.len() as f64;
            let (kids, sz) = if before {
                let mut k = vec![leaf(new_id)];
                k.extend(children.iter().cloned());
                let mut s = vec![share];
                s.extend(sizes.iter().copied());
                (k, s)
            } else {
                let mut k = children.clone();
                k.push(leaf(new_id));
                let mut s = sizes.clone();
                s.push(share);
                (k, s)
            };
            return mk_split(dir, kids, Some(sz));
        }
    }
    let kids = if before { vec![leaf(new_id), node.clone()] } else { vec![node.clone(), leaf(new_id)] };
    mk_split(dir, kids, None)
}

/// Setzt `new_id` an den Rand des ganzen Baums.
pub fn insert_at_root(node: &Node, new_id: &str, edge: Edge) -> Node {
    insert_root_opt(Some(node), new_id, edge)
}

/// Verschiebt das Blatt `id` an die Kante von `target_id` (oder an den Rand des Baums, wenn `target_id` fehlt).
/// Ist `id == target_id`, kommt der Baum unveraendert zurueck.
pub fn move_leaf(node: &Node, id: &str, target_id: Option<&str>, edge: Edge) -> Node {
    if target_id == Some(id) {
        return node.clone();
    }
    let rest = match remove_leaf(node, id) {
        None => return leaf(id),
        Some(r) => r,
    };
    match target_id {
        Some(t) if !t.is_empty() && has_leaf(&rest, t) => insert_at(&rest, t, id, edge),
        _ => insert_at_root(&rest, id, edge),
    }
}

/// Entfernt unbekannte Blaetter und haengt fehlende hinten an.
pub fn normalize(node: &Node, valid_ids: &[String]) -> Option<Node> {
    let mut out: Option<Node> = Some(node.clone());
    for id in leaves(node) {
        if !valid_ids.contains(&id) {
            out = out.and_then(|o| remove_leaf(&o, &id));
        }
    }
    for id in valid_ids {
        if !has_leaf_opt(out.as_ref(), id) {
            out = Some(insert_root_opt(out.as_ref(), id, Edge::Right));
        }
    }
    out.map(|o| flatten(&o))
}

/// Prueft eine aus den Einstellungen gelesene Struktur (beliebiges JSON).
pub fn is_valid_tree(node: &Value) -> bool {
    let obj = match node.as_object() {
        Some(o) => o,
        None => return false,
    };
    match obj.get("type").and_then(Value::as_str) {
        Some("leaf") => obj.get("id").map_or(false, Value::is_string),
        Some("split") => {
            match obj.get("dir").and_then(Value::as_str) {
                Some("row") | Some("col") => {}
                _ => return false,
            }
            let children = match obj.get("children").and_then(Value::as_array) {
                Some(c) if c.len() >= 2 => c,
                _ => return false,
            };
            let sizes = match obj.get("sizes").and_then(Value::as_array) {
                Some(s) if s.len() == children.len() => s,
                _ => return false,
            };
            if !sizes.iter().all(|s| s.is_number() && s.as_f64().map_or(false, |f| f > 0.0)) {
                return false;
            }
            children.iter().all(is_valid_tree)
        }
        _ => false,
    }
}

/// Setzt die Groessenanteile des Splits, auf den `path` (Liste von Kind-Indizes) zeigt.
pub fn set_sizes_at(node: &Node, path: &[usize], sizes: &[f64]) -> Node {
    match path.split_first() {
        None => match node {
            Node::Split { dir, children, .. } => Node::Split {
                dir: *dir,
                children: children.clone(),
                sizes: sizes.to_vec(),
            },
            Node::Leaf { .. } => node.clone(),
        },
        Some((i, rest)) => match node {
            Node::Split { dir, children, sizes: old } => Node::Split {
                dir: *dir,
                children: children
                    .iter()
                    .enumerate()
                    .map(|(k, c)| if k == *i { set_sizes_at(c, rest, sizes) } else { c.clone() })
                    .collect(),
                sizes: old.clone(),
            },
            // JS wuerde hier an `children` scheitern; ein Blatt hat keine Kinder.
            Node::Leaf { .. } => node.clone(),
        },
    }
}

/// Gleiche Anordnung der Bereiche? Die Groessenanteile zaehlen nicht.
pub fn same_structure(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Leaf { id: x }, Node::Leaf { id: y }) => x == y,
        (
            Node::Split { dir: d1, children: c1, .. },
            Node::Split { dir: d2, children: c2, .. },
        ) => d1 == d2 && c1.len() == c2.len() && c1.iter().zip(c2).all(|(x, y)| same_structure(x, y)),
        _ => false,
    }
}

/// Ein Platz zum Ablegen: Blatt `target_id` (oder `None` fuer den Rand des Baums) und Kante.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub target_id: Option<String>,
    pub edge: Edge,
}

/// Ergibt das Ablegen von `id` an Platz `p1` dieselbe Anordnung wie an Platz `p2`?
/// `id` darf neu sein. Dient dazu, bei gleichem Ergebnis nur einen Vorschlag zu zeigen.
pub fn same_layout(tree: &Node, id: &str, p1: &Place, p2: &Place) -> bool {
    same_structure(
        &move_leaf(tree, id, p1.target_id.as_deref(), p1.edge),
        &move_leaf(tree, id, p2.target_id.as_deref(), p2.edge),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(t: &Node) -> Vec<String> {
        leaves(t)
    }
    fn sv(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn parts(t: &Node) -> (Dir, &Vec<Node>, &Vec<f64>) {
        match t {
            Node::Split { dir, children, sizes } => (*dir, children, sizes),
            _ => panic!("kein Split"),
        }
    }
    fn is_split(t: &Node) -> bool {
        matches!(t, Node::Split { .. })
    }
    fn is_leaf(t: &Node) -> bool {
        matches!(t, Node::Leaf { .. })
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    // ---- dock-model.test.js ----

    #[test]
    fn einzelnes_blatt() {
        assert_eq!(ids(&leaf("a")), sv(&["a"]));
        assert!(has_leaf(&leaf("a"), "a"));
    }

    #[test]
    fn insert_at_rechts_macht_eine_zeile_mit_zwei_bereichen() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert!(is_split(&t));
        assert_eq!(parts(&t).0, Dir::Row);
        assert_eq!(ids(&t), sv(&["a", "b"]));
    }

    #[test]
    fn insert_at_links_setzt_den_neuen_bereich_davor() {
        assert_eq!(ids(&insert_at(&leaf("a"), "a", "b", Edge::Left)), sv(&["b", "a"]));
    }

    #[test]
    fn insert_at_unten_macht_eine_spalte() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Bottom);
        assert_eq!(parts(&t).0, Dir::Col);
        assert_eq!(ids(&t), sv(&["a", "b"]));
    }

    #[test]
    fn gleiche_richtung_wird_zusammengefasst_anteil_halbiert() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = insert_at(&t, "a", "c", Edge::Right);
        let (_, children, sizes) = parts(&t);
        assert_eq!(children.len(), 3);
        assert_eq!(ids(&t), sv(&["a", "c", "b"]));
        assert!(near(sizes[0], 0.5));
        assert!(near(sizes[1], 0.5));
        assert!(near(sizes[2], 1.0));
    }

    #[test]
    fn andere_richtung_schachtelt() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = insert_at(&t, "b", "c", Edge::Bottom);
        let (dir, children, _) = parts(&t);
        assert_eq!(dir, Dir::Row);
        assert!(is_split(&children[1]));
        assert_eq!(parts(&children[1]).0, Dir::Col);
        assert_eq!(ids(&t), sv(&["a", "b", "c"]));
    }

    #[test]
    fn insert_at_root_setzt_an_den_rand_des_ganzen_baums() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = insert_at_root(&t, "c", Edge::Bottom);
        assert_eq!(parts(&t).0, Dir::Col);
        assert_eq!(ids(&t), sv(&["a", "b", "c"]));
        let t = insert_at_root(&leaf("x"), "y", Edge::Left);
        assert_eq!(ids(&t), sv(&["y", "x"]));
    }

    #[test]
    fn remove_leaf_faltet_splits_mit_einem_kind_zusammen() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert_eq!(remove_leaf(&t, "b"), Some(leaf("a")));
        assert_eq!(remove_leaf(&leaf("a"), "a"), None);
    }

    #[test]
    fn remove_leaf_fasst_verschachtelte_gleiche_richtungen_zusammen() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = insert_at(&t, "b", "c", Edge::Bottom);
        let t = remove_leaf(&t, "c").unwrap();
        assert!(is_split(&t));
        assert!(parts(&t).1.iter().all(is_leaf));
    }

    #[test]
    fn move_leaf_verschiebt_an_die_kante_eines_anderen_bereichs() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = move_leaf(&t, "a", Some("b"), Edge::Bottom);
        assert_eq!(parts(&t).0, Dir::Col);
        assert_eq!(ids(&t), sv(&["b", "a"]));
    }

    #[test]
    fn move_leaf_ohne_ziel_setzt_an_den_rand() {
        let mut t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        t = move_leaf(&t, "a", None, Edge::Right);
        assert_eq!(ids(&t), sv(&["b", "a"]));
    }

    #[test]
    fn move_leaf_auf_sich_selbst_aendert_nichts() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert_eq!(move_leaf(&t, "a", Some("a"), Edge::Left), t);
    }

    #[test]
    fn normalize_entfernt_unbekannte_und_ergaenzt_fehlende() {
        let mut t = insert_at(&leaf("a"), "a", "x", Edge::Right);
        t = normalize(&t, &sv(&["a", "b"])).unwrap();
        let mut l = ids(&t);
        l.sort();
        assert_eq!(l, sv(&["a", "b"]));
    }

    #[test]
    fn is_valid_tree_faelle() {
        let l = |id: &str| serde_json::to_value(leaf(id)).unwrap();
        assert!(is_valid_tree(&l("a")));
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert!(is_valid_tree(&serde_json::to_value(&t).unwrap()));
        assert!(!is_valid_tree(&json!({ "type": "split", "dir": "row", "children": [l("a")], "sizes": [1] })));
        assert!(!is_valid_tree(&Value::Null));
        assert!(!is_valid_tree(&json!({ "type": "split", "dir": "x", "children": [l("a"), l("b")], "sizes": [1, 1] })));
    }

    #[test]
    fn set_sizes_at_faelle() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        let t2 = set_sizes_at(&t, &[], &[3.0, 1.0]);
        assert_eq!(parts(&t2).2, &vec![3.0, 1.0]);
        assert_eq!(parts(&t).2, &vec![1.0, 1.0]);
    }

    // ---- dock-same-layout.test.js ----

    fn place(target: Option<&str>, edge: Edge) -> Place {
        Place { target_id: target.map(|s| s.to_string()), edge }
    }

    #[test]
    fn ein_bereich_rand_des_bereichs_und_rand_des_layouts_ergeben_dasselbe() {
        let t = leaf("a");
        for edge in EDGES {
            assert!(same_layout(&t, "__neu__", &place(Some("a"), edge), &place(None, edge)));
        }
    }

    #[test]
    fn linker_bereich_linker_rand_gleich() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right); // a | b
        assert!(same_layout(&t, "__neu__", &place(Some("a"), Edge::Left), &place(None, Edge::Left)));
    }

    #[test]
    fn rechter_bereich_linker_rand_verschieden() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert!(!same_layout(&t, "__neu__", &place(Some("b"), Edge::Left), &place(None, Edge::Left)));
    }

    #[test]
    fn unten_am_linken_bereich_ist_etwas_anderes_als_unten_am_layout() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        assert!(!same_layout(&t, "__neu__", &place(Some("a"), Edge::Bottom), &place(None, Edge::Bottom)));
    }

    #[test]
    fn einen_vorhandenen_bereich_verschieben() {
        let t = insert_at(&leaf("a"), "a", "b", Edge::Right);
        // b nach rechts an a oder an den Rand: b steht schon rechts, beides gleich
        assert!(same_layout(&t, "b", &place(Some("a"), Edge::Right), &place(None, Edge::Right)));
    }

    #[test]
    fn same_structure_ignoriert_die_groessen() {
        let a = insert_at(&leaf("a"), "a", "b", Edge::Right);
        let b = set_sizes_at(&a, &[], &[3.0, 1.0]);
        assert!(same_structure(&a, &b));
    }

    #[test]
    fn same_structure_erkennt_andere_reihenfolge() {
        let a = insert_at(&leaf("a"), "a", "b", Edge::Right);
        let b = insert_at(&leaf("a"), "a", "b", Edge::Left);
        assert!(!same_structure(&a, &b));
    }

    // ---- JSON-Form (Einstellung dockLayout) ----

    #[test]
    fn json_form_wie_im_original() {
        let v = json!({"type":"split","dir":"row","children":[{"type":"leaf","id":"a1"},{"type":"leaf","id":"a2"}],"sizes":[1,1]});
        let n: Node = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(n, insert_at(&leaf("a1"), "a1", "a2", Edge::Right));
        assert_eq!(serde_json::to_value(&n).unwrap(), v);
        assert_eq!(serde_json::to_value(leaf("a1")).unwrap(), json!({"type":"leaf","id":"a1"}));
    }
}
