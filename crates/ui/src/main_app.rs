//! Vorbild: src/main.js
//!
//! Initialisierung der Oberflaeche in derselben Reihenfolge wie main.js.
use crate::bus;
use crate::dom;
use crate::ipc;
use crate::modules as m;
use crate::plugins::{set_intern, PluginHost};
use crate::settings::{get_setting, get_str, set_setting};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

const DEMO_CONTENT: &str = r#"# Willkommen in Entropy

> Ein schlanker Markdown-Editor und -Viewer.

## Funktionen

- [x] Geteilte Ansicht
- [ ] Synchrones Scrollen
- [ ] Kontrollkaestchen anklickbar

### Codeblock

```javascript
function hello() {
  console.log("Hallo Welt");
}
```

### Mathematik

Inline: $E = mc^2$

Block:

$$
\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}
$$

### Tabelle

| Spalte A | Spalte B |
|----------|----------|
| Wert 1   | Wert 2   |
| Wert 3   | Wert 4   |

### Fussnoten

Hier ist ein Satz mit einer Fussnote[^1].

[^1]: Das ist die Fussnote.

### Diagramm

```mermaid
graph LR
  A[Editor] --> B[Renderer]
  B --> C[Preview]
```

---

*Ende des Dokuments.*
"#;

fn tabs_open(name: &str, content: &str, meta: JsValue) -> bus::Args {
    vec![JsValue::from_str(name), JsValue::from_str(content), meta]
}

fn excel_on_file_opened(path: String) {
    wasm_bindgen_futures::spawn_local(async move { m::excel_wizard::on_file_opened(Some(&path)).await });
}

