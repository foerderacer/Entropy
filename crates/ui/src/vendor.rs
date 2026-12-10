//! Anbindung der Fremdbibliotheken aus vendor/core.js (window.EntropyVendor).
//! Nur hier wird JavaScript-Code aufgerufen; die Bruecke selbst enthaelt keine App-Logik.
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["EntropyVendor"], js_name = highlight)]
    fn hl(code: &str, lang: &str) -> String;
    #[wasm_bindgen(js_namespace = ["EntropyVendor"], js_name = katexRender)]
    fn katex_render_js(tex: &str, display: bool) -> String;
    #[wasm_bindgen(js_namespace = ["EntropyVendor"], js_name = loadMermaid)]
    fn load_mermaid_js() -> js_sys::Promise;
    #[wasm_bindgen(js_namespace = ["EntropyVendor"], js_name = loadPdfjs)]
    fn load_pdfjs_js() -> js_sys::Promise;
}

/// highlight.js: HTML oder "" (Sprache unbekannt), wie `highlight` in renderer.js.
pub fn highlight(code: &str, lang: &str) -> String {
    hl(code, lang)
}
/// katex.renderToString(tex, { displayMode, throwOnError: false })
pub fn katex(tex: &str, display: bool) -> String {
    katex_render_js(tex, display)
}
/// Mermaid-Modul (laedt vendor/mermaid.js beim ersten Aufruf).
pub async fn mermaid() -> Result<JsValue, JsValue> {
    JsFuture::from(load_mermaid_js()).await
}
/// pdf.js-Modul (laedt vendor/pdfjs.js beim ersten Aufruf).
pub async fn pdfjs() -> Result<JsValue, JsValue> {
    JsFuture::from(load_pdfjs_js()).await
}

