//! Vorbild: src/logic/session-model.js
//!
//! Letzter Stand beim Beenden (reine Logik, ohne DOM): alle Reiter je Bereich mit
//! Reihenfolge, aktivem Reiter, Anheften, Gruppe, Zoom, Cursor und Scrollposition,
//! dazu das Layout der Bereiche.
//!
//! Gespeichert wird als Version 2 (JSON, Einstellung wie im Original):
//!   `{ v: 2, tree, active: <Bereichs-Id>,
//!      areas: { <id>: { viewMode, split, active: <Index des aktiven Reiters>, tabs: [Reiter] } } }`
//! Reiter: `{ path, viewer, name, draftId, pinned, group, zoom, cursor, scroll }`
//!
//! Version 1 (erste Fassung von 1.0.4) kannte nur angeheftete Dateien je Bereich; sie
//! wird beim Lesen in Version 2 umgesetzt.

use crate::dock_model::{is_valid_tree, leaves, Node};
use crate::tab_model::GROUP_COLORS;
use crate::zoom_model::clamp_zoom;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const SESSION_VERSION: u32 = 2;

const VIEW_MODES: [&str; 3] = ["split", "editor", "preview"];
const VIEWERS: [&str; 2] = ["pdf", "sheet"];

/// Reiter im gespeicherten Stand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionTab {
    pub path: Option<String>,
    pub viewer: Option<String>,
    pub name: String,
    #[serde(rename = "draftId")]
    pub draft_id: Option<String>,
    pub pinned: bool,
    pub group: Option<String>,
    pub zoom: f64,
    pub cursor: Option<f64>,
    pub scroll: Option<f64>,
}

/// Bereich im gespeicherten Stand. `active` = -1, wenn kein Reiter aktiv ist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionArea {
    #[serde(rename = "viewMode")]
    pub view_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<f64>,
    pub active: i64,
    pub tabs: Vec<SessionTab>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub v: u32,
    pub tree: Node,
    pub areas: BTreeMap<String, SessionArea>,
    pub active: String,
}

/// Der Teil eines Reiters, den `shouldPersistTab`/`specFromTab` lesen
/// (`tab.meta.path`, `tab.meta.viewer`, `tab.dirty`, `tab.draftId`, `tab.name`, `tab.pinned`, `tab.group`, `tab.zoom`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabSnapshot {
    pub path: Option<String>,
    pub viewer: Option<String>,
    pub name: Option<String>,
    pub draft_id: Option<String>,
    pub dirty: bool,
    pub pinned: bool,
    pub group: Option<String>,
    pub zoom: Option<f64>,
}

/// JS-Wahrheitswert.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map_or(false, |f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `Number(v)` fuer JSON-Werte (Arrays/Objekte: NaN).
fn to_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        _ => f64::NAN,
    }
}

fn num(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|f| f.is_finite() && *f >= 0.0),
        _ => None,
    }
}

fn non_empty_str(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// Bringt einen aus den Einstellungen gelesenen Reiter in Form oder gibt `None` zurueck.
pub fn sanitize_tab(raw: &Value) -> Option<SessionTab> {
    let raw = raw.as_object()?;
    let path = non_empty_str(raw.get("path"));
    let draft_id = non_empty_str(raw.get("draftId"));
    let viewer = match raw.get("viewer") {
        Some(Value::String(s)) if VIEWERS.contains(&s.as_str()) => Some(s.clone()),
        _ => None,
    };
    // Ohne Pfad gibt es den Reiter nur als Entwurf (nie als Viewer)
    if path.is_none() && (draft_id.is_none() || viewer.is_some()) {
        return None;
    }
    let group = match raw.get("group") {
        Some(Value::String(g)) if GROUP_COLORS.iter().any(|c| c.id == g.as_str()) => Some(g.clone()),
        _ => None,
    };
    // raw.zoom ?? 100
    let zoom = match raw.get("zoom") {
        None | Some(Value::Null) => 100.0,
        Some(z) => to_number(z),
    };
    Some(SessionTab {
        path,
        viewer,
        name: match raw.get("name") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        },
        draft_id,
        pinned: truthy(raw.get("pinned")),
        group,
        zoom: clamp_zoom(zoom) as f64,
        cursor: num(raw.get("cursor")),
        scroll: num(raw.get("scroll")),
    })
}

fn sanitize_area(raw: &Map<String, Value>, tabs: Vec<SessionTab>) -> SessionArea {
    let active = match raw.get("active").and_then(Value::as_f64) {
        Some(a) if a.fract() == 0.0 && a >= 0.0 && (a as usize) < tabs.len() => a as i64,
        _ => -1,
    };
    SessionArea {
        view_mode: match raw.get("viewMode") {
            Some(Value::String(m)) if VIEW_MODES.contains(&m.as_str()) => m.clone(),
            _ => "split".to_string(),
        },
        split: raw
            .get("split")
            .and_then(Value::as_f64)
            .filter(|s| *s > 0.0 && *s < 100.0),
        active,
        tabs,
    }
}

