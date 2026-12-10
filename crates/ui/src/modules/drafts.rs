//! Vorbild: src/modules/drafts.js
//!
//! Gemeinsamer Speicher fuer Entwuerfe ungespeicherter Reiter (siehe entropy_core::draft_store).
//! Er liegt im lokalen Speicher der Oberflaeche (localStorage), wie die Einstellungen, und
//! ueberlebt Neustart und Absturz.
use entropy_core::draft_store::{create_draft_store, DraftStore, KeyValueStore};

/// localStorage als Schluessel-Wert-Speicher.
pub struct LocalStorage(web_sys::Storage);

impl KeyValueStore for LocalStorage {
    fn length(&self) -> usize {
        self.0.length().unwrap_or(0) as usize
    }
    fn key(&self, index: usize) -> Option<String> {
        self.0.key(index as u32).ok().flatten()
    }
    fn get_item(&self, key: &str) -> Option<String> {
        self.0.get_item(key).ok().flatten()
    }
    fn set_item(&self, key: &str, value: &str) -> Result<(), ()> {
        self.0.set_item(key, value).map_err(|_| ())
    }
    fn remove_item(&self, key: &str) {
        let _ = self.0.remove_item(key);
    }
}

thread_local! {
    static DRAFTS: std::rc::Rc<DraftStore<LocalStorage>> = std::rc::Rc::new(create_draft_store(
        crate::dom::window().local_storage().ok().flatten().map(LocalStorage),
    ));
}

/// JS: `export const drafts = createDraftStore(globalThis.localStorage)`
pub fn drafts() -> std::rc::Rc<DraftStore<LocalStorage>> {
    DRAFTS.with(|d| d.clone())
}

/// `newDraftId()` mit Date.now() und Math.random() (core bekommt beides vom Aufrufer).
pub fn new_draft_id() -> String {
    entropy_core::draft_store::new_draft_id(js_sys::Date::now() as u64, js_sys::Math::random())
}
