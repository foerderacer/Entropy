//! Vorbild: src/modules/icon-toolbar.js (reine Teile: Standard-Knoepfe, Reihenfolge, Umsortieren).
//! Tests: test/icon-toolbar.test.js, test/icon-toolbar-defaults.test.js

/// Ein Knopf der Markdown-Leiste ({ id, label, title, cmd, cls }).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub id: &'static str,
    pub label: &'static str,
    pub title: &'static str,
    pub cmd: &'static str,
    pub cls: Option<&'static str>,
}

const fn t(id: &'static str, label: &'static str, title: &'static str, cmd: &'static str, cls: Option<&'static str>) -> Tool {
    Tool { id, label, title, cmd, cls }
}

pub const DEFAULT_TOOLS: [Tool; 10] = [
    t("bold", "B", "Fett", "format:bold", Some("it-bold")),
    t("italic", "I", "Kursiv", "format:italic", Some("it-italic")),
    t("code", "</>", "Code", "format:code", None),
    t("heading", "H", "Ueberschrift", "format:heading", Some("it-heading")),
    t("list", "•", "Liste", "format:list", None),
    t("ordered-list", "1.", "Nummerierung", "format:ordered-list", None),
    t("table", "Tab", "Tabelle einfuegen", "table:wizard", None),
    t("formula", "fx", "Formel einfuegen", "formula:open", Some("it-formula")),
    t("image", "Img", "Bild einfuegen", "insert:image", None),
    t("link", "Lnk", "Link einfuegen", "insert:link", None),
];

/// loadOrder(): gespeicherte Reihenfolge (Einstellung `iconToolbarOrder`), fehlende
/// bekannte Ids hinten angehaengt; ohne gespeicherte Liste die Standard-Reihenfolge.
pub fn load_order(saved: &serde_json::Value) -> Vec<String> {
    match saved {
        serde_json::Value::Array(arr) => {
            // ABWEICHUNG: Eintraege, die keine Zeichenketten sind, werden verworfen
            // (JS behielt sie in der Liste; sie passten ohnehin zu keinem Knopf).
            let mut order: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            for tool in DEFAULT_TOOLS.iter() {
                if !order.iter().any(|x| x == tool.id) {
                    order.push(tool.id.to_string());
                }
            }
            order
        }
        _ => DEFAULT_TOOLS.iter().map(|t| t.id.to_string()).collect(),
    }
}

/// getOrderedTools(): Knoepfe in der Reihenfolge `order`, unbekannte Ids entfallen.
pub fn ordered_tools(order: &[String]) -> Vec<&'static Tool> {
    order.iter().filter_map(|id| DEFAULT_TOOLS.iter().find(|t| t.id == id)).collect()
}

/// reorder(srcId, targetId): Quelle an die Stelle des Ziels. false = unbekannte Id (nichts geaendert).
pub fn reorder(order: &mut Vec<String>, src_id: &str, target_id: &str) -> bool {
    let src_idx = order.iter().position(|x| x == src_id);
    let target_idx = order.iter().position(|x| x == target_id);
    let (Some(s), Some(t)) = (src_idx, target_idx) else { return false };
    order.remove(s);
    order.insert(t, src_id.to_string());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }
    fn r(order: &[&str], src: &str, target: &str) -> Vec<String> {
        let mut o = v(order);
        reorder(&mut o, src, target);
        o
    }

    // icon-toolbar-defaults.test.js
    #[test]
    fn hat_10_standard_buttons() {
        assert_eq!(DEFAULT_TOOLS.len(), 10);
    }
    #[test]
    fn enthaelt_list_und_ordered_list() {
        let cmds: Vec<_> = DEFAULT_TOOLS.iter().map(|t| t.cmd).collect();
        assert!(cmds.contains(&"format:list"));
        assert!(cmds.contains(&"format:ordered-list"));
    }
    #[test]
    fn keine_viewer_features() {
        let ids: Vec<_> = DEFAULT_TOOLS.iter().map(|t| t.id).collect();
        for x in ["zoom", "theme", "split"] {
            assert!(!ids.contains(&x));
        }
    }
    #[test]
    fn keine_trennzeichen() {
        // Tool kennt keinen Typ "separator"; jeder Eintrag ist ein Knopf mit Befehl.
        assert!(DEFAULT_TOOLS.iter().all(|t| !t.cmd.is_empty()));
    }
    #[test]
    fn bold_an_erster_stelle() {
        assert_eq!(DEFAULT_TOOLS[0].id, "bold");
    }

    // icon-toolbar.test.js
    #[test]
    fn sortiert_per_drag_um() {
        assert_eq!(r(&["bold", "italic", "code"], "code", "bold"), v(&["code", "bold", "italic"]));
    }
    #[test]
    fn verschiebt_ans_ende() {
        assert_eq!(r(&["a", "b", "c"], "a", "c"), v(&["b", "c", "a"]));
    }
    #[test]
    fn ignoriert_unbekannte_ids() {
        assert_eq!(r(&["a", "b"], "x", "a"), v(&["a", "b"]));
    }
    #[test]
    fn gleiche_quelle_und_ziel() {
        assert_eq!(r(&["a", "b", "c"], "b", "b"), v(&["a", "b", "c"]));
    }
    #[test]
    fn jedes_tool_hat_befehl() {
        for t in DEFAULT_TOOLS.iter() {
            assert!(!t.cmd.is_empty());
        }
    }

    // loadOrder / getOrderedTools
    #[test]
    fn reihenfolge_laden() {
        assert_eq!(load_order(&serde_json::Value::Null).len(), 10);
        let o = load_order(&serde_json::json!(["link", "bold", "gibts-nicht"]));
        assert_eq!(&o[..3], &v(&["link", "bold", "gibts-nicht"])[..]);
        assert_eq!(o.len(), 11);
        let tools = ordered_tools(&o);
        assert_eq!(tools.len(), 10);
        assert_eq!(tools[0].id, "link");
        assert_eq!(tools[1].id, "bold");
        assert_eq!(tools[2].id, "italic");
    }
}
