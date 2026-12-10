//! Vorbild: src/modules/dialogs.js
//! Hinweis- und Rueckfrage-Fenster.
//! In der Desktop-App bleiben window.alert/confirm stumm (WebView zeigt sie
//! nicht an). Dort deshalb echte Programmfenster ueber das Dialog-Plugin; im
//! Browser (Entwicklung, Tests) weiter alert/confirm.
use crate::dom::{self, document, el, on, on_capture, Listener};
use crate::ipc;
use futures::channel::oneshot;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, KeyboardEvent};

/// JS: showMessage(text, kind = 'info'); kind: "info" | "warning" | "error".
pub async fn show_message(text: &str, kind: &str) {
    if ipc::is_tauri() {
        match ipc::message(text, "Entropy", kind).await {
            Ok(()) => return,
            Err(err) => dom::log_err(&format!("[dialogs] {err}")),
        }
    }
    let _ = dom::window().alert_with_message(text);
}

/// JS: askYesNo(text)
pub async fn ask_yes_no(text: &str) -> bool {
    if ipc::is_tauri() {
        match ipc::ask(text, "Entropy", "info", "Ja", "Nein").await {
            Ok(v) => return v,
            Err(err) => dom::log_err(&format!("[dialogs] {err}")),
        }
    }
    dom::window().confirm_with_message(text).unwrap_or(false)
}

// ---------- Auswahlfenster mit mehreren Knoepfen ----------

/// Knopf des Auswahlfensters (JS: { label, value, primary }).
#[derive(Clone)]
pub struct ChoiceButton<T> {
    pub label: String,
    pub value: T,
    pub primary: bool,
}
impl<T> ChoiceButton<T> {
    pub fn new(label: &str, value: T) -> Self {
        Self { label: label.to_string(), value, primary: false }
    }
    pub fn primary(label: &str, value: T) -> Self {
        Self { label: label.to_string(), value, primary: true }
    }
}

/// Kleines Fenster mit Text, optionaler Liste und Knoepfen.
/// Escape und Klick daneben geben `cancel_value` zurueck.
/// Ein eigenes Fenster der Oberflaeche (nicht das des Betriebssystems), damit es in der
/// Desktop-App und im Browser gleich aussieht und drei Knoepfe hat.
pub async fn choice_dialog<T: Clone + 'static>(
    title: &str,
    text: Option<&str>,
    lines: &[String],
    buttons: Vec<ChoiceButton<T>>,
    cancel_value: T,
) -> T {
    let (tx, rx) = oneshot::channel::<T>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let key_listener: Rc<RefCell<Option<Listener>>> = Rc::new(RefCell::new(None));

    let overlay = el("div", "modal-overlay", None);
    dom::set_style(&overlay, "z-index", "3500");
    let modal = el("div", "modal modal-medium", None);
    modal.append_child(&el("h3", "", Some(title))).unwrap();
    if let Some(t) = text {
        if !t.is_empty() {
            modal.append_child(&el("p", "viewer-save-hint", Some(t))).unwrap();
        }
    }
    if !lines.is_empty() {
        let ul = el("ul", "choice-lines", None);
        for l in lines {
            ul.append_child(&el("li", "", Some(l))).unwrap();
        }
        modal.append_child(&ul).unwrap();
    }
    let actions = el("div", "modal-actions", None);

    let done = {
        let tx = tx.clone();
        let key_listener = key_listener.clone();
        let overlay = overlay.clone();
        Rc::new(move |value: T| {
            // Entfernen verzoegert: done() kann aus dem Listener selbst heraus aufgerufen werden.
            if let Some(l) = key_listener.borrow_mut().take() {
                dom::set_timeout(0, move || l.remove());
            }
            overlay.remove();
            if let Some(tx) = tx.borrow_mut().take() {
                let _ = tx.send(value);
            }
        })
    };

    let mut primary_btn: Option<web_sys::HtmlElement> = None;
    for b in buttons {
        let btn = el("button", "", Some(&b.label));
        if b.primary {
            btn.set_class_name("primary");
            primary_btn = Some(btn.clone());
        }
        let done = done.clone();
        let value = b.value;
        on(&btn, "click", move |_| done(value.clone()));
        actions.append_child(&btn).unwrap();
    }
    modal.append_child(&actions).unwrap();
    overlay.append_child(&modal).unwrap();
    {
        let done = done.clone();
        let cancel = cancel_value.clone();
        let overlay_js: JsValue = overlay.clone().into();
        on(&overlay, "mousedown", move |e: Event| {
            if e.target().map(|t| JsValue::from(t) == overlay_js).unwrap_or(false) {
                done(cancel.clone());
            }
        });
    }
    {
        let done = done.clone();
        let cancel = cancel_value.clone();
        let l = on_capture(&document(), "keydown", move |e: Event| {
            if let Some(k) = e.dyn_ref::<KeyboardEvent>() {
                if k.key() == "Escape" {
                    e.stop_propagation();
                    done(cancel.clone());
                }
            }
        });
        *key_listener.borrow_mut() = Some(l);
    }
    dom::body().append_child(&overlay).unwrap();
    if let Some(b) = primary_btn {
        let _ = b.focus();
    }
    rx.await.unwrap_or(cancel_value)
}

fn shown_lines(names: &[String], max: usize) -> Vec<String> {
    let shown = &names[..names.len().min(max)];
    let rest = names.len() - shown.len();
    let mut lines: Vec<String> = shown.to_vec();
    if rest > 0 {
        lines.push(format!("... und {rest} weitere"));
    }
    lines
}

/// Beim Beenden mit Ungespeichertem: "save" | "discard" | "cancel".
pub async fn ask_unsaved(names: &[String]) -> String {
    let text = if names.len() == 1 {
        "Diese Datei hat ungespeicherte Aenderungen:".to_string()
    } else {
        format!("{} Dateien haben ungespeicherte Aenderungen:", names.len())
    };
    choice_dialog(
        "Ungespeicherte Aenderungen",
        Some(&text),
        &shown_lines(names, 8),
        vec![
            ChoiceButton::new("Abbrechen", "cancel".to_string()),
            ChoiceButton::new("Nicht speichern", "discard".to_string()),
            ChoiceButton::primary("Speichern", "save".to_string()),
        ],
        "cancel".to_string(),
    )
    .await
}

/// Datei auf einen Bereich mit offener Markdown-Datei gezogen: Some("open") | Some("insert") | None.
/// `insert_label`: JS-Vorgabe 'Einfuegen' bei None.
pub async fn ask_drop_action(names: &[String], insert_label: Option<&str>) -> Option<String> {
    let insert_label = insert_label.unwrap_or("Einfuegen");
    choice_dialog(
        "Datei ablegen",
        None,
        &shown_lines(names, 6),
        vec![
            ChoiceButton::new("Abbrechen", None),
            ChoiceButton::new("Oeffnen", Some("open".to_string())),
            ChoiceButton::primary(insert_label, Some("insert".to_string())),
        ],
        None,
    )
    .await
}
