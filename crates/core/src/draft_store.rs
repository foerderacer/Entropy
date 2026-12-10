//! Vorbild: src/logic/draft-store.js
//!
//! Entwuerfe ungespeicherter Reiter (ohne Oberflaeche; der Speicher wird uebergeben).
//!
//! Jeder Entwurf liegt unter eigenem Schluessel (`entropy-draft:<id>`), damit beim Tippen nur der
//! betroffene Entwurf neu geschrieben wird. Ein Entwurf (JSON): `{ name, path, text, base, ts }`
//!   base – Inhalt, den die Platte hatte, als der Entwurf begann (Grundlage fuer
//!          "Datei wurde von aussen geaendert", wenn der Entwurf zurueckkehrt)
//!
//! ABWEICHUNG: `Date.now()`/`Math.random()` gibt es in core nicht (kein web-sys); `new_draft_id`
//! und `DraftStore::save` bekommen die Zeit bzw. den Zufallswert vom Aufrufer.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

const PREFIX: &str = "entropy-draft:";

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(std::char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
    }
    digits.iter().rev().collect()
}

/// `now_ms` = `Date.now()`, `random` = `Math.random()` (0 <= random < 1).
pub fn new_draft_id(now_ms: u64, random: f64) -> String {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
    // Math.random().toString(36).slice(2, 6): die ersten vier Nachkommastellen zur Basis 36
    let mut x = if random.is_finite() && random >= 0.0 { random.fract() } else { 0.0 };
    let mut r = String::new();
    for _ in 0..4 {
        x *= 36.0;
        let d = x.floor() as u32;
        r.push(std::char::from_digit(d.min(35), 36).unwrap());
        x -= d as f64;
    }
    format!("d{}{}{}", to_base36(now_ms), to_base36(n), r)
}

/// Schluessel-Wert-Speicher (im UI: `localStorage`).
pub trait KeyValueStore {
    fn length(&self) -> usize;
    fn key(&self, index: usize) -> Option<String>;
    fn get_item(&self, key: &str) -> Option<String>;
    /// `Err`, wenn der Speicher voll oder nicht verfuegbar ist.
    fn set_item(&self, key: &str, value: &str) -> Result<(), ()>;
    fn remove_item(&self, key: &str);
}

impl<T: KeyValueStore + ?Sized> KeyValueStore for &T {
    fn length(&self) -> usize {
        (**self).length()
    }
    fn key(&self, index: usize) -> Option<String> {
        (**self).key(index)
    }
    fn get_item(&self, key: &str) -> Option<String> {
        (**self).get_item(key)
    }
    fn set_item(&self, key: &str, value: &str) -> Result<(), ()> {
        (**self).set_item(key, value)
    }
    fn remove_item(&self, key: &str) {
        (**self).remove_item(key)
    }
}

/// Eingabe fuer `save`; fehlende Felder erhalten dieselben Vorgaben wie im JS-Original.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DraftInput {
    pub name: Option<String>,
    pub path: Option<String>,
    pub text: Option<String>,
    pub base: Option<String>,
    pub ts: Option<f64>,
}

/// Gelesener Entwurf.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub path: Option<String>,
    pub text: String,
    pub base: Option<String>,
    pub ts: Option<f64>,
}

pub struct DraftStore<S: KeyValueStore> {
    storage: Option<S>,
    prefix: String,
}

/// `createDraftStore(storage, prefix = PREFIX)`; `storage = None` entspricht `null`.
pub fn create_draft_store<S: KeyValueStore>(storage: Option<S>) -> DraftStore<S> {
    create_draft_store_with_prefix(storage, PREFIX)
}

pub fn create_draft_store_with_prefix<S: KeyValueStore>(storage: Option<S>, prefix: &str) -> DraftStore<S> {
    DraftStore { storage, prefix: prefix.to_string() }
}

impl<S: KeyValueStore> DraftStore<S> {
    fn k(&self, id: &str) -> String {
        format!("{}{}", self.prefix, id)
    }

    /// Gibt false zurueck, wenn der Speicher voll oder nicht verfuegbar ist.
    pub fn save(&self, id: &str, draft: &DraftInput, now_ms: f64) -> bool {
        let storage = match &self.storage {
            Some(s) if !id.is_empty() => s,
            _ => return false,
        };
        let value = json!({
            "name": draft.name.clone().unwrap_or_default(),
            "path": draft.path,
            "text": draft.text.clone().unwrap_or_default(),
            "base": draft.base,
            "ts": draft.ts.unwrap_or(now_ms),
        });
        storage.set_item(&self.k(id), &value.to_string()).is_ok()
    }

