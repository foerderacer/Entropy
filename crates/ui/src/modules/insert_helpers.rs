//! Vorbild: src/modules/insert-helpers.js
//! Reine Logik (Markdown-Erzeugung) liegt in `entropy_core::insert_helpers`.
//! Die kleinen Dialog-Helfer unten (`overlay_with_modal`, `text_input` usw.) nutzen auch die
//! anderen Wizards dieser Gruppe (aus dem JS dort jeweils wiederholt).
use crate::dom::{self, el, on, Listener};
use crate::{args, bus};
use entropy_core::insert_helpers::{build_image_markdown, build_link_markdown, is_image_url, IMAGE_EXTENSIONS};
use entropy_core::wizard_text::js_trim;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, HtmlElement, HtmlInputElement};

// ---------------------------------------------------------------- Dialog-Helfer

/// `div.modal-overlay` mit Klick auf den Hintergrund = schliessen.
pub(crate) fn make_overlay() -> HtmlElement {
    let overlay = dom::div("modal-overlay");
    let ov = overlay.clone();
    on(&overlay, "click", move |e: Event| {
        let target: JsValue = e.target().map(JsValue::from).unwrap_or(JsValue::UNDEFINED);
        if target == JsValue::from(ov.clone()) {
            ov.remove();
        }
    })
    .forget();
    overlay
}

/// Escape schliesst den Dialog (der Listener entfernt sich dabei selbst, wie `esc` im Original).
pub(crate) fn close_on_escape(overlay: &HtmlElement) {
    let holder: Rc<RefCell<Option<Listener>>> = Rc::new(RefCell::new(None));
    let h2 = holder.clone();
    let ov = overlay.clone();
    let l = on(&dom::document(), "keydown", move |e: Event| {
        let key = e.dyn_ref::<web_sys::KeyboardEvent>().map(|k| k.key()).unwrap_or_default();
        if key == "Escape" {
            ov.remove();
            if let Some(l) = h2.borrow_mut().take() {
                l.remove();
            }
        }
    });
    *holder.borrow_mut() = Some(l);
}

/// `<label>` mit Stil (cssText)
pub(crate) fn label(text: &str, css: &str) -> HtmlElement {
    let l = el("label", "", Some(text));
    dom::set_attr(&l, "style", css);
    l
}

/// `<input type=text class=...>`
pub(crate) fn text_input(class: &str, placeholder: &str, value: &str) -> HtmlInputElement {
    let i: HtmlInputElement = el("input", class, None).unchecked_into();
    i.set_type("text");
    if !placeholder.is_empty() {
        i.set_placeholder(placeholder);
    }
    i.set_value(value);
    i
}

pub(crate) fn button(text: &str, class: &str) -> HtmlElement {
    el("button", class, Some(text))
}

/// `<option value=value selected?>text</option>`
pub(crate) fn option(value: &str, text: &str, selected: bool) -> web_sys::HtmlOptionElement {
    let o: web_sys::HtmlOptionElement = el("option", "", Some(text)).unchecked_into();
    o.set_value(value);
    if selected {
        o.set_selected(true);
    }
    o
}

pub(crate) fn select() -> web_sys::HtmlSelectElement {
    el("select", "", None).unchecked_into()
}

/// `execute(cmd, ...args)` ohne Warten, Fehler egal
fn exec_ignore(cmd: &str, a: bus::Args) {
    bus::fire(cmd, a);
}

// ---------------------------------------------------------------- Bild-Wizard

#[derive(Default, Clone)]
pub struct ImagePrefill {
    pub url: String,
    pub alt: String,
    pub width: String,
}

