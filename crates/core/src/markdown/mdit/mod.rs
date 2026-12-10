//! Vorbild: markdown-it 14.3.2 (lib/token.mjs, lib/index.mjs) — Port des Parsers fuer src/modules/renderer.js.
//!
//! Die Konfiguration ist fest wie in renderer.js (`html: true, linkify: true, typographer: false,
//! breaks: false`, Fussnoten- und KaTeX-Plugin). Die Regel-Reihenfolgen der Ruler sind daher
//! statisch in `block.rs`/`inline.rs` hinterlegt.
//!
//! Positionen sind Byte-Offsets (UTF-8); `map` sind Zeilennummern (0-basiert, Ende exklusiv)
//! und damit identisch zu JS.

pub mod block;
pub mod common;
pub mod inline;
pub mod linkify;
pub mod mdurl;

use std::collections::HashMap;

/// Fussnoten-Metadaten eines Tokens (`token.meta`)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FnMeta {
    pub id: usize,
    pub sub_id: usize,
    pub label: Option<String>,
}

/// `Token`
#[derive(Clone, Debug, Default)]
pub struct Token {
    pub ty: &'static str,
    pub tag: &'static str,
    pub attrs: Vec<(String, String)>,
    pub map: Option<[usize; 2]>,
    pub nesting: i32,
    pub level: i32,
    pub children: Vec<Token>,
    pub content: String,
    pub markup: String,
    pub info: String,
    pub meta: Option<FnMeta>,
    pub block: bool,
    pub hidden: bool,
}

impl Token {
    pub fn new(ty: &'static str, tag: &'static str, nesting: i32) -> Self {
        Token { ty, tag, nesting, ..Default::default() }
    }
    pub fn attr_index(&self, name: &str) -> Option<usize> {
        self.attrs.iter().position(|a| a.0 == name)
    }
    pub fn attr_push(&mut self, name: &str, value: &str) {
        self.attrs.push((name.to_string(), value.to_string()));
    }
    pub fn attr_set(&mut self, name: &str, value: &str) {
        match self.attr_index(name) {
            Some(i) => self.attrs[i] = (name.to_string(), value.to_string()),
            None => self.attr_push(name, value),
        }
    }
    pub fn attr_get(&self, name: &str) -> Option<&str> {
        self.attr_index(name).map(|i| self.attrs[i].1.as_str())
    }
}

/// Verweis (`env.references[label]`)
#[derive(Clone, Debug)]
pub struct Reference {
    pub href: String,
    pub title: String,
}

/// Eintrag in `env.footnotes.list`
#[derive(Clone, Debug, Default)]
pub struct FootnoteItem {
    pub label: Option<String>,
    pub count: usize,
    pub content: Option<String>,
    pub tokens: Option<Vec<Token>>,
}

/// `env.footnotes`
#[derive(Clone, Debug, Default)]
pub struct Footnotes {
    pub refs: Option<HashMap<String, i64>>,
    pub list: Option<Vec<FootnoteItem>>,
}

/// `env` eines Durchlaufs (`{ preview }` aus renderer.js plus Parser-Daten)
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub references: Option<HashMap<String, Reference>>,
    pub footnotes: Option<Footnotes>,
    /// renderer.js: `env.preview`
    pub preview: bool,
    /// renderer.js: `env._parentMap`
    pub parent_map: Option<[usize; 2]>,
}
