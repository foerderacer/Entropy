//! Vorbild: src/modules/settings-window.js
//! Einstellungs-Dialog (inkl. Vorlagen-Ordner, Tutorial, TOC-Seite).
use crate::dom::{self, document, el, on, Listener};
use crate::ipc::{self, DialogFilter, OpenOptions};
use crate::modules::dialogs::show_message;
use crate::plugins::updater_active;
use crate::settings::{get_all_settings, get_bool, get_setting, set_setting};
use crate::{args, bus};
use futures::future::LocalBoxFuture;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Event, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

/// Wird beim Speichern aufgerufen (JS: von der Erweiterung zurueckgegebene async-Funktion).
pub type ExtSaver = Rc<dyn Fn() -> LocalBoxFuture<'static, ()>>;

/// Was eine Erweiterung beim Aufbau des Fensters bekommt (JS: `{ form, row, el }`).
pub struct SettingsExtCtx {
    pub form: HtmlElement,
}
impl SettingsExtCtx {
    /// JS: row(label, input)
    pub fn row(&self, label: &str, input: &HtmlElement) -> HtmlElement {
        row(label, input)
    }
    /// JS: el(tag, { cls, text })
    pub fn el(&self, tag: &str, cls: &str, text: Option<&str>) -> HtmlElement {
        el(tag, cls, text)
    }
}

/// Erweiterungen koennen eigene Zeilen ins Einstellungsfenster haengen.
/// `fn(ctx)` baut die Zeilen und gibt optional eine async-Funktion zurueck, die beim Speichern aufgerufen wird.
pub type SettingsExtension = Rc<dyn Fn(&SettingsExtCtx) -> Option<ExtSaver>>;

thread_local! {
    static EXTENSIONS: RefCell<Vec<SettingsExtension>> = RefCell::new(Vec::new());
}

pub fn register_settings_extension(f: impl Fn(&SettingsExtCtx) -> Option<ExtSaver> + 'static) {
    EXTENSIONS.with(|e| e.borrow_mut().push(Rc::new(f)));
}

pub fn init_settings_window() {
    bus::register("settings:open-window", |a| async move {
        let section = bus::arg_str(&a, 0);
        show_settings_dialog(section).await;
        bus::ok()
    });
}

fn row(label: &str, input: &HtmlElement) -> HtmlElement {
    let r = el("div", "settings-row", None);
    r.append_child(&el("label", "", Some(label))).unwrap();
    r.append_child(input).unwrap();
    r
}

fn select(opts: &[(&str, &str)], value: &str) -> HtmlSelectElement {
    let s: HtmlSelectElement = el("select", "", None).unchecked_into();
    for (v, t) in opts {
        let o = el("option", "", Some(t));
        dom::set_attr(&o, "value", v);
        if *v == value {
            o.unchecked_ref::<web_sys::HtmlOptionElement>().set_selected(true);
        }
        s.append_child(&o).unwrap();
    }
    s
}

fn input(kind: &str) -> HtmlInputElement {
    let i: HtmlInputElement = el("input", "", None).unchecked_into();
    i.set_type(kind);
    i
}

/// Eingabefeld mit "..."-Knopf (Ordner- bzw. Dateiwahl nur in der Desktop-App).
fn path_picker(initial: &str, directory: bool, extensions: &[&str]) -> (HtmlElement, HtmlInputElement) {
    let wrap = el("div", "settings-path-wrap", None);
    let text = input("text");
    text.set_value(initial);
    text.set_class_name("settings-path-input");
    let btn = el("button", "settings-path-btn", Some("..."));
    {
        let text = text.clone();
        let extensions: Vec<String> = extensions.iter().map(|s| s.to_string()).collect();
        on(&btn, "click", move |_| {
            if !ipc::is_tauri() {
                return;
            }
            let text = text.clone();
            let extensions = extensions.clone();
            spawn_local(async move {
                let mut opts = OpenOptions::default();
                if directory {
                    opts.directory = true;
                } else {
                    opts.filters = vec![DialogFilter { name: "Dateien".into(), extensions }];
                }
                // Abgebrochen / Fehler: ignorieren
                if let Ok(paths) = ipc::open_dialog(opts).await {
                    if let Some(p) = paths.into_iter().next().filter(|p| !p.is_empty()) {
                        text.set_value(&p);
                    }
                }
            });
        });
    }
    wrap.append_child(&text).unwrap();
    wrap.append_child(&btn).unwrap();
    (wrap, text)
}