    pub fn load(&self, id: &str) -> Option<Draft> {
        let storage = self.storage.as_ref()?;
        if id.is_empty() {
            return None;
        }
        let raw = storage.get_item(&self.k(id))?;
        if raw.is_empty() {
            return None;
        }
        let d: Value = serde_json::from_str(&raw).ok()?;
        let text = d.get("text")?.as_str()?.to_string();
        let s = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_string);
        Some(Draft {
            name: s("name").unwrap_or_default(),
            path: s("path"),
            text,
            base: s("base"),
            ts: d.get("ts").and_then(Value::as_f64),
        })
    }

    pub fn remove(&self, id: &str) {
        if let Some(storage) = &self.storage {
            if !id.is_empty() {
                storage.remove_item(&self.k(id));
            }
        }
    }

    pub fn ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(storage) = &self.storage {
            for i in 0..storage.length() {
                if let Some(k) = storage.key(i) {
                    if let Some(rest) = k.strip_prefix(&self.prefix) {
                        out.push(rest.to_string());
                    }
                }
            }
        }
        out
    }

    /// Entfernt alle Entwuerfe, die nicht in `keep` stehen.
    pub fn prune(&self, keep: &[String]) {
        for id in self.ids() {
            if !keep.contains(&id) {
                self.remove(&id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashSet;

    struct FakeStorage {
        data: RefCell<Vec<(String, String)>>,
        limit: Option<usize>,
    }

    fn fake_storage(limit: Option<usize>) -> FakeStorage {
        FakeStorage { data: RefCell::new(Vec::new()), limit }
    }

    impl KeyValueStore for FakeStorage {
        fn length(&self) -> usize {
            self.data.borrow().len()
        }
        fn key(&self, i: usize) -> Option<String> {
            self.data.borrow().get(i).map(|(k, _)| k.clone())
        }
        fn get_item(&self, k: &str) -> Option<String> {
            self.data.borrow().iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone())
        }
        fn set_item(&self, k: &str, v: &str) -> Result<(), ()> {
            let mut data = self.data.borrow_mut();
            let total: usize = data.iter().map(|(_, v)| v.chars().count()).sum();
            if let Some(limit) = self.limit {
                if total + v.chars().count() > limit {
                    return Err(());
                }
            }
            if let Some(e) = data.iter_mut().find(|(kk, _)| kk == k) {
                e.1 = v.to_string();
            } else {
                data.push((k.to_string(), v.to_string()));
            }
            Ok(())
        }
        fn remove_item(&self, k: &str) {
            self.data.borrow_mut().retain(|(kk, _)| kk != k);
        }
    }

    fn input(text: &str) -> DraftInput {
        DraftInput { text: Some(text.to_string()), ..Default::default() }
    }

    #[test]
    fn speichert_und_liest_einen_entwurf() {
        let st = fake_storage(None);
        let s = create_draft_store(Some(&st));
        let d = DraftInput {
            name: Some("a.md".into()),
            path: Some("/a.md".into()),
            text: Some("Hallo".into()),
            base: Some("Hall".into()),
            ts: None,
        };
        assert!(s.save("d1", &d, 1000.0));
        let d = s.load("d1").unwrap();
        assert_eq!(d.text, "Hallo");
        assert_eq!(d.base.as_deref(), Some("Hall"));
        assert_eq!(d.path.as_deref(), Some("/a.md"));
        assert_eq!(d.name, "a.md");
        assert_eq!(d.ts, Some(1000.0));
    }

    #[test]
    fn unbekannter_oder_leerer_schluessel() {
        let st = fake_storage(None);
        let s = create_draft_store(Some(&st));
        assert_eq!(s.load("nix"), None);
        assert_eq!(s.load(""), None);
        assert!(!s.save("", &input("x"), 0.0));
    }

    #[test]
    fn entfernt_einen_entwurf() {
        let st = fake_storage(None);
        let s = create_draft_store(Some(&st));
        s.save("d1", &input("x"), 0.0);
        s.remove("d1");
        assert_eq!(s.load("d1"), None);
    }

    #[test]
    fn ids_listet_nur_entwuerfe_nicht_fremde_schluessel() {
        let st = fake_storage(None);
        st.set_item("entropy-settings", "{}").unwrap();
        let s = create_draft_store(Some(&st));
        s.save("d1", &input("1"), 0.0);
        s.save("d2", &input("2"), 0.0);
        let mut ids = s.ids();
        ids.sort();
        assert_eq!(ids, vec!["d1", "d2"]);
    }

    #[test]
    fn prune_behaelt_nur_die_genannten() {
        let st = fake_storage(None);
        st.set_item("entropy-settings", "{}").unwrap();
        let s = create_draft_store(Some(&st));
        s.save("d1", &input("1"), 0.0);
        s.save("d2", &input("2"), 0.0);
        s.save("d3", &input("3"), 0.0);
        s.prune(&["d2".to_string()]);
        assert_eq!(s.ids(), vec!["d2"]);
        assert_eq!(st.get_item("entropy-settings").as_deref(), Some("{}"));
    }

    #[test]
    fn voller_speicher_save_meldet_false_nichts_geht_kaputt() {
        let st = fake_storage(Some(20));
        let s = create_draft_store(Some(&st));
        assert!(!s.save("d1", &input(&"x".repeat(500)), 0.0));
        assert_eq!(s.load("d1"), None);
    }

    #[test]
    fn ohne_speicher_passiert_nichts() {
        let s: DraftStore<&FakeStorage> = create_draft_store(None);
        assert!(!s.save("d1", &input("x"), 0.0));
        assert_eq!(s.load("d1"), None);
        assert!(s.ids().is_empty());
    }

    #[test]
    fn beschaedigter_eintrag_wird_als_fehlend_behandelt() {
        let st = fake_storage(None);
        st.set_item("entropy-draft:d1", "{kaputt").unwrap();
        assert_eq!(create_draft_store(Some(&st)).load("d1"), None);
    }

    #[test]
    fn new_draft_id_ist_eindeutig() {
        let ids: HashSet<String> = (0..50).map(|_| new_draft_id(1_700_000_000_000, 0.5)).collect();
        assert_eq!(ids.len(), 50);
    }

    #[test]
    fn json_form_des_eintrags() {
        let st = fake_storage(None);
        let s = create_draft_store(Some(&st));
        s.save("d1", &input("T"), 5.0);
        let v: Value = serde_json::from_str(&st.get_item("entropy-draft:d1").unwrap()).unwrap();
        assert_eq!(v, json!({"name":"","path":null,"text":"T","base":null,"ts":5.0}));
    }
}
