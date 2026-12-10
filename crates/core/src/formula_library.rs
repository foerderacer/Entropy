//! Vorbild: src/modules/formula-library.js (reine Logik: Eintraege, Zusammenfuehren, Suche, Export)
//! Test-Vorbild: test/formula-library.test.js
//!
//! Eintraege sind JSON-Objekte (wie in den Einstellungen, Schluessel "formulaLibrary"):
//! importierte Dateien duerfen beliebige weitere Felder enthalten.
use serde_json::{json, Value};

/// Schluessel der Einstellung
pub const STORAGE_KEY: &str = "formulaLibrary";

fn digit36(d: u32) -> char {
    std::char::from_digit(d, 36).unwrap()
}

/// `Number.prototype.toString(36)` fuer ganze, nicht negative Zahlen
pub fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(digit36((n % 36) as u32));
        n /= 36;
    }
    out.iter().rev().collect()
}

/// `Math.random().toString(36).slice(2)`: Nachkommastellen von `r` (0 <= r < 1) zur Basis 36
pub fn fraction_base36(r: f64) -> String {
    let mut f = r;
    let mut out = String::new();
    for _ in 0..11 {
        if f <= 0.0 {
            break;
        }
        f *= 36.0;
        let d = f.floor();
        out.push(digit36(d as u32));
        f -= d;
    }
    out
}