pub async fn init(host: PluginHost) -> Result<(), JsValue> {
    set_intern(host.is_intern);
    let toolbar = dom::by_id("toolbar");
    crate::settings::init_settings();
    migrate_old_settings();

    // Befehle, die auf den aktiven Datei-Bereich wirken
    m::zoom::init_zoom();
    m::editor::init_editor_commands();
    m::renderer::register_preview_commands();
    m::sync_scroll::register_sync_scroll_commands();
    m::splitter::register_splitter_commands();
    m::status_bar::register_status_commands();
    m::md_header::register_md_header_commands();
    m::icon_toolbar::register_icon_toolbar_commands();
    m::areas::register_view_commands();
    m::viewer::init_viewer();
    m::tabs::init_tabs();
    m::file_sync::init_file_sync();

    // Datei-Bereiche aufbauen (Andock-System)
    m::dock::init_dock();

    m::theme::init_theme();
    m::toc::init_toc();
    m::doc_hierarchy::init_doc_hierarchy();
    m::insert_helpers::init_insert_helpers();
    m::export_html::init_export_html();
    m::export_pdf::init_export_pdf();
    m::updater::init_updater();
    m::settings_window::init_settings_window();
    m::table_wizard::init_table_wizard();
    m::formula_editor::init_formula_editor();
    m::flowchart_wizard::init_flowchart_wizard();
    m::gantt_wizard::init_gantt_wizard();
    m::footnote_tool::init_footnote_tool();
    m::file_open::init_file_open();
    m::notebooks::init_notebooks();
    m::new_file::init_new_file();
    m::drag_drop::init_drag_drop();
    m::outline_numbering::init_outline_numbering();
    m::formula_library::init_formula_library();
    m::excel_wizard::init_excel_wizard();
    m::context_menu::init_context_menu();
    (host.init)().await;

    bus::register("file:open", |_a| async move {
        if ipc::is_tauri() {
            let paths = ipc::open_dialog(ipc::OpenOptions {
                filters: vec![
                    ipc::DialogFilter::new(
                        "Unterstuetzte Dateien",
                        &["md", "markdown", "txt", "pdf", "xlsx", "xlsm", "xls", "ods", "csv"],
                    ),
                    ipc::DialogFilter::new("Markdown", &["md", "markdown"]),
                    ipc::DialogFilter::new("Alle Dateien", &["*"]),
                ],
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&e))?;
            if let Some(path) = paths.into_iter().next().filter(|p| !p.is_empty()) {
                bus::execute("files:open", crate::args![path.as_str()]).await?;
                excel_on_file_opened(path);
            }
        } else {
            let input: web_sys::HtmlInputElement = dom::el("input", "", None).unchecked_into();
            input.set_type("file");
            input.set_accept(".md,.markdown");
            let inp = input.clone();
            dom::on(&input, "change", move |_| {
                let Some(file) = inp.files().and_then(|f| f.get(0)) else { return };
                wasm_bindgen_futures::spawn_local(async move {
                    let Ok(text) = wasm_bindgen_futures::JsFuture::from(file.text()).await else { return };
                    let content = text.as_string().unwrap_or_default();
                    let _ = bus::execute("tabs:open", tabs_open(&file.name(), &content, dom::obj())).await;
                });
            })
            .forget();
            input.click();
        }
        bus::ok()
    });

    bus::register("file:save", |_a| async move {
        if bus::execute("viewer:is-active", crate::args![]).await?.is_truthy() {
            bus::execute("viewer:save", crate::args![]).await?;
            return bus::ok();
        }
        // Neue Datei ohne Speicherort: erst Ort und Namen waehlen
        let tab = bus::execute("tabs:get-active", crate::args![]).await?;
        if tab.is_object() {
            let path = dom::get(&dom::get(&tab, "meta"), "path");
            if !path.is_truthy() {
                bus::execute("file:save-as", crate::args![]).await?;
                return bus::ok();
            }
        }
        bus::execute("auto-save:save-now", crate::args![]).await?;
        bus::ok()
    });

    bus::register("file:export-html", |_a| async move {
        bus::execute("export:html", crate::args![]).await?;
        bus::ok()
    });

    // excel:import wird von init_excel_wizard() registriert

    bus::register("tutorial:open", |_a| async move {
        let path = get_str("tutorialFile");
        if path.is_empty() {
            m::dialogs::show_message(
                "Keine Tutorial-Datei konfiguriert. Bitte unter Extras → Einstellungen festlegen.",
                "info",
            )
            .await;
            return bus::ok();
        }
        if ipc::is_tauri() {
            if let Ok(content) = ipc::read_text_file(&path).await {
                let name = path.split('/').last().unwrap_or("").to_string();
                let meta = dom::obj();
                dom::set(&meta, "path", &JsValue::from_str(&path));
                bus::execute("tabs:open", tabs_open(&name, &content, meta)).await?;
            }
        }
        bus::ok()
    });

    bus::register("formula:library", |_a| async move {
        bus::execute("formula:library-open", crate::args![]).await?;
        bus::ok()
    });

    if let Some(tb) = &toolbar {
        m::toolbar::init_toolbar(tb);
    }
    m::exit_guard::init_exit_guard();

    m::dock::restore_session().await;

    let mut startup_files: Vec<String> = Vec::new();
    if ipc::is_tauri() {
        startup_files = ipc::get_startup_files().await.unwrap_or_default();
    }
    for path in startup_files {
        // nicht lesbar: ueberspringen
        if bus::execute("files:open", crate::args![path.as_str()]).await.is_ok() {
            excel_on_file_opened(path);
        }
    }
    if crate::area_registry::all_tabs().is_empty() {
        let _ = bus::execute("tabs:open", tabs_open("Willkommen.md", DEMO_CONTENT, dom::obj())).await;
    }

    // Oberflaeche ist gezeichnet: Wayland-Versuch des AppImage gilt als bestanden
    if ipc::is_tauri() {
        dom::request_animation_frame(|| {
            dom::request_animation_frame(|| {
                wasm_bindgen_futures::spawn_local(async {
                    let _ = ipc::invoke_raw("display_backend_ready", dom::obj()).await;
                });
            });
        });
    }
    Ok(())
}

/// Einstellungen frueherer Versionen uebernehmen.
fn migrate_old_settings() {
    // Content liegt nur links oder rechts (frueher auch oben und unten)
    let toc = get_setting("tocSide");
    if toc != json!("left") && toc != json!("right") {
        set_setting("tocSide", json!("right"));
    }
    if crate::settings::get_bool("dockLayout") {
        return;
    }
    // Number(getSetting('notebooksWidth'))
    let width = match get_setting("notebooksWidth") {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
        Value::Bool(b) => {
            if b {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    if width != 0.0 && !width.is_nan() && width != 260.0 {
        let key = if get_setting("notebookSide") == json!("right") { "colWidthRight" } else { "colWidthLeft" };
        set_setting(key, json!(width));
    }
}