pub fn open_image_wizard(prefill: ImagePrefill) {
    let overlay = make_overlay();
    let modal = dom::div("modal");
    modal.set_id("image-wizard");

    modal.append_child(&el("h3", "", Some("Bild einfuegen"))).ok();

    modal.append_child(&label("URL:", "display:block;font-size:13px;margin-top:8px;")).ok();

    let url_input = text_input("formula-input", "https://... oder relativer Pfad", &prefill.url);
    modal.append_child(&url_input).ok();

    let file_row = dom::div("");
    dom::set_attr(&file_row, "style", "display:flex;gap:8px;align-items:center;margin-top:6px;");
    let file_btn = button("Datei auswaehlen...", "");
    file_row.append_child(&file_btn).ok();
    modal.append_child(&file_row).ok();

    let drop_zone = dom::div("wizard-drop-zone");
    drop_zone.set_id("image-wizard-drop");
    drop_zone.set_text_content(Some("Bild hierher ziehen"));
    modal.append_child(&drop_zone).ok();

    let preview_img: HtmlElement = el("img", "", None);
    dom::set_attr(
        &preview_img,
        "style",
        "max-width:100%;max-height:120px;margin-top:8px;display:none;border:1px solid var(--border);border-radius:4px;",
    );
    preview_img.set_id("image-wizard-preview");
    modal.append_child(&preview_img).ok();

    modal.append_child(&label("Alt-Text:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let alt_input = text_input("formula-input", "Bildbeschreibung", &prefill.alt);
    modal.append_child(&alt_input).ok();

    modal
        .append_child(&label("Breite (optional, z.B. 400 oder 80%):", "display:block;font-size:13px;margin-top:8px;"))
        .ok();
    let width_input = text_input("formula-input", "leer lassen fuer Standard", &prefill.width);
    modal.append_child(&width_input).ok();

    // updatePreview
    let update_preview: Rc<dyn Fn()> = {
        let url_input = url_input.clone();
        let preview_img = preview_img.clone();
        Rc::new(move || {
            let url = js_trim(&url_input.value()).to_string();
            if !url.is_empty() && is_image_url(&url) {
                let _ = preview_img.set_attribute("src", &url);
                dom::set_style(&preview_img, "display", "block");
            } else {
                dom::set_style(&preview_img, "display", "none");
            }
        })
    };
    {
        let up = update_preview.clone();
        on(&url_input, "input", move |_e| up()).forget();
    }
    {
        let url_input = url_input.clone();
        let up = update_preview.clone();
        on(&file_btn, "click", move |_e| {
            let url_input = url_input.clone();
            let up = up.clone();
            wasm_bindgen_futures::spawn_local(async move { pick_image_file(url_input, up).await });
        })
        .forget();
    }
    {
        let dz = drop_zone.clone();
        on(&drop_zone, "dragover", move |e: Event| {
            e.prevent_default();
            dom::add_class(&dz, "dragover");
        })
        .forget();
    }
    {
        let dz = drop_zone.clone();
        on(&drop_zone, "dragleave", move |_e| dom::remove_class(&dz, "dragover")).forget();
    }
    {
        let dz = drop_zone.clone();
        let url_input = url_input.clone();
        let up = update_preview.clone();
        on(&drop_zone, "drop", move |e: Event| {
            e.prevent_default();
            dom::remove_class(&dz, "dragover");
            let file = e
                .dyn_ref::<web_sys::DragEvent>()
                .and_then(|d| d.data_transfer())
                .and_then(|dt| dt.files())
                .and_then(|f| f.item(0));
            if let Some(file) = file {
                url_input.set_value(&file.name());
                up();
            }
        })
        .forget();
    }

    let actions = dom::div("modal-actions");
    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();

    let insert_btn = button("Einfuegen", "primary");
    {
        let ov = overlay.clone();
        let (u, a, w) = (url_input.clone(), alt_input.clone(), width_input.clone());
        on(&insert_btn, "click", move |_e| {
            let url = js_trim(&u.value()).to_string();
            let alt = js_trim(&a.value()).to_string();
            let width = js_trim(&w.value()).to_string();
            let md = build_image_markdown(&url, &alt, &width);
            if !md.is_empty() {
                let ov = ov.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = bus::execute("editor:insert-at-cursor", args![md]).await;
                    ov.remove();
                });
            }
        })
        .forget();
    }
    actions.append_child(&insert_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();
    let _ = url_input.focus();

    if !prefill.url.is_empty() {
        update_preview();
    }
}

async fn pick_image_file(url_input: HtmlInputElement, update_preview: Rc<dyn Fn()>) {
    if crate::ipc::is_tauri() {
        let opts = crate::ipc::OpenOptions {
            filters: vec![crate::ipc::DialogFilter::new("Bilder", &IMAGE_EXTENSIONS)],
            ..Default::default()
        };
        // abgebrochen: Fehler oder kein Pfad
        if let Ok(paths) = crate::ipc::open_dialog(opts).await {
            if let Some(path) = paths.into_iter().next() {
                url_input.set_value(&path);
                update_preview();
            }
        }
    } else {
        let input: HtmlInputElement = el("input", "", None).unchecked_into();
        input.set_type("file");
        input.set_accept("image/*");
        let i2 = input.clone();
        on(&input, "change", move |_e| {
            if let Some(file) = i2.files().and_then(|f| f.item(0)) {
                url_input.set_value(&file.name());
                update_preview();
            }
        })
        .forget();
        input.click();
    }
}

// ---------------------------------------------------------------- Link-Wizard

#[derive(Default, Clone)]
pub struct LinkPrefill {
    pub url: String,
    pub text: String,
    pub title: String,
    pub new_tab: bool,
}

pub fn open_link_wizard(prefill: LinkPrefill) {
    let overlay = make_overlay();
    let modal = dom::div("modal");
    modal.set_id("link-wizard");

    modal.append_child(&el("h3", "", Some("Link einfuegen"))).ok();

    modal.append_child(&label("URL:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let url_input = text_input("formula-input", "https://...", &prefill.url);
    modal.append_child(&url_input).ok();

    modal.append_child(&label("Anzeige-Text:", "display:block;font-size:13px;margin-top:8px;")).ok();
    let text_input_el = text_input("formula-input", "Linktext", &prefill.text);
    modal.append_child(&text_input_el).ok();

    modal
        .append_child(&label("Titel (optional, erscheint als Tooltip):", "display:block;font-size:13px;margin-top:8px;"))
        .ok();
    let title_input = text_input("formula-input", "leer lassen fuer keinen Titel", &prefill.title);
    modal.append_child(&title_input).ok();

    let new_tab_row = label("", "display:flex;align-items:center;gap:8px;margin-top:10px;font-size:13px;cursor:pointer;");
    let new_tab_check: HtmlInputElement = el("input", "", None).unchecked_into();
    new_tab_check.set_type("checkbox");
    new_tab_check.set_checked(prefill.new_tab);
    new_tab_row.append_child(&new_tab_check).ok();
    new_tab_row.append_child(&dom::document().create_text_node("In neuem Tab oeffnen")).ok();
    modal.append_child(&new_tab_row).ok();

    let actions = dom::div("modal-actions");
    let cancel_btn = button("Abbrechen", "");
    {
        let ov = overlay.clone();
        on(&cancel_btn, "click", move |_e| ov.remove()).forget();
    }
    actions.append_child(&cancel_btn).ok();

    let insert_btn = button("Einfuegen", "primary");
    {
        let ov = overlay.clone();
        let (u, t, ti, nt) = (url_input.clone(), text_input_el.clone(), title_input.clone(), new_tab_check.clone());
        on(&insert_btn, "click", move |_e| {
            let url = js_trim(&u.value()).to_string();
            let text = js_trim(&t.value()).to_string();
            let title_val = js_trim(&ti.value()).to_string();
            let new_tab = nt.checked();
            let md = build_link_markdown(&url, &text, &title_val, new_tab);
            if !md.is_empty() {
                let ov = ov.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = bus::execute("editor:insert-at-cursor", args![md]).await;
                    ov.remove();
                });
            }
        })
        .forget();
    }
    actions.append_child(&insert_btn).ok();
    modal.append_child(&actions).ok();

    overlay.append_child(&modal).ok();
    close_on_escape(&overlay);
    dom::body().append_child(&overlay).ok();
    let _ = url_input.focus();
}

// ---------------------------------------------------------------- Init

/// Befehl, der einen anderen Befehl mit festen Textargumenten ausfuehrt.
fn register_forward(name: &'static str, target: &'static str, fixed: &'static [&'static str]) {
    bus::register(name, move |_a| async move {
        let a: bus::Args = fixed.iter().map(|s| JsValue::from_str(s)).collect();
        bus::execute(target, a).await
    });
}

