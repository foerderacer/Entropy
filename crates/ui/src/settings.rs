//! Einstellungen in localStorage (entspricht src/modules/settings.js).
//! Gleicher Schluessel "entropy-settings" und gleiche JSON-Form wie die JS-Fassung:
//! vorhandene Einstellungen einer installierten 1.0.4 werden uebernommen.
use crate::bus;
use serde_json::{json, Map, Value};
use std::cell::RefCell;

const STORAGE_KEY: &str = "entropy-settings";

fn defaults() -> Map<String, Value> {
    let v = json!({
        "headerTheme": "light",
        "notebookTheme": "light",
        "editorTheme": "dark",
        "previewTheme": "dark",
        "pluginMenuStyle": "flat",
        "fileZoom": {},
        "autoSaveDelay": 120,
        "viewMode": "split",
        "splitRatio": "50-50",
        "splitPosition": null,
        "lineNumbers": true,
        "wordWrap": true,
        "iconToolbarOrder": null,
        "notebooks": [],
        "notebookSide": "left",
        "notebooksWidth": 260,
        "dockLayout": null,
        "colWidthLeft": 260,
        "colWidthRight": 260,
        "stackSplit": 0.6,
        "notebooksVisible": false,
        "templateFolder": "",
        "tutorialFile": "",
        "tocSide": "right",
        "tocVisible": false,
        "outlineSchema": "none",
        "outlineActive": false,
        "formulaLibrary": [],
        "autoUpdate": true
    });
    match v {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

thread_local! {
    static DEFAULTS: RefCell<Map<String, Value>> = RefCell::new(defaults());
    static CURRENT: RefCell<Map<String, Value>> = RefCell::new(defaults());
}

fn storage() -> Option<web_sys::Storage> {
    crate::dom::window().local_storage().ok().flatten()
}

fn load() {
    let mut cur = DEFAULTS.with(|d| d.borrow().clone());
    if let Some(stored) = storage().and_then(|s| s.get_item(STORAGE_KEY).ok().flatten()) {
        match serde_json::from_str::<Value>(&stored) {
            Ok(Value::Object(parsed)) => {
                for (k, v) in parsed {
                    cur.insert(k, v);
                }
            }
            _ => {}
        }
    }
    CURRENT.with(|c| *c.borrow_mut() = cur);
}

fn save() {
    let text = CURRENT.with(|c| serde_json::to_string(&*c.borrow()).unwrap_or_default());
    if let Some(s) = storage() {
        let _ = s.set_item(STORAGE_KEY, &text);
    }
}

/// Erweiterungen melden eigene Standardwerte an (vor init_settings oder danach).
pub fn register_defaults(defaults: Map<String, Value>) {
    for (k, v) in defaults {
        DEFAULTS.with(|d| {
            let mut d = d.borrow_mut();
            if !d.contains_key(&k) {
                d.insert(k.clone(), v.clone());
            }
        });
        CURRENT.with(|c| {
            let mut c = c.borrow_mut();
            if !c.contains_key(&k) {
                c.insert(k, v);
            }
        });
    }
}

/// Wert als JSON (Value::Null, wenn nicht vorhanden; JS: undefined).
pub fn get_setting(key: &str) -> Value {
    CURRENT.with(|c| c.borrow().get(key).cloned().unwrap_or(Value::Null))
}
pub fn get_str(key: &str) -> String {
    match get_setting(key) {
        Value::String(s) => s,
        _ => String::new(),
    }
}
pub fn get_f64(key: &str) -> Option<f64> {
    get_setting(key).as_f64()
}
/// JS-Wahrheitswert (wie `!!getSetting(key)`)
pub fn get_bool(key: &str) -> bool {
    match get_setting(key) {
        Value::Bool(b) => b,
        Value::Null => false,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(false),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
pub fn set_setting(key: &str, value: Value) {
    CURRENT.with(|c| c.borrow_mut().insert(key.to_string(), value));
    save();
}
pub fn get_all_settings() -> Map<String, Value> {
    CURRENT.with(|c| c.borrow().clone())
}

pub fn init_settings() {
    load();
    bus::register("settings:get", |a| async move {
        let key = bus::arg_str(&a, 0).unwrap_or_default();
        Ok(crate::dom::to_js(&get_setting(&key)))
    });
    bus::register("settings:set", |a| async move {
        let key = bus::arg_str(&a, 0).unwrap_or_default();
        let v: Value = crate::dom::from_js(&bus::arg(&a, 1)).unwrap_or(Value::Null);
        set_setting(&key, v);
        bus::ok()
    });
    bus::register("settings:get-all", |_a| async move { Ok(crate::dom::to_js(&get_all_settings())) });
}

#[cfg(test)]
mod tests {
    //! Portiert aus test/settings-defaults.test.js (Standardwerte der Einstellungen).
    use super::*;

    #[test]
    fn enthaelt_template_folder_als_leeren_string() {
        assert_eq!(defaults()["templateFolder"], json!(""));
        assert_eq!(defaults()["tutorialFile"], json!(""));
    }

    #[test]
    fn enthaelt_toc_side_als_right() {
        assert_eq!(defaults()["tocSide"], json!("right"));
    }

    #[test]
    fn enthaelt_toc_visible_als_false() {
        assert_eq!(defaults()["tocVisible"], json!(false));
    }

    #[test]
    fn enthaelt_outline_schema_als_none() {
        assert_eq!(defaults()["outlineSchema"], json!("none"));
        assert_eq!(defaults()["outlineActive"], json!(false));
    }

    #[test]
    fn enthaelt_formula_library_als_leeres_array() {
        let d = defaults();
        let lib = d["formulaLibrary"].as_array().expect("Array");
        assert_eq!(lib.len(), 0);
    }
}
