//! Vorbild: src/modules/flowchart-wizard.js (reine Logik: Mermaid-Flowchart-Text)
//! Test-Vorbild: test/flowchart-wizard.test.js

/// Knotentyp: (id, Beschriftung im Dialog)
pub const NODE_TYPES: [(&str, &str); 5] = [
    ("process", "Prozess"),
    ("decision", "Entscheidung"),
    ("start-end", "Start/Ende"),
    ("io", "Ein-/Ausgabe"),
    ("subroutine", "Unterprogramm"),
];

/// Richtungen: (Wert, Beschriftung)
pub const DIRECTIONS: [(&str, &str); 4] = [
    ("TD", "Oben nach Unten"),
    ("LR", "Links nach Rechts"),
    ("BT", "Unten nach Oben"),
    ("RL", "Rechts nach Links"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub text: String,
    pub node_type: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub from: String,
    pub to: String,
    pub label: String,
}

/// `NODE_TYPES[..].shape(id, text)`; unbekannter Typ = "process".
pub fn node_shape(node_type: &str, id: &str, text: &str) -> String {
    match node_type {
        "decision" => format!("{id}{{{text}}}"),
        "start-end" => format!("{id}([{text}])"),
        "io" => format!("{id}[/{text}/]"),
        "subroutine" => format!("{id}[[{text}]]"),
        _ => format!("{id}[{text}]"),
    }
}

pub fn default_nodes() -> Vec<Node> {
    let n = |id: &str, text: &str, t: &str| Node { id: id.into(), text: text.into(), node_type: t.into() };
    vec![
        n("A", "Start", "start-end"),
        n("B", "Entscheidung?", "decision"),
        n("C", "Aktion", "process"),
        n("D", "Ende", "start-end"),
    ]
}

pub fn default_connections() -> Vec<Connection> {
    let c = |f: &str, t: &str, l: &str| Connection { from: f.into(), to: t.into(), label: l.into() };
    vec![c("A", "B", ""), c("B", "C", "Ja"), c("B", "D", "Nein"), c("C", "D", "")]
}

/// `String.fromCharCode(nextId.charCodeAt(0) + 1)`
pub fn next_node_id(id: &str) -> String {
    let first = id.encode_utf16().next().map(|u| u as u32).unwrap_or(0);
    char::from_u32(first + 1).map(|c| c.to_string()).unwrap_or_default()
}

/// `generateCode()` des Dialogs
pub fn generate_flowchart(direction: &str, nodes: &[Node], connections: &[Connection]) -> String {
    let mut lines = vec![format!("flowchart {direction}")];
    for node in nodes {
        lines.push(format!("  {}", node_shape(&node.node_type, &node.id, &node.text)));
    }
    for conn in connections {
        if !conn.label.is_empty() {
            lines.push(format!("  {} -->|{}| {}", conn.from, conn.label, conn.to));
        } else {
            lines.push(format!("  {} --> {}", conn.from, conn.to));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(id: &str, text: &str, t: &str) -> Node {
        Node { id: id.into(), text: text.into(), node_type: t.into() }
    }
    fn c(f: &str, t: &str, l: &str) -> Connection {
        Connection { from: f.into(), to: t.into(), label: l.into() }
    }

    #[test]
    fn gueltige_syntax() {
        let code = generate_flowchart("TD", &[n("A", "Start", "start-end")], &[]);
        assert!(code.contains("flowchart TD"));
        assert!(code.contains("A([Start])"));
    }
    #[test]
    fn entscheidung_raute() {
        let code = generate_flowchart("TD", &[n("B", "Ja oder Nein?", "decision")], &[]);
        assert!(code.contains("B{Ja oder Nein?}"));
    }
    #[test]
    fn verbindung_mit_beschriftung() {
        let code = generate_flowchart(
            "LR",
            &[n("A", "Start", "start-end"), n("B", "Ende", "start-end")],
            &[c("A", "B", "weiter")],
        );
        assert!(code.contains("A -->|weiter| B"));
    }
    #[test]
    fn verbindung_ohne_beschriftung() {
        let code = generate_flowchart("TD", &[n("A", "X", "process"), n("B", "Y", "process")], &[c("A", "B", "")]);
        assert!(code.contains("A --> B"));
        assert!(!code.contains("-->|"));
    }
    #[test]
    fn entscheidungsbaum() {
        let nodes = [
            n("A", "Start", "start-end"),
            n("B", "Bedingung?", "decision"),
            n("C", "Aktion A", "process"),
            n("D", "Aktion B", "process"),
        ];
        let conns = [c("A", "B", ""), c("B", "C", "Ja"), c("B", "D", "Nein")];
        let code = generate_flowchart("TD", &nodes, &conns);
        assert!(code.contains("B{Bedingung?}"));
        assert!(code.contains("B -->|Ja| C"));
        assert!(code.contains("B -->|Nein| D"));
    }
    #[test]
    fn alle_richtungen() {
        for dir in ["TD", "LR", "BT", "RL"] {
            let code = generate_flowchart(dir, &[n("A", "X", "process")], &[]);
            assert!(code.contains(&format!("flowchart {dir}")));
        }
    }
    #[test]
    fn io_knoten() {
        assert!(generate_flowchart("TD", &[n("A", "Eingabe", "io")], &[]).contains("A[/Eingabe/]"));
    }
    #[test]
    fn unterprogramm_knoten() {
        assert!(generate_flowchart("TD", &[n("A", "Sub", "subroutine")], &[]).contains("A[[Sub]]"));
    }
    #[test]
    fn unbekannter_typ_ist_prozess() {
        assert!(generate_flowchart("TD", &[n("A", "X", "zzz")], &[]).contains("  A[X]"));
    }
    #[test]
    fn standard_diagramm() {
        let code = generate_flowchart("TD", &default_nodes(), &default_connections());
        assert_eq!(
            code,
            "flowchart TD\n  A([Start])\n  B{Entscheidung?}\n  C[Aktion]\n  D([Ende])\n  A --> B\n  B -->|Ja| C\n  B -->|Nein| D\n  C --> D"
        );
    }
    #[test]
    fn naechste_id() {
        assert_eq!(next_node_id("E"), "F");
    }
}