pub fn init_insert_helpers() {
    register_forward("format:bold", "editor:wrap-selection", &["**", "**"]);
    register_forward("format:italic", "editor:wrap-selection", &["*", "*"]);
    register_forward("format:strikethrough", "editor:wrap-selection", &["~~", "~~"]);
    register_forward("format:code", "editor:wrap-selection", &["`", "`"]);
    register_forward("format:heading", "editor:toggle-line-prefix", &["# "]);
    register_forward("format:heading-h1", "editor:toggle-line-prefix", &["# "]);
    register_forward("format:heading-h2", "editor:toggle-line-prefix", &["## "]);
    register_forward("format:heading-h3", "editor:toggle-line-prefix", &["### "]);
    register_forward("format:heading-h4", "editor:toggle-line-prefix", &["#### "]);
    register_forward("format:heading-h5", "editor:toggle-line-prefix", &["##### "]);
    register_forward("format:heading-h6", "editor:toggle-line-prefix", &["###### "]);
    register_forward("format:quote", "editor:prefix-line", &["> "]);
    register_forward("format:hr", "editor:insert-at-cursor", &["\n---\n"]);
    register_forward("format:list", "editor:prefix-line", &["- "]);
    register_forward("format:ordered-list", "editor:prefix-line", &["1. "]);

    bus::register("insert:image", |_a| async move {
        open_image_wizard(ImagePrefill::default());
        bus::ok()
    });

    bus::register("insert:link", |_a| async move {
        let selection = bus::execute("editor:get-selection", args![]).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
        open_link_wizard(LinkPrefill { text: selection, ..Default::default() });
        bus::ok()
    });

    bus::register("insert:checkbox", |_a| async move {
        let _ = bus::execute("editor:insert-at-cursor", args!["- [ ] "]).await;
        bus::ok()
    });

    // Bilder aus der Zwischenablage im Editor
    on(&dom::document(), "paste", move |e: Event| {
        let in_editor = e
            .target()
            .map(JsValue::from)
            .and_then(|t| dom::closest(&t, ".editor-pane"))
            .is_some();
        if !in_editor {
            return;
        }
        let files = match e.dyn_ref::<web_sys::ClipboardEvent>().and_then(|c| c.clipboard_data()).and_then(|d| d.files()) {
            Some(f) => f,
            None => return,
        };
        let mut img = None;
        for i in 0..files.length() {
            if let Some(f) = files.item(i) {
                if f.type_().starts_with("image/") {
                    img = Some(f);
                    break;
                }
            }
        }
        let img_file = match img {
            Some(f) => f,
            None => return,
        };
        e.prevent_default();
        let url = web_sys::Url::create_object_url_with_blob(&img_file).unwrap_or_default();
        let name = img_file.name();
        // name.replace(/\.[^.]+$/, '')
        let alt = match name.rfind('.') {
            Some(idx) if idx + 1 < name.len() => name[..idx].to_string(),
            _ => name.clone(),
        };
        open_image_wizard(ImagePrefill { url, alt, width: String::new() });
    })
    .forget();

    bus::register("insert:menu", |_a| async move {
        let overlay = make_overlay();
        let modal = dom::div("modal");
        modal.append_child(&el("h3", "", Some("Einfuegen"))).ok();
        let items = [("Bild", "insert:image"), ("Link", "insert:link"), ("Kontrollkaestchen", "insert:checkbox")];
        for (label_text, cmd) in items {
            let btn = el("button", "", Some(label_text));
            dom::set_attr(
                &btn,
                "style",
                "display:block;width:100%;text-align:left;padding:8px 12px;margin:4px 0;cursor:pointer;border:1px solid var(--border);border-radius:4px;background:var(--bg-secondary);color:var(--fg);font-size:14px;",
            );
            let ov = overlay.clone();
            on(&btn, "click", move |_e| {
                ov.remove();
                exec_ignore(cmd, args![]);
            })
            .forget();
            modal.append_child(&btn).ok();
        }
        overlay.append_child(&modal).ok();
        dom::body().append_child(&overlay).ok();
        bus::ok()
    });
}

