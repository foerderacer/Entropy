//! Vorbild: src/logic/tab-model.js
//! Reiter: Reihenfolge (Angeheftete zuerst, Gruppen nebeneinander), Mehrfachauswahl,
//! Schliessen-Ziele. Reine Logik ohne DOM. Ein Reiter ist { id, pinned?, group? }.
//! Die Funktionen sind generisch ueber den Reiter-Typ: er implementiert `TabItem`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupColor {
    pub id: &'static str,
    pub label: &'static str,
    pub color: &'static str,
}

pub const GROUP_COLORS: [GroupColor; 5] = [
    GroupColor { id: "blue", label: "Blau", color: "#3b82f6" },
    GroupColor { id: "green", label: "Gruen", color: "#22a06b" },
    GroupColor { id: "yellow", label: "Gelb", color: "#e0a800" },
    GroupColor { id: "red", label: "Rot", color: "#e5484d" },
    GroupColor { id: "violet", label: "Violett", color: "#8b5cf6" },
];

/// Farbe einer Gruppe (`None`, wenn die Gruppe unbekannt ist).
pub fn group_color(id: &str) -> Option<&'static str> {
    GROUP_COLORS.iter().find(|g| g.id == id).map(|g| g.color)
}

/// Schnittstelle eines Reiters. `group()` liefert `None` fuer keine Gruppe (JS: leer/undefined).
pub trait TabItem {
    type Id: Clone + PartialEq;
    fn id(&self) -> Self::Id;
    fn pinned(&self) -> bool;
    fn group(&self) -> Option<&str>;
}

/// Gruppe, sofern gesetzt und nicht leer (JS: truthy).
fn group_of<T: TabItem>(t: &T) -> Option<&str> {
    t.group().filter(|g| !g.is_empty())
}

/// Anzeigereihenfolge: Angeheftete zuerst (in ihrer Reihenfolge), danach die uebrigen.
/// Reiter derselben Gruppe stehen nebeneinander, an der Stelle ihres ersten Mitglieds.
pub fn order_tabs<T: TabItem>(tabs: &[T]) -> Vec<&T> {
    let pinned: Vec<&T> = tabs.iter().filter(|t| t.pinned()).collect();
    let rest: Vec<&T> = tabs.iter().filter(|t| !t.pinned()).collect();
    let mut placed: Vec<T::Id> = Vec::new();
    let mut out: Vec<&T> = Vec::new();
    for &t in &rest {
        if placed.contains(&t.id()) {
            continue;
        }
        match group_of(t) {
            Some(g) => {
                for &m in &rest {
                    if group_of(m) == Some(g) && !placed.contains(&m.id()) {
                        out.push(m);
                        placed.push(m.id());
                    }
                }
            }
            None => {
                out.push(t);
                placed.push(t.id());
            }
        }
    }
    let mut result = pinned;
    result.extend(out);
    result
}

/// Ids von anchor bis target (beide eingeschlossen) in der Reihenfolge der Liste.
pub fn select_range<T: TabItem>(tabs: &[T], anchor_id: &T::Id, target_id: &T::Id) -> Vec<T::Id> {
    let ids: Vec<T::Id> = tabs.iter().map(|t| t.id()).collect();
    let a = ids.iter().position(|x| x == anchor_id);
    let b = ids.iter().position(|x| x == target_id);
    match (a, b) {
        (Some(a), Some(b)) => {
            let (from, to) = if a <= b { (a, b) } else { (b, a) };
            ids[from..=to].to_vec()
        }
        (None, Some(_)) => vec![target_id.clone()],
        _ => Vec::new(),
    }
}

/// Strg-Klick: entfernt `id` aus der Auswahl, falls vorhanden, sonst haengt sie an.
pub fn toggle_id<I: Clone + PartialEq>(selection: &[I], id: I) -> Vec<I> {
    if selection.contains(&id) {
        selection.iter().filter(|x| **x != id).cloned().collect()
    } else {
        let mut out = selection.to_vec();
        out.push(id);
        out
    }
}

/// Welche Reiter schliesst ein Menuepunkt?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseMode {
    /// der angeklickte Reiter bzw. die ganze Auswahl, wenn er dazugehoert
    SelfTab,
    /// alle ausser dem angeklickten bzw. der Auswahl; Angeheftete bleiben
    Others,
    /// alle; Angeheftete bleiben
    All,
}

/// Schliessen-Ziele (JS `closeTargets`). `selection` leer, wenn keine Mehrfachauswahl.
pub fn close_targets<T: TabItem>(tabs: &[T], mode: CloseMode, tab_id: &T::Id, selection: &[T::Id]) -> Vec<T::Id> {
    let group: Vec<T::Id> = if selection.contains(tab_id) { selection.to_vec() } else { vec![tab_id.clone()] };
    let in_group = |t: &T| group.contains(&t.id());
    match mode {
        CloseMode::SelfTab => tabs.iter().filter(|t| in_group(t)).map(|t| t.id()).collect(),
        CloseMode::Others => tabs.iter().filter(|t| !in_group(t) && !t.pinned()).map(|t| t.id()).collect(),
        CloseMode::All => tabs.iter().filter(|t| !t.pinned()).map(|t| t.id()).collect(),
    }
}