/// Liest einen gespeicherten Stand (Version 1 oder 2). Ungueltig: `None`.
pub fn normalize_session(saved: &Value) -> Option<Session> {
    let saved = saved.as_object()?;
    let tree_v = saved.get("tree")?;
    if !is_valid_tree(tree_v) {
        return None;
    }
    // `!saved.areas || typeof saved.areas !== 'object'` (Arrays zaehlen in JS als Objekt)
    let areas_v = saved.get("areas")?;
    if !areas_v.is_object() && !areas_v.is_array() {
        return None;
    }
    let v = saved.get("v").and_then(Value::as_f64)?;
    if v != 1.0 && v != SESSION_VERSION as f64 {
        return None;
    }
    let tree: Node = serde_json::from_value(tree_v.clone()).ok()?;
    let empty = Map::new();

    let mut areas = BTreeMap::new();
    let tree_leaves = leaves(&tree);
    for id in &tree_leaves {
        // saved.areas[id] || {}
        let raw = areas_v
            .as_object()
            .and_then(|o| o.get(id))
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        if v == 1.0 {
            let mut files: Vec<Value> = Vec::new();
            for key in ["pinned", "pinnedViewers"] {
                if let Some(Value::Array(a)) = raw.get(key) {
                    files.extend(a.iter().map(|p| json!({ "path": p })));
                }
            }
            // v1 hat die Art des Viewers nicht gespeichert; sie ergibt sich beim Oeffnen aus der Endung
            let list: Vec<SessionTab> = files
                .into_iter()
                .filter_map(|mut f| {
                    f["pinned"] = Value::Bool(true);
                    sanitize_tab(&f)
                })
                .collect();
            areas.insert(id.clone(), sanitize_area(&empty, list));
        } else {
            let list: Vec<SessionTab> = match raw.get("tabs") {
                Some(Value::Array(a)) => a.iter().filter_map(sanitize_tab).collect(),
                _ => Vec::new(),
            };
            areas.insert(id.clone(), sanitize_area(raw, list));
        }
    }
    let active = match saved.get("active") {
        Some(Value::String(a)) if areas.contains_key(a) => a.clone(),
        _ => tree_leaves[0].clone(),
    };
    Some(Session { v: SESSION_VERSION, tree, areas, active })
}

/// Muss dieser Reiter beim naechsten Start wiederkommen?
pub fn should_persist_tab(tab: Option<&TabSnapshot>) -> bool {
    let tab = match tab {
        Some(t) => t,
        None => return false,
    };
    if tab.path.as_deref().map_or(false, |p| !p.is_empty()) {
        return true;
    }
    // Ohne Pfad nur ungespeicherte Markdown-Entwuerfe
    tab.viewer.as_deref().map_or(true, str::is_empty)
        && tab.dirty
        && tab.draft_id.as_deref().map_or(false, |d| !d.is_empty())
}

fn non_empty(s: &Option<String>) -> Option<String> {
    s.as_ref().filter(|s| !s.is_empty()).cloned()
}