/// CodeMirror 6 (EditorView/EditorState bleiben opake JS-Objekte).
pub mod cm {
    use super::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = makeState)]
        pub fn make_state(doc: &str, cursor: Option<f64>) -> JsValue;
        /// Legt den Editor in `parent` an; `on_doc_changed` wird bei jeder Textaenderung gerufen (nicht bei setState).
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = createView)]
        pub fn create_view(parent: &web_sys::HtmlElement, on_doc_changed: &js_sys::Function) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = setState)]
        pub fn set_state(view: &JsValue, state: &JsValue);
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = getState)]
        pub fn get_state(view: &JsValue) -> JsValue;
        /// Text eines Views oder States
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = docString)]
        pub fn doc_string(view_or_state: &JsValue) -> String;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = docLength)]
        pub fn doc_length(view_or_state: &JsValue) -> f64;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = docLines)]
        pub fn doc_lines(view_or_state: &JsValue) -> f64;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = sliceString)]
        pub fn slice_string(view_or_state: &JsValue, from: f64, to: f64) -> String;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = selection)]
        fn selection_js(view_or_state: &JsValue) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = lineAt)]
        fn line_at_js(view_or_state: &JsValue, pos: f64) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = line)]
        fn line_js(view_or_state: &JsValue, n: f64) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = dispatch)]
        fn dispatch_js(view: &JsValue, spec: &JsValue);
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"])]
        pub fn undo(view: &JsValue) -> bool;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"])]
        pub fn redo(view: &JsValue) -> bool;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = moveLineUp)]
        pub fn move_line_up(view: &JsValue) -> bool;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = moveLineDown)]
        pub fn move_line_down(view: &JsValue) -> bool;
        /// Suche oeffnen/schliessen; true = jetzt offen
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = searchToggle)]
        pub fn search_toggle(view: &JsValue) -> bool;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = coordsAtPos)]
        fn coords_at_pos_js(view: &JsValue, pos: f64) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = lineBlockAtHeight)]
        fn line_block_at_height_js(view: &JsValue, h: f64) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = lineBlockAt)]
        fn line_block_at_js(view: &JsValue, pos: f64) -> JsValue;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = scrollDOM)]
        pub fn scroll_dom(view: &JsValue) -> web_sys::HtmlElement;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = contentDOM)]
        pub fn content_dom(view: &JsValue) -> web_sys::HtmlElement;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"])]
        pub fn dom(view: &JsValue) -> web_sys::HtmlElement;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"])]
        pub fn focus(view: &JsValue);
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = hasFocus)]
        pub fn has_focus(view: &JsValue) -> bool;
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"])]
        pub fn destroy(view: &JsValue);
        #[wasm_bindgen(js_namespace = ["EntropyVendor", "cm"], js_name = setShortDataLabel)]
        pub fn set_short_data_label(f: &js_sys::Function);
    }

    #[derive(Deserialize, Debug, Clone, Copy)]
    pub struct Sel {
        pub from: f64,
        pub to: f64,
        pub head: f64,
        pub anchor: f64,
    }
    #[derive(Deserialize, Debug, Clone)]
    pub struct Line {
        /// 1-basiert
        pub number: f64,
        pub from: f64,
        pub to: f64,
        pub text: String,
    }
    #[derive(Deserialize, Debug, Clone, Copy)]
    pub struct Coords {
        pub top: f64,
        pub bottom: f64,
        pub left: f64,
        pub right: f64,
    }
    #[derive(Deserialize, Debug, Clone, Copy)]
    pub struct Block {
        pub from: f64,
        pub to: f64,
        pub top: f64,
        pub height: f64,
        pub bottom: f64,
    }

    pub fn selection(v: &JsValue) -> Sel {
        serde_wasm_bindgen::from_value(selection_js(v)).unwrap()
    }
    /// Zeile an Position (Zeichen-Offset, wie CodeMirror: UTF-16)
    pub fn line_at(v: &JsValue, pos: f64) -> Line {
        serde_wasm_bindgen::from_value(line_at_js(v, pos)).unwrap()
    }
    /// Zeile n (1-basiert)
    pub fn line(v: &JsValue, n: f64) -> Line {
        serde_wasm_bindgen::from_value(line_js(v, n)).unwrap()
    }
    pub fn coords_at_pos(v: &JsValue, pos: f64) -> Option<Coords> {
        serde_wasm_bindgen::from_value(coords_at_pos_js(v, pos)).ok()
    }
    pub fn line_block_at_height(v: &JsValue, h: f64) -> Block {
        serde_wasm_bindgen::from_value(line_block_at_height_js(v, h)).unwrap()
    }
    pub fn line_block_at(v: &JsValue, pos: f64) -> Block {
        serde_wasm_bindgen::from_value(line_block_at_js(v, pos)).unwrap()
    }

    /// Transaktion wie `view.dispatch({...})`.
    #[derive(Serialize, Default, Debug, Clone)]
    #[serde(rename_all = "camelCase")]
    pub struct Spec {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub changes: Option<Change>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub selection: Option<SelSpec>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        pub scroll_into_view: bool,
        /// EditorView.scrollIntoView(pos, { y, yMargin })
        #[serde(skip_serializing_if = "Option::is_none")]
        pub scroll_to: Option<ScrollTo>,
    }
    #[derive(Serialize, Debug, Clone)]
    pub struct Change {
        pub from: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub to: Option<f64>,
        pub insert: String,
    }
    #[derive(Serialize, Debug, Clone)]
    pub struct SelSpec {
        pub anchor: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub head: Option<f64>,
    }
    #[derive(Serialize, Debug, Clone)]
    #[serde(rename_all = "camelCase")]
    pub struct ScrollTo {
        pub pos: f64,
        /// "nearest" | "start" | "end" | "center"
        pub y: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub y_margin: Option<f64>,
    }
    pub fn dispatch(view: &JsValue, spec: &Spec) {
        dispatch_js(view, &crate::dom::to_js(spec));
    }
    /// Kurzform: Text ersetzen und Cursor setzen.
    pub fn replace(view: &JsValue, from: f64, to: f64, insert: &str, anchor: Option<f64>) {
        dispatch(view, &Spec {
            changes: Some(Change { from, to: Some(to), insert: insert.to_string() }),
            selection: anchor.map(|a| SelSpec { anchor: a, head: None }),
            ..Default::default()
        });
    }
}

/// Laenge eines Rust-Strings in UTF-16-Einheiten (CodeMirror- und JS-Positionen).
pub fn utf16_len(s: &str) -> f64 {
    s.encode_utf16().count() as f64
}