/// Welcher Reiter wird aktiv, wenn `closed_ids` geschlossen werden? `None`, wenn keiner uebrig bleibt.
pub fn next_active<T: TabItem>(tabs: &[T], closed_ids: &[T::Id], active_id: &T::Id) -> Option<T::Id> {
    let remaining: Vec<T::Id> = tabs.iter().map(|t| t.id()).filter(|id| !closed_ids.contains(id)).collect();
    let first = remaining.first()?.clone();
    if !closed_ids.contains(active_id) {
        return Some(active_id.clone());
    }
    // ABWEICHUNG: JS wuerde bei unbekannter activeId auf tabs[-1] zugreifen (Fehler);
    // hier faellt die Auswahl auf den ersten verbleibenden Reiter.
    let Some(idx) = tabs.iter().position(|t| t.id() == *active_id) else {
        return Some(first);
    };
    for t in &tabs[idx..] {
        if !closed_ids.contains(&t.id()) {
            return Some(t.id());
        }
    }
    for t in tabs[..=idx].iter().rev() {
        if !closed_ids.contains(&t.id()) {
            return Some(t.id());
        }
    }
    Some(first)
}

/// Name fuer einen angehefteten (schmalen) Reiter: hoechstens `max` UTF-16-Einheiten (JS `length`),
/// das letzte Zeichen wird durch `…` ersetzt.
// ABWEICHUNG: Beim Abschneiden wird ein Surrogatpaar nicht geteilt (JS wuerde ein Teil-Surrogat lassen).
pub fn short_name(name: &str, max: usize) -> String {
    if name.encode_utf16().count() <= max {
        return name.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut units = 0;
    let mut out = String::new();
    for c in name.chars() {
        if units + c.len_utf16() > keep {
            break;
        }
        units += c.len_utf16();
        out.push(c);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct T {
        id: i32,
        pinned: bool,
        group: Option<&'static str>,
    }

    impl TabItem for T {
        type Id = i32;
        fn id(&self) -> i32 {
            self.id
        }
        fn pinned(&self) -> bool {
            self.pinned
        }
        fn group(&self) -> Option<&str> {
            self.group
        }
    }

    fn t(id: i32) -> T {
        T { id, pinned: false, group: None }
    }

    fn pinned(id: i32) -> T {
        T { id, pinned: true, group: None }
    }

    fn grouped(id: i32, g: &'static str) -> T {
        T { id, pinned: false, group: Some(g) }
    }

    fn ids(v: &[&T]) -> Vec<i32> {
        v.iter().map(|t| t.id).collect()
    }

    #[test]
    fn fuenf_gruppenfarben() {
        assert_eq!(GROUP_COLORS.len(), 5);
        assert!(group_color("red").unwrap().starts_with('#'));
        assert_eq!(group_color("nix"), None);
    }

    #[test]
    fn angeheftete_stehen_links() {
        let tabs = [t(1), pinned(2), t(3), pinned(4)];
        assert_eq!(ids(&order_tabs(&tabs)), vec![2, 4, 1, 3]);
    }

    #[test]
    fn gruppen_stehen_nebeneinander() {
        let tabs = [grouped(1, "red"), t(2), grouped(3, "red"), t(4)];
        assert_eq!(ids(&order_tabs(&tabs)), vec![1, 3, 2, 4]);
    }

    #[test]
    fn auswahl_von_bis_in_beide_richtungen() {
        let tabs = [t(1), t(2), t(3), t(4)];
        assert_eq!(select_range(&tabs, &2, &4), vec![2, 3, 4]);
        assert_eq!(select_range(&tabs, &4, &2), vec![2, 3, 4]);
        assert_eq!(select_range(&tabs, &9, &3), vec![3]);
    }

    #[test]
    fn strg_klick_schaltet_um() {
        assert_eq!(toggle_id(&[1], 2), vec![1, 2]);
        assert_eq!(toggle_id(&[1, 2], 1), vec![2]);
    }

    #[test]
    fn schliessen_angeheftete_bleiben_bei_andere_und_alle() {
        let tabs = [pinned(1), t(2), t(3), t(4)];
        assert_eq!(close_targets(&tabs, CloseMode::Others, &2, &[]), vec![3, 4]);
        assert_eq!(close_targets(&tabs, CloseMode::All, &2, &[]), vec![2, 3, 4]);
        assert_eq!(close_targets(&tabs, CloseMode::SelfTab, &1, &[]), vec![1]);
    }

    #[test]
    fn schliessen_wirkt_auf_die_ganze_auswahl() {
        let tabs = [t(1), t(2), t(3), t(4)];
        assert_eq!(close_targets(&tabs, CloseMode::SelfTab, &2, &[2, 3]), vec![2, 3]);
        assert_eq!(close_targets(&tabs, CloseMode::Others, &2, &[2, 3]), vec![1, 4]);
        assert_eq!(close_targets(&tabs, CloseMode::SelfTab, &1, &[2, 3]), vec![1]);
    }

    #[test]
    fn naechster_aktiver_reiter() {
        let tabs = [t(1), t(2), t(3)];
        assert_eq!(next_active(&tabs, &[2], &2), Some(3));
        assert_eq!(next_active(&tabs, &[3], &3), Some(2));
        assert_eq!(next_active(&tabs, &[1], &2), Some(2));
        assert_eq!(next_active(&tabs, &[1, 2, 3], &2), None);
    }

    #[test]
    fn gekuerzter_name_fuer_angeheftete_reiter() {
        assert_eq!(short_name("Bericht.md", 8), "Bericht…");
        assert_eq!(short_name("a.md", 8), "a.md");
    }
}