/// Eintrag eines Reiters fuer den gespeicherten Stand.
pub fn spec_from_tab(tab: &TabSnapshot, cursor: Option<f64>, scroll: Option<f64>) -> SessionTab {
    SessionTab {
        path: non_empty(&tab.path),
        viewer: non_empty(&tab.viewer),
        name: tab.name.clone().unwrap_or_default(),
        draft_id: non_empty(&tab.draft_id),
        pinned: tab.pinned,
        group: non_empty(&tab.group),
        zoom: clamp_zoom(tab.zoom.unwrap_or(100.0)) as f64,
        cursor,
        scroll,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock_model::{insert_at, leaf, Edge};

    fn tree2() -> Node {
        insert_at(&leaf("a1"), "a1", "a2", Edge::Right)
    }
    fn tv(t: &Node) -> Value {
        serde_json::to_value(t).unwrap()
    }

    #[test]
    fn sanitize_tab_datei_mit_pfad() {
        let t = sanitize_tab(&json!({ "path": "/x/a.md", "name": "a.md", "pinned": true, "group": "blue", "zoom": 120, "cursor": 14, "scroll": 300 })).unwrap();
        assert_eq!(
            t,
            SessionTab {
                path: Some("/x/a.md".into()),
                viewer: None,
                name: "a.md".into(),
                draft_id: None,
                pinned: true,
                group: Some("blue".into()),
                zoom: 120.0,
                cursor: Some(14.0),
                scroll: Some(300.0),
            }
        );
    }

    #[test]
    fn sanitize_tab_ohne_pfad_nur_mit_entwurf() {
        assert_eq!(sanitize_tab(&json!({ "name": "Unbenannt.md" })), None);
        assert_eq!(
            sanitize_tab(&json!({ "name": "Unbenannt.md", "draftId": "d1" })).unwrap().draft_id.as_deref(),
            Some("d1")
        );
        assert_eq!(sanitize_tab(&json!({ "viewer": "pdf", "draftId": "d1" })), None);
    }

    #[test]
    fn sanitize_tab_unbekannte_gruppe_kaputter_zoom_negative_position() {
        let t = sanitize_tab(&json!({ "path": "/x", "group": "pink", "zoom": 999, "cursor": -3, "scroll": "x" })).unwrap();
        assert_eq!(t.group, None);
        assert_eq!(t.zoom, 200.0);
        assert_eq!(t.cursor, None);
        assert_eq!(t.scroll, None);
    }

    #[test]
    fn normalize_session_version_2() {
        let saved = json!({
            "v": 2, "tree": tv(&tree2()), "active": "a2",
            "areas": {
                "a1": { "viewMode": "editor", "split": 40, "active": 1, "tabs": [{ "path": "/a.md" }, { "path": "/b.md", "pinned": true }] },
                "a2": { "viewMode": "preview", "tabs": [{ "path": "/c.pdf", "viewer": "pdf" }] },
            },
        });
        let s = normalize_session(&saved).unwrap();
        assert_eq!(s.v, SESSION_VERSION);
        assert_eq!(s.active, "a2");
        let paths: Vec<_> = s.areas["a1"].tabs.iter().map(|t| t.path.clone().unwrap()).collect();
        assert_eq!(paths, vec!["/a.md", "/b.md"]);
        assert_eq!(s.areas["a1"].active, 1);
        assert_eq!(s.areas["a1"].view_mode, "editor");
        assert_eq!(s.areas["a1"].split, Some(40.0));
        assert_eq!(s.areas["a2"].active, -1);
        assert_eq!(s.areas["a2"].tabs[0].viewer.as_deref(), Some("pdf"));
    }

    #[test]
    fn normalize_session_version_1_nur_angeheftete_wird_umgesetzt() {
        let saved = json!({
            "v": 1, "tree": tv(&tree2()), "active": "a1",
            "areas": { "a1": { "zoom": 120, "pinned": ["/a.md"], "pinnedViewers": ["/t.xlsx"] }, "a2": { "pinned": [], "pinnedViewers": [] } },
        });
        let s = normalize_session(&saved).unwrap();
        let got: Vec<_> = s.areas["a1"].tabs.iter().map(|t| (t.path.clone().unwrap(), t.pinned)).collect();
        assert_eq!(got, vec![("/a.md".to_string(), true), ("/t.xlsx".to_string(), true)]);
        assert!(s.areas["a2"].tabs.is_empty());
    }

    #[test]
    fn normalize_session_ungueltige_eingaben() {
        assert_eq!(normalize_session(&Value::Null), None);
        assert_eq!(normalize_session(&json!({ "v": 3, "tree": tv(&leaf("a")), "areas": {} })), None);
        assert_eq!(normalize_session(&json!({ "v": 2, "tree": { "type": "x" }, "areas": {} })), None);
        assert_eq!(normalize_session(&json!({ "v": 2, "tree": tv(&leaf("a")) })), None);
    }

    #[test]
    fn normalize_session_unbekannter_aktiver_bereich_faellt_auf_den_ersten() {
        let s = normalize_session(&json!({ "v": 2, "tree": tv(&tree2()), "active": "zz", "areas": {} })).unwrap();
        assert_eq!(s.active, "a1");
        assert!(s.areas["a1"].tabs.is_empty());
    }

    #[test]
    fn normalize_session_aktiver_index_ausserhalb_der_liste() {
        let s = normalize_session(&json!({ "v": 2, "tree": tv(&leaf("a1")), "areas": { "a1": { "active": 5, "tabs": [{ "path": "/a" }] } } })).unwrap();
        assert_eq!(s.areas["a1"].active, -1);
    }

    #[test]
    fn should_persist_tab_faelle() {
        let t = |path: Option<&str>, viewer: Option<&str>, dirty: bool, draft: Option<&str>| TabSnapshot {
            path: path.map(String::from),
            viewer: viewer.map(String::from),
            dirty,
            draft_id: draft.map(String::from),
            ..Default::default()
        };
        assert!(should_persist_tab(Some(&t(Some("/a.md"), None, false, None))));
        assert!(should_persist_tab(Some(&t(None, None, true, Some("d1")))));
        assert!(!should_persist_tab(Some(&t(None, None, false, Some("d1")))));
        assert!(!should_persist_tab(Some(&t(None, Some("sheet"), true, Some("d1")))));
        assert!(!should_persist_tab(None));
    }

    #[test]
    fn spec_from_tab_uebernimmt_alle_felder() {
        let tab = TabSnapshot {
            name: Some("a.md".into()),
            path: Some("/a.md".into()),
            pinned: true,
            group: Some("red".into()),
            zoom: Some(90.0),
            draft_id: Some("d9".into()),
            ..Default::default()
        };
        let spec = spec_from_tab(&tab, Some(7.0), Some(120.0));
        assert_eq!(
            spec,
            SessionTab {
                path: Some("/a.md".into()),
                viewer: None,
                name: "a.md".into(),
                draft_id: Some("d9".into()),
                pinned: true,
                group: Some("red".into()),
                zoom: 90.0,
                cursor: Some(7.0),
                scroll: Some(120.0),
            }
        );
        assert_eq!(sanitize_tab(&serde_json::to_value(&spec).unwrap()), Some(spec));
    }
}