/// `buildLibraryEntry(name, latex, category)`. Die Quellen von `Date.now()`, `Math.random()` und
/// `new Date().toISOString()` kommen vom Aufrufer (Rust-Kern ohne Uhr und Zufall).
pub fn build_library_entry(name: &str, latex: &str, category: &str, now_ms: f64, random: f64, created_iso: &str) -> Value {
    let id = format!("{}{}", to_base36(now_ms as u64), fraction_base36(random));
    json!({
        "id": id,
        "name": name,
        "latex": latex,
        "category": if category.is_empty() { "Sonstiges" } else { category },
        "created": created_iso,
    })
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `mergeLibraries(existing, imported)`: neue Eintraege (mit Id, nicht schon vorhanden) hinten anhaengen.
pub fn merge_libraries(existing: &[Value], imported: &[Value]) -> Vec<Value> {
    let ids: Vec<&Value> = existing.iter().filter_map(|e| e.get("id")).collect();
    let mut out: Vec<Value> = existing.to_vec();
    for e in imported {
        if let Some(id) = e.get("id") {
            if truthy(id) && !ids.contains(&id) {
                out.push(e.clone());
            }
        }
    }
    out
}

fn field_lower(e: &Value, key: &str) -> String {
    e.get(key).and_then(|v| v.as_str()).unwrap_or("").to_lowercase()
}

/// `filterLibrary(entries, query)`
pub fn filter_library(entries: &[Value], query: &str) -> Vec<Value> {
    if query.is_empty() {
        return entries.to_vec();
    }
    let q = query.to_lowercase();
    entries
        .iter()
        .filter(|e| field_lower(e, "name").contains(&q) || field_lower(e, "category").contains(&q) || field_lower(e, "latex").contains(&q))
        .cloned()
        .collect()
}

/// `exportLibraryJson(entries)`: `JSON.stringify(entries, null, 2)`
pub fn export_library_json(entries: &[Value]) -> String {
    serde_json::to_string_pretty(entries).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, latex: &str, category: &str) -> Value {
        json!({ "id": id, "name": name, "latex": latex, "category": category, "created": "" })
    }
    fn s<'a>(v: &'a Value, k: &str) -> &'a str {
        v[k].as_str().unwrap()
    }

    // buildLibraryEntry
    #[test]
    fn eintrag_mit_pflichtfeldern() {
        let e = build_library_entry("Quadratisch", "x^2", "Mathematik", 1_700_000_000_000.0, 0.123456789, "2024-01-01T00:00:00.000Z");
        assert_eq!(s(&e, "name"), "Quadratisch");
        assert_eq!(s(&e, "latex"), "x^2");
        assert_eq!(s(&e, "category"), "Mathematik");
        assert!(!s(&e, "id").is_empty());
        assert!(e["created"].is_string());
    }
    #[test]
    fn standardkategorie() {
        let e = build_library_entry("Test", "x", "", 1.0, 0.5, "");
        assert_eq!(s(&e, "category"), "Sonstiges");
    }
    #[test]
    fn verschiedene_ids() {
        let e1 = build_library_entry("A", "a", "K", 1_700_000_000_000.0, 0.111, "");
        let e2 = build_library_entry("B", "b", "K", 1_700_000_000_000.0, 0.222, "");
        assert_ne!(s(&e1, "id"), s(&e2, "id"));
    }
    #[test]
    fn id_basis_36() {
        assert_eq!(to_base36(35), "z");
        assert_eq!(to_base36(36), "10");
        assert_eq!(fraction_base36(0.5), "i");
    }
    #[test]
    fn schluesselreihenfolge_wie_im_original() {
        let e = build_library_entry("N", "l", "K", 1.0, 0.5, "c");
        let keys: Vec<&String> = e.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["id", "name", "latex", "category", "created"]);
    }

    // mergeLibraries
    #[test]
    fn zusammenfuehren_ohne_duplikate() {
        let existing = vec![entry("a1", "A", "a", "K")];
        let imported = vec![entry("b1", "B", "b", "K"), entry("a1", "A-Duplikat", "a", "K")];
        let merged = merge_libraries(&existing, &imported);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().any(|e| s(e, "id") == "b1"));
    }
    #[test]
    fn zusammenfuehren_leer() {
        assert_eq!(merge_libraries(&[], &[]).len(), 0);
        assert_eq!(merge_libraries(&[], &[entry("x1", "X", "x", "K")]).len(), 1);
    }
    #[test]
    fn reihenfolge_existing_vor_imported() {
        let merged = merge_libraries(&[entry("e1", "E", "e", "K")], &[entry("i1", "I", "i", "K")]);
        assert_eq!(s(&merged[0], "id"), "e1");
        assert_eq!(s(&merged[1], "id"), "i1");
    }
    #[test]
    fn eintraege_ohne_id_werden_verworfen() {
        let merged = merge_libraries(&[], &[json!({"name": "ohne"}), json!({"id": "", "name": "leer"})]);
        assert!(merged.is_empty());
    }

    // filterLibrary
    fn sample() -> Vec<Value> {
        vec![
            entry("1", "Quadratisch", "x^2", "Mathematik"),
            entry("2", "Hooke", "F=-kx", "Mechanik"),
            entry("3", "Euler", "e^{i\\pi}", "Mathematik"),
        ]
    }
    #[test]
    fn filter_leer_alle() {
        assert_eq!(filter_library(&sample(), "").len(), 3);
    }
    #[test]
    fn filter_name() {
        let r = filter_library(&sample(), "quad");
        assert_eq!(r.len(), 1);
        assert_eq!(s(&r[0], "id"), "1");
    }
    #[test]
    fn filter_kategorie() {
        assert_eq!(filter_library(&sample(), "mathematik").len(), 2);
    }
    #[test]
    fn filter_latex() {
        let r = filter_library(&sample(), "kx");
        assert_eq!(r.len(), 1);
        assert_eq!(s(&r[0], "name"), "Hooke");
    }
    #[test]
    fn filter_case_insensitiv() {
        assert_eq!(filter_library(&sample(), "EULER").len(), 1);
    }

    // exportLibraryJson
    #[test]
    fn export_gueltiges_json() {
        let entries = vec![build_library_entry("Test", "x", "K", 1.0, 0.5, "")];
        let parsed: Value = serde_json::from_str(&export_library_json(&entries)).unwrap();
        assert!(parsed.is_array());
        assert_eq!(parsed[0]["name"], "Test");
    }
    #[test]
    fn export_leer() {
        assert_eq!(export_library_json(&[]), "[]");
        let parsed: Value = serde_json::from_str(&export_library_json(&[])).unwrap();
        assert_eq!(parsed, json!([]));
    }
    #[test]
    fn export_zweier_einrueckung() {
        let out = export_library_json(&[json!({"a": 1})]);
        assert_eq!(out, "[\n  {\n    \"a\": 1\n  }\n]");
    }
}