fn s_or(key: &str, default: &str) -> String {
    match get_setting(key) {
        Value::String(s) if !s.is_empty() => s,
        _ => default.to_string(),
    }
}

/// JS `String(s.autoSaveDelay)`
fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn remove_listener_later(l: Rc<RefCell<Option<Listener>>>) {
    // Verzoegert: wird aus dem Listener selbst heraus aufgerufen.
    if let Some(l) = l.borrow_mut().take() {
        dom::set_timeout(0, move || l.remove());
    }
}

async fn show_settings_dialog(section: Option<String>) {
    let s = get_all_settings();
    // Notschalter Kompatibilitaetsmodus: nur fuer das AppImage unter Linux mit Wayland
    let display: Option<JsValue> = if ipc::is_tauri() {
        ipc::invoke_raw("display_backend_info", dom::obj()).await.ok()
    } else {
        None
    };
    let display_get = |k: &str| display.as_ref().map(|d| dom::get(d, k)).unwrap_or(JsValue::UNDEFINED);
    let overlay = el("div", "modal-overlay", None);
    let modal = el("div", "modal modal-medium", None);

    modal.append_child(&el("h3", "", Some("Einstellungen"))).unwrap();

    let form = el("div", "settings-form", None);
    let theme_opts = [("system", "System"), ("light", "Hell"), ("dark", "Dunkel")];
    let sv = |k: &str| s.get(k).cloned().unwrap_or(Value::Null);
    let sstr = |k: &str| match sv(k) {
        Value::String(x) => x,
        _ => String::new(),
    };

    let theme_label = el("div", "settings-section-label", Some("Thema"));
    form.append_child(&theme_label).unwrap();

    let hd_theme_sel = select(&theme_opts, &sstr("headerTheme"));
    form.append_child(&row("Header-Thema", &hd_theme_sel)).unwrap();

    let nb_theme_sel = select(&theme_opts, &sstr("notebookTheme"));
    form.append_child(&row("Notebook-Thema", &nb_theme_sel)).unwrap();

    let ed_theme_sel = select(&theme_opts, &sstr("editorTheme"));
    form.append_child(&row("Editor-Thema", &ed_theme_sel)).unwrap();

    let pv_theme_sel = select(&theme_opts, &sstr("previewTheme"));
    form.append_child(&row("Vorschau-Thema", &pv_theme_sel)).unwrap();

    form.append_child(&el("div", "settings-section-label", Some("Allgemein"))).unwrap();

    let pm_sel = select(&[("flat", "Flache Liste"), ("submenu", "Untermenues")], &s_or("pluginMenuStyle", "flat"));
    form.append_child(&row("Plugin-Menue", &pm_sel)).unwrap();

    let as_input = input("number");
    as_input.set_min("10");
    as_input.set_max("600");
    as_input.set_step("10");
    as_input.set_value(&js_string(&sv("autoSaveDelay")));
    form.append_child(&row("Auto-Speichern (Sek.)", &as_input)).unwrap();

    let ln_check = input("checkbox");
    ln_check.set_checked(get_bool("lineNumbers"));
    form.append_child(&row("Zeilennummern", &ln_check)).unwrap();

    let ww_check = input("checkbox");
    ww_check.set_checked(get_bool("wordWrap"));
    form.append_child(&row("Zeilenumbruch", &ww_check)).unwrap();

    let toc_side_sel = select(
        &[("right", "Rechts"), ("left", "Links")],
        if sstr("tocSide") == "left" { "left" } else { "right" },
    );
    form.append_child(&row("Content-Seite", &toc_side_sel)).unwrap();

    let nb_side_sel = select(&[("left", "Links"), ("right", "Rechts")], &s_or("notebookSide", "left"));
    form.append_child(&row("Notebook-Seite", &nb_side_sel)).unwrap();

    let (tpl_wrap, tpl_text) = path_picker(&sstr("templateFolder"), true, &[]);
    form.append_child(&row("Vorlagen-Ordner", &tpl_wrap)).unwrap();

    let (tut_wrap, tut_text) = path_picker(&sstr("tutorialFile"), false, &["md", "markdown"]);
    form.append_child(&row("Tutorial-Datei", &tut_wrap)).unwrap();

    let mut au_check: Option<HtmlInputElement> = None;
    if updater_active() {
        let c = input("checkbox");
        c.set_checked(sv("autoUpdate") != Value::Bool(false));
        form.append_child(&row("Auto-Update", &c)).unwrap();
        au_check = Some(c);
    }

    let mut compat_check: Option<HtmlInputElement> = None;
    let display_compat = display_get("compat").is_truthy();
    if display_get("applicable").is_truthy() {
        let c = input("checkbox");
        c.set_checked(display_compat);
        let r = row("Kompatibilitaetsmodus", &c);
        let active = if display_get("active").as_string().as_deref() == Some("wayland") { "Wayland" } else { "X11" };
        r.set_title(&format!(
            "Erzwingt die Anzeige ueber X11 (aktuell: {active}). Wirkt nach dem Neustart."
        ));
        form.append_child(&r).unwrap();
        compat_check = Some(c);
    }

    let ext_ctx = SettingsExtCtx { form: form.clone() };
    let exts: Vec<SettingsExtension> = EXTENSIONS.with(|e| e.borrow().clone());
    let ext_savers: Vec<ExtSaver> = exts.iter().filter_map(|f| f(&ext_ctx)).collect();

    modal.append_child(&form).unwrap();

    let actions = el("div", "modal-actions", None);
    let cancel_btn = el("button", "", Some("Abbrechen"));
    {
        let overlay = overlay.clone();
        on(&cancel_btn, "click", move |_| overlay.remove());
    }
    actions.append_child(&cancel_btn).unwrap();
    let save_btn = el("button", "primary", Some("Speichern"));
    {
        let overlay = overlay.clone();
        let (hd, nb, ed, pv, pm) = (
            hd_theme_sel.clone(), nb_theme_sel.clone(), ed_theme_sel.clone(), pv_theme_sel.clone(), pm_sel.clone(),
        );
        let (as_input, ln_check, ww_check) = (as_input.clone(), ln_check.clone(), ww_check.clone());
        let (tpl_text, tut_text) = (tpl_text.clone(), tut_text.clone());
        let (toc_side_sel, nb_side_sel) = (toc_side_sel.clone(), nb_side_sel.clone());
        on(&save_btn, "click", move |_| {
            let overlay = overlay.clone();
            let (hd, nb, ed, pv, pm) = (hd.clone(), nb.clone(), ed.clone(), pv.clone(), pm.clone());
            let (as_input, ln_check, ww_check) = (as_input.clone(), ln_check.clone(), ww_check.clone());
            let (tpl_text, tut_text) = (tpl_text.clone(), tut_text.clone());
            let (toc_side_sel, nb_side_sel) = (toc_side_sel.clone(), nb_side_sel.clone());
            let au_check = au_check.clone();
            let compat_check = compat_check.clone();
            let ext_savers = ext_savers.clone();
            spawn_local(async move {
                set_setting("headerTheme", Value::String(hd.value()));
                set_setting("notebookTheme", Value::String(nb.value()));
                set_setting("editorTheme", Value::String(ed.value()));
                set_setting("previewTheme", Value::String(pv.value()));

                if get_setting("pluginMenuStyle") != Value::String(pm.value()) {
                    set_setting("pluginMenuStyle", Value::String(pm.value()));
                    if bus::has("toolbar:refresh") {
                        let _ = bus::execute("toolbar:refresh", args![]).await;
                    }
                }

                if let Some(c) = &compat_check {
                    if c.checked() != display_compat {
                        let a = dom::obj();
                        dom::set(&a, "on", &JsValue::from_bool(c.checked()));
                        let _ = ipc::invoke_raw("display_backend_set_compat", a).await;
                        spawn_local(async {
                            show_message("Der Kompatibilitaetsmodus wirkt nach dem Neustart von Entropy.", "info").await;
                        });
                    }
                }

                // parseInt(value, 10): NaN wird in JSON zu null
                set_setting("autoSaveDelay", parse_int(&as_input.value()));
                set_setting("lineNumbers", Value::Bool(ln_check.checked()));
                set_setting("wordWrap", Value::Bool(ww_check.checked()));
                set_setting("templateFolder", Value::String(tpl_text.value().trim().to_string()));
                set_setting("tutorialFile", Value::String(tut_text.value().trim().to_string()));

                if let Some(c) = &au_check {
                    set_setting("autoUpdate", Value::Bool(c.checked()));
                }

                for save_ext in &ext_savers {
                    save_ext().await;
                }

                let prev_toc_side = get_setting("tocSide");
                let new_toc_side = toc_side_sel.value();
                set_setting("tocSide", Value::String(new_toc_side.clone()));
                if prev_toc_side != Value::String(new_toc_side.clone()) && bus::has("toc:set-side") {
                    let _ = bus::execute("toc:set-side", args![new_toc_side]).await;
                }

                let prev_nb_side = s_or("notebookSide", "left");
                if prev_nb_side != nb_side_sel.value() && bus::has("notebooks:set-side") {
                    let _ = bus::execute("notebooks:set-side", args![nb_side_sel.value()]).await;
                }

                if bus::has("theme:apply-panels") {
                    let _ = bus::execute("theme:apply-panels", args![]).await;
                }
                overlay.remove();
            });
        });
    }
    actions.append_child(&save_btn).unwrap();
    modal.append_child(&actions).unwrap();

    overlay.append_child(&modal).unwrap();
    {
        let overlay_js: JsValue = overlay.clone().into();
        let overlay2 = overlay.clone();
        on(&overlay, "click", move |e: Event| {
            if e.target().map(|t| JsValue::from(t) == overlay_js).unwrap_or(false) {
                overlay2.remove();
            }
        });
    }
    {
        let esc: Rc<RefCell<Option<Listener>>> = Rc::new(RefCell::new(None));
        let esc2 = esc.clone();
        let overlay = overlay.clone();
        let l = on(&document(), "keydown", move |e: Event| {
            if e.dyn_ref::<KeyboardEvent>().map(|k| k.key() == "Escape").unwrap_or(false) {
                overlay.remove();
                remove_listener_later(esc2.clone());
            }
        });
        *esc.borrow_mut() = Some(l);
    }
    dom::body().append_child(&overlay).unwrap();
    if section.as_deref() == Some("theme") {
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_block(web_sys::ScrollLogicalPosition::Start);
        theme_label.scroll_into_view_with_scroll_into_view_options(&opts);
        let _ = hd_theme_sel.focus();
    }
}

/// JS parseInt(text, 10) als JSON-Wert (NaN -> null, wie JSON.stringify es speichert).
fn parse_int(text: &str) -> Value {
    let t = text.trim_start();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let n: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
    if n.is_empty() {
        return Value::Null;
    }
    match n.parse::<i64>() {
        Ok(v) => Value::from(if neg { -v } else { v }),
        Err(_) => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_int_wie_js() {
        assert_eq!(parse_int("120"), Value::from(120));
        assert_eq!(parse_int(" 30abc"), Value::from(30));
        assert_eq!(parse_int("-5"), Value::from(-5));
        assert_eq!(parse_int(""), Value::Null);
        assert_eq!(parse_int("x"), Value::Null);
    }
}
