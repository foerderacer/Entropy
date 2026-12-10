//! Vorbild: src/modules/excel-wizard.js
//! Excel-Import (Bereich waehlen, als Markdown-Tabelle einfuegen) und Auto-Update ueber ein Sidecar
//! `.{name}.entropy.json`. Reine Teile (Bereiche, Tabelle, Hash, Sidecar): `entropy_core::excel_wizard`.
//!
//! ABWEICHUNG: Excel wird nicht mehr mit SheetJS im Browser gelesen, sondern ueber den Tauri-Befehl
//! `excel_read`: `invoke("excel_read", { path })` -> `{ sheets: [{ name, cells: [[wert|null, ...], ...] }] }`
//! (belegter Bereich ab A1; Werte als Zahl/String/Bool/null). Ein Klick auf die Ablageflaeche oeffnet deshalb den
//! Dateidialog (statt `<input type=file>`), und eine auf die Flaeche gezogene Datei wird ueber ihren Namen als
//! Pfad gelesen (wie beim Ablegen auf den Editor im Original).
use crate::modules::dialogs::show_message;
use crate::{args, bus, dom, ipc};
use entropy_core::excel_wizard::*;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{DragEvent, Event, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlSelectElement};

// ─── Sidecar-Hilfsfunktionen ─────────────────────────────────────────────────

fn local_storage() -> Option<web_sys::Storage> {
    dom::window().local_storage().ok().flatten()
}

async fn read_sidecar(md_path: &str) -> Option<Sidecar> {
    if ipc::is_tauri() {
        let text = ipc::read_text_file(&sidecar_path(md_path)).await.ok()?;
        return sidecar_from_json(&text);
    }
    let raw = local_storage()?.get_item(&format!("entropy-sidecar:{md_path}")).ok().flatten()?;
    if raw.is_empty() {
        return None;
    }
    sidecar_from_json(&raw)
}

async fn write_sidecar(md_path: &str, data: &Sidecar) -> Result<(), String> {
    let json = sidecar_to_json(data);
    if ipc::is_tauri() {
        ipc::write_text_file(&sidecar_path(md_path), &json).await
    } else {
        local_storage()
            .ok_or_else(|| "kein localStorage".to_string())?
            .set_item(&format!("entropy-sidecar:{md_path}"), &json)
            .map_err(|e| dom::err_text(&e))
    }
}

/// Excel lesen ueber den Tauri-Befehl `excel_read`.
async fn read_excel_file(file_path: &str) -> Result<ExcelWorkbook, String> {
    if !ipc::is_tauri() {
        return Err("readExcelFile: kein Tauri-Kontext".to_string());
    }
    ipc::invoke::<ExcelWorkbook>("excel_read", &json!({ "path": file_path })).await
}

fn generate_uuid_js() -> String {
    let crypto = dom::get(&dom::window(), "crypto");
    if let Ok(f) = js_sys::Reflect::get(&crypto, &JsValue::from_str("randomUUID")) {
        if let Some(f) = f.dyn_ref::<js_sys::Function>() {
            if let Ok(v) = f.call0(&crypto) {
                if let Some(s) = v.as_string() {
                    return s;
                }
            }
        }
    }
    generate_uuid(js_sys::Math::random)
}

fn last_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_target(ev: &Event, el: &HtmlElement) -> bool {
    ev.target()
        .map(|t| {
            let a: &JsValue = t.as_ref();
            let b: &JsValue = el.as_ref();
            a == b
        })
        .unwrap_or(false)
}

// ─── Update-Button im Toolbar ─────────────────────────────────────────────────

thread_local! {
    static UPDATE_BTN: RefCell<Option<HtmlElement>> = RefCell::new(None);
    static CURRENT_MD_PATH: RefCell<Option<String>> = RefCell::new(None);
}

fn show_update_button(md_path: &str) {
    CURRENT_MD_PATH.with(|c| *c.borrow_mut() = Some(md_path.to_string()));
    if UPDATE_BTN.with(|b| b.borrow().is_some()) {
        return;
    }
    let Some(toolbar) = dom::by_id("toolbar") else { return };
    let btn = dom::el("button", "", Some("Excel aktualisieren"));
    btn.set_id("excel-update-btn");
    btn.set_title("Excel-Quellen auf Aenderungen pruefen");
    dom::set_attr(&btn, "style", "margin-left:auto;background:var(--accent,#0066cc);color:#fff;border:none;padding:2px 10px;border-radius:3px;cursor:pointer;font-size:13px;");
    dom::on(&btn, "click", |_| bus::fire("excel:check-updates", args![]));
    let _ = toolbar.append_child(&btn);
    UPDATE_BTN.with(|b| *b.borrow_mut() = Some(btn));
}

fn hide_update_button() {
    if let Some(b) = UPDATE_BTN.with(|b| b.borrow_mut().take()) {
        b.remove();
    }
}

// ─── Hauptmodul-Export ────────────────────────────────────────────────────────

pub fn init_excel_wizard() {
    bus::register("excel:import", |_| async move {
        show_import_dialog(None);
        bus::ok()
    });
    bus::register("excel:import-file", |a| async move {
        show_import_dialog(bus::arg_str(&a, 0));
        bus::ok()
    });
    bus::register("excel:check-updates", |_| async move {
        let p = CURRENT_MD_PATH.with(|c| c.borrow().clone());
        if let Some(p) = p.filter(|p| !p.is_empty()) {
            check_and_update_all(&p).await;
        }
        bus::ok()
    });
}

pub async fn on_file_opened(md_path: Option<&str>) {
    let Some(md_path) = md_path.filter(|p| !p.is_empty()) else {
        hide_update_button();
        return;
    };
    CURRENT_MD_PATH.with(|c| *c.borrow_mut() = Some(md_path.to_string()));
    let sidecar = read_sidecar(md_path).await;
    if sidecar.map(|s| s.excel_imports.iter().any(|i| i.auto_update)).unwrap_or(false) {
        show_update_button(md_path);
    } else {
        hide_update_button();
    }
}

// ─── Import-Dialog ────────────────────────────────────────────────────────────

#[derive(Default)]
struct DlgState {
    workbook: Option<ExcelWorkbook>,
    clicked_cells: Vec<(i64, i64)>,
    loaded_file_path: Option<String>,
}

struct Dlg {
    overlay: HtmlElement,
    drop_zone: HtmlElement,
    file_path_display: HtmlElement,
    sheet_sel: HtmlSelectElement,
    range_input: HtmlInputElement,
    preview_table: HtmlElement,
    preview_hint: HtmlElement,
    md_preview: HtmlElement,
    auto_check: HtmlInputElement,
    insert_btn: HtmlButtonElement,
    st: RefCell<DlgState>,
}

const ACCENT_LIGHT: &str = "var(--accent-light,#cce0ff)";

impl Dlg {
    fn current_sheet(&self) -> Option<ExcelSheet> {
        let st = self.st.borrow();
        st.workbook.as_ref().and_then(|wb| wb.sheet(&self.sheet_sel.value()).cloned())
    }

    fn update_md_preview(&self) {
        let range_str = self.range_input.value().trim().to_string();
        let parsed = parse_range_string(&range_str);
        let sheet = self.current_sheet();
        let (Some(parsed), Some(sheet)) = (parsed, sheet) else {
            self.md_preview.set_text_content(Some(if range_str.is_empty() { "(Bereich eingeben)" } else { "(Bereich ungueltig)" }));
            self.insert_btn.set_disabled(true);
            return;
        };
        let cells = range_cell_count(&parsed);
        if cells > IMPORT_MAX_CELLS {
            self.md_preview.set_text_content(Some(&too_large_text(cells)));
            self.insert_btn.set_disabled(true);
            return;
        }
        let rows = slice_sheet_data(&sheet, &parsed);
        if rows.is_empty() {
            self.md_preview.set_text_content(Some("(leerer Bereich)"));
            self.insert_btn.set_disabled(true);
            return;
        }
        self.md_preview.set_text_content(Some(&md_preview_text(&generate_markdown_table(&rows))));
        self.insert_btn.set_disabled(false);
    }

    fn render_cell_table(&self, sheet: Option<&ExcelSheet>) {
        self.preview_table.set_inner_html("");
        self.preview_hint.set_text_content(Some(&preview_hint(false)));
        let Some(sheet) = sheet else { return };
        let Some(used) = used_range(sheet) else { return };
        // Vorschau begrenzen; der Bereich selbst kann groesser sein
        let (shown, cut) = preview_range(&used);
        if cut {
            self.preview_hint.set_text_content(Some(&preview_hint(true)));
        }
        let data = slice_sheet_data(sheet, &shown);
        let total_cols = shown.end_col - shown.start_col + 1;
        let frag = dom::document().create_document_fragment();
        for (r, row) in data.iter().enumerate() {
            let tr = dom::el("tr", "", None);
            for c in 0..total_cols {
                let td = dom::el("td", "", Some(row.get(c as usize).map(|s| s.as_str()).unwrap_or("")));
                dom::set_attr(&td, "style", "border:1px solid var(--border,#ddd);padding:2px 6px;cursor:pointer;font-size:12px;white-space:nowrap;");
                dom::set_attr(&td, "data-r", &(r as i64 + shown.start_row).to_string());
                dom::set_attr(&td, "data-c", &(c + shown.start_col).to_string());
                let _ = tr.append_child(&td);
            }
            let _ = frag.append_child(&tr);
        }
        let _ = self.preview_table.append_child(&frag);
    }

    /// Vorbelegung des Bereichs: tatsaechlich belegte Zellen statt `!ref`.
    fn default_range(sheet: Option<&ExcelSheet>) -> String {
        sheet.and_then(used_range).map(|u| range_to_string(&u)).unwrap_or_default()
    }

    fn on_cell_click(&self, td: &HtmlElement) {
        let r: i64 = td.get_attribute("data-r").and_then(|s| s.parse().ok()).unwrap_or(0);
        let c: i64 = td.get_attribute("data-c").and_then(|s| s.parse().ok()).unwrap_or(0);
        let pair = {
            let mut st = self.st.borrow_mut();
            st.clicked_cells.push((r, c));
            if st.clicked_cells.len() >= 2 {
                let (a, b) = (st.clicked_cells[0], st.clicked_cells[1]);
                st.clicked_cells.clear();
                Some((a, b))
            } else {
                None
            }
        };
        match pair {
            Some(((ra, ca), (rb, cb))) => {
                let (r1, r2, c1, c2) = (ra.min(rb), ra.max(rb), ca.min(cb), ca.max(cb));
                self.range_input.set_value(&format!("{}{}:{}{}", col_index_to_letter(c1), r1 + 1, col_index_to_letter(c2), r2 + 1));
                self.update_md_preview();
                self.highlight_range();
            }
            None => {
                self.clear_highlight();
                dom::set_style(td, "background", ACCENT_LIGHT);
            }
        }
    }

    fn highlight_range(&self) {
        let parsed = parse_range_string(self.range_input.value().trim());
        for td in dom::query_all(&self.preview_table, "td") {
            let r: i64 = td.get_attribute("data-r").and_then(|s| s.parse().ok()).unwrap_or(0);
            let c: i64 = td.get_attribute("data-c").and_then(|s| s.parse().ok()).unwrap_or(0);
            let inside = parsed.map(|p| r >= p.start_row && r <= p.end_row && c >= p.start_col && c <= p.end_col).unwrap_or(false);
            dom::set_style(&td, "background", if inside { ACCENT_LIGHT } else { "" });
        }
    }

    fn clear_highlight(&self) {
        for td in dom::query_all(&self.preview_table, "td") {
            dom::set_style(&td, "background", "");
        }
    }

    /// Tabellenblatt-Auswahl fuellen und das erste Blatt anzeigen.
    fn apply_workbook(&self, wb: ExcelWorkbook) {
        self.sheet_sel.set_inner_html("");
        for (i, s) in wb.sheets.iter().enumerate() {
            let opt: web_sys::HtmlOptionElement = dom::document().create_element("option").unwrap().unchecked_into();
            opt.set_value(&s.name);
            opt.set_text_content(Some(&s.name));
            if i == 0 {
                opt.set_selected(true);
            }
            let _ = self.sheet_sel.append_child(&opt);
        }
        let first = wb.sheets.first().cloned();
        self.st.borrow_mut().workbook = Some(wb);
        self.render_cell_table(first.as_ref());
        self.range_input.set_value(&Self::default_range(first.as_ref()));
        self.update_md_preview();
    }

    /// Liest die Datei ueber `excel_read` und zeigt sie an.
    /// `zone_text`/`path_text`: Anzeige; `err_prefix`: Praefix der Fehlermeldung.
    async fn load_path(self: Rc<Self>, path: String, zone_text: String, path_text: String, err_prefix: &str) {
        match read_excel_file(&path).await {
            Ok(wb) => {
                self.st.borrow_mut().loaded_file_path = Some(path);
                self.drop_zone.set_text_content(Some(&zone_text));
                self.file_path_display.set_text_content(Some(&path_text));
                self.apply_workbook(wb);
            }
            Err(err) => self.file_path_display.set_text_content(Some(&format!("{err_prefix}{err}"))),
        }
    }

    /// Wie `loadFileIntoWizard`: Datei mit Namen (siehe ABWEICHUNG im Kopf).
    fn load_named(self: &Rc<Self>, name: String) {
        let me = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            me.load_path(name.clone(), name.clone(), name, "Fehler: ").await;
        });
    }
}

fn label(text: &str, style: &str) -> HtmlElement {
    let l = dom::el("label", "", Some(text));
    dom::set_attr(&l, "style", style);
    l
}

fn show_import_dialog(file_path: Option<String>) {
    let overlay = dom::el("div", "modal-overlay", None);
    overlay.set_id("excel-wizard");

    let modal = dom::el("div", "modal modal-large", None);

    let title = dom::el("h3", "", Some("Excel-Import"));
    let _ = modal.append_child(&title);

    // Datei-Auswahl
    let file_section = dom::div("");
    dom::set_attr(&file_section, "style", "margin-bottom:12px;");

    let _ = file_section.append_child(&label("Excel-Datei:", "display:block;font-size:13px;margin-bottom:4px;font-weight:600;"));

    let drop_zone = dom::el("div", "excel-drop-zone", Some("Datei hier ablegen oder auswaehlen"));
    dom::set_attr(&drop_zone, "style", "border:2px dashed var(--border,#ccc);padding:12px;text-align:center;border-radius:4px;cursor:pointer;font-size:13px;color:var(--muted,#888);margin-bottom:6px;");
    let _ = file_section.append_child(&drop_zone);

    let file_path_display = dom::div("");
    dom::set_attr(&file_path_display, "style", "font-size:12px;color:var(--muted,#888);margin-top:4px;min-height:16px;");
    let _ = file_section.append_child(&file_path_display);
    let _ = modal.append_child(&file_section);

    // Sheet-Dropdown
    let sheet_row = dom::div("");
    dom::set_attr(&sheet_row, "style", "display:flex;gap:12px;margin-bottom:12px;align-items:flex-end;");

    let sheet_group = dom::div("");
    dom::set_style(&sheet_group, "flex", "0 0 200px");
    let sheet_label = label("Tabellenblatt:", "display:block;font-size:13px;margin-bottom:4px;font-weight:600;");
    let sheet_sel: HtmlSelectElement = dom::document().create_element("select").unwrap().unchecked_into();
    dom::set_attr(&sheet_sel, "style", "width:100%;padding:4px;font-size:13px;");
    let placeholder: web_sys::HtmlOptionElement = dom::document().create_element("option").unwrap().unchecked_into();
    placeholder.set_text_content(Some("(erst Datei laden)"));
    placeholder.set_disabled(true);
    placeholder.set_selected(true);
    let _ = sheet_sel.append_child(&placeholder);
    let _ = sheet_group.append_child(&sheet_label);
    let _ = sheet_group.append_child(&sheet_sel);
    let _ = sheet_row.append_child(&sheet_group);

    // Bereich-Textfeld
    let range_group = dom::div("");
    dom::set_style(&range_group, "flex", "0 0 120px");
    let range_label = label("Bereich (z.B. A1:D10):", "display:block;font-size:13px;margin-bottom:4px;font-weight:600;");
    let range_input: HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
    range_input.set_type("text");
    range_input.set_placeholder("A1:D10");
    dom::set_attr(&range_input, "style", "width:100%;padding:4px;font-size:13px;box-sizing:border-box;");
    let _ = range_group.append_child(&range_label);
    let _ = range_group.append_child(&range_input);
    let _ = sheet_row.append_child(&range_group);

    let _ = modal.append_child(&sheet_row);

    // Klickbare Vorschau-Tabelle
    let preview_table_container = dom::div("");
    dom::set_attr(&preview_table_container, "style", "overflow:auto;max-height:180px;border:1px solid var(--border,#ccc);border-radius:4px;margin-bottom:12px;");
    let preview_table = dom::el("table", "", None);
    dom::set_attr(&preview_table, "style", "border-collapse:collapse;font-size:12px;");
    let _ = preview_table_container.append_child(&preview_table);

    let preview_hint = dom::el("div", "", Some("Klick auf Start- und Endzelle waehlt den Bereich."));
    dom::set_attr(&preview_hint, "style", "font-size:11px;color:var(--muted,#888);margin-bottom:4px;");
    let _ = modal.append_child(&preview_hint);
    let _ = modal.append_child(&preview_table_container);

    // Markdown-Vorschau
    let md_preview_label = dom::el("div", "", Some("Erzeugte Markdown-Tabelle:"));
    dom::set_attr(&md_preview_label, "style", "font-size:13px;font-weight:600;margin-bottom:4px;");
    let _ = modal.append_child(&md_preview_label);

    let md_preview = dom::el("pre", "", Some("(noch keine Datei geladen)"));
    dom::set_attr(&md_preview, "style", "background:var(--bg-secondary,#f5f5f5);padding:8px;border-radius:4px;font-size:12px;overflow:auto;max-height:120px;margin-bottom:12px;white-space:pre-wrap;");
    let _ = modal.append_child(&md_preview);

    // Auto-Update Checkbox
    let auto_row = dom::div("");
    dom::set_attr(&auto_row, "style", "display:flex;align-items:center;gap:8px;margin-bottom:16px;");
    let auto_check: HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
    auto_check.set_type("checkbox");
    auto_check.set_id("excel-auto-update");
    let auto_label = dom::el("label", "", Some("Auto-Update aktivieren"));
    let _ = auto_label.set_attribute("for", "excel-auto-update");
    dom::set_style(&auto_label, "font-size", "13px");
    let _ = auto_row.append_child(&auto_check);
    let _ = auto_row.append_child(&auto_label);
    let _ = modal.append_child(&auto_row);

    // Aktionen
    let actions = dom::el("div", "modal-actions", None);
    let cancel_btn = dom::el("button", "", Some("Abbrechen"));
    {
        let overlay = overlay.clone();
        dom::on(&cancel_btn, "click", move |_| overlay.remove());
    }
    let insert_btn: HtmlButtonElement = dom::el("button", "btn-primary", Some("Einfuegen")).unchecked_into();
    insert_btn.set_disabled(true);
    let _ = actions.append_child(&cancel_btn);
    let _ = actions.append_child(&insert_btn);
    let _ = modal.append_child(&actions);

    let _ = overlay.append_child(&modal);
    {
        let overlay2 = overlay.clone();
        dom::on(&overlay, "click", move |e: Event| {
            if is_target(&e, &overlay2) {
                overlay2.remove();
            }
        });
    }
    let _ = dom::body().append_child(&overlay);

    let dlg = Rc::new(Dlg {
        overlay: overlay.clone(),
        drop_zone: drop_zone.clone(),
        file_path_display,
        sheet_sel: sheet_sel.clone(),
        range_input: range_input.clone(),
        preview_table: preview_table.clone(),
        preview_hint,
        md_preview,
        auto_check,
        insert_btn: insert_btn.clone(),
        st: RefCell::new(DlgState { loaded_file_path: file_path.clone(), ..Default::default() }),
    });

    // Ablageflaeche: Klick waehlt eine Datei (ABWEICHUNG: Dateidialog statt <input type=file>)
    {
        let dlg = dlg.clone();
        dom::on(&drop_zone, "click", move |_| {
            let dlg = dlg.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let opts = ipc::OpenOptions { filters: vec![ipc::DialogFilter::new("Excel", &["xlsx", "xls"])], ..Default::default() };
                if let Ok(paths) = ipc::open_dialog(opts).await {
                    if let Some(p) = paths.into_iter().next() {
                        let name = last_name(&p).to_string();
                        dlg.load_path(p.clone(), name, p, "Fehler: ").await;
                    }
                }
            });
        });
    }
    {
        let dz = drop_zone.clone();
        dom::on(&drop_zone, "dragover", move |e: Event| {
            e.prevent_default();
            dom::set_style(&dz, "border-color", "var(--accent,#0066cc)");
        });
    }
    {
        let dz = drop_zone.clone();
        dom::on(&drop_zone, "dragleave", move |_| dom::set_style(&dz, "border-color", "var(--border,#ccc)"));
    }
    {
        let dz = drop_zone.clone();
        let dlg = dlg.clone();
        dom::on(&drop_zone, "drop", move |e: Event| {
            e.prevent_default();
            dom::set_style(&dz, "border-color", "var(--border,#ccc)");
            let file = e.dyn_ref::<DragEvent>().and_then(|d| d.data_transfer()).and_then(|dt| dt.files()).and_then(|f| f.get(0));
            if let Some(f) = file {
                dlg.load_named(f.name());
            }
        });
    }

    {
        let dlg = dlg.clone();
        dom::on(&preview_table, "click", move |e: Event| {
            let t = e.target().map(JsValue::from).unwrap_or(JsValue::NULL);
            if let Some(td) = dom::closest(&t, "td") {
                dlg.on_cell_click(&td);
            }
        });
    }

    {
        let dlg = dlg.clone();
        dom::on(&sheet_sel, "change", move |_| {
            let Some(sheet) = dlg.current_sheet() else { return };
            dlg.st.borrow_mut().clicked_cells.clear();
            dlg.render_cell_table(Some(&sheet));
            dlg.range_input.set_value(&Dlg::default_range(Some(&sheet)));
            dlg.update_md_preview();
        });
    }

    {
        let dlg = dlg.clone();
        dom::on(&range_input, "input", move |_| {
            dlg.update_md_preview();
            dlg.highlight_range();
        });
    }

    {
        let dlg = dlg.clone();
        dom::on(&insert_btn, "click", move |_| {
            let dlg = dlg.clone();
            wasm_bindgen_futures::spawn_local(async move { insert_clicked(dlg).await });
        });
    }

    // Wenn Dateipfad bereits bekannt (via drag-drop)
    if let Some(path) = file_path.filter(|p| !p.is_empty()) {
        if ipc::is_tauri() {
            let dlg = dlg.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let name = last_name(&path).to_string();
                dlg.load_path(path.clone(), name, path, "Fehler beim Laden: ").await;
            });
        }
    }
}

async fn insert_clicked(dlg: Rc<Dlg>) {
    let range_str = dlg.range_input.value().trim().to_string();
    let parsed = parse_range_string(&range_str);
    let sheet_name = dlg.sheet_sel.value();
    let sheet = dlg.current_sheet();
    let (Some(parsed), Some(sheet)) = (parsed, sheet) else { return };

    let rows = slice_sheet_data(&sheet, &parsed);
    let md = generate_markdown_table(&rows);

    if let Err(e) = bus::execute("editor:insert-at-cursor", args![md.clone()]).await {
        dom::log_err(&format!("excel:import {}", dom::err_text(&e)));
        return;
    }

    let loaded = dlg.st.borrow().loaded_file_path.clone();
    if let (true, Some(loaded)) = (dlg.auto_check.checked(), loaded.filter(|p| !p.is_empty())) {
        if let Some(md_path) = get_current_md_path().await {
            let hash = hash_rows(&rows);
            let content_before = bus::execute("editor:get-content", args![]).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            let lines_before_insert = content_before.split('\n').count() as i64;

            let mut sidecar = read_sidecar(&md_path).await.unwrap_or_default();
            sidecar.excel_imports.push(ExcelImport {
                id: generate_uuid_js(),
                source: loaded,
                sheet: sheet_name,
                range: range_str,
                hash,
                auto_update: true,
                insert_line: lines_before_insert,
                insert_length: md.split('\n').count() as i64,
            });
            if let Err(e) = write_sidecar(&md_path, &sidecar).await {
                dom::log_err(&format!("excel:import {e}"));
                return;
            }
            show_update_button(&md_path);
        }
    }

    dlg.overlay.remove();
}

async fn get_current_md_path() -> Option<String> {
    let tab = bus::execute("tabs:get-active", args![]).await.ok()?;
    dom::get_str(&dom::get(&tab, "meta"), "path").filter(|p| !p.is_empty()).or_else(|| dom::get_str(&tab, "path")).filter(|p| !p.is_empty())
}

// ─── Auto-Update ──────────────────────────────────────────────────────────────

struct Changed {
    entry: ExcelImport,
    rows: Vec<Vec<String>>,
    new_hash: String,
}

async fn check_and_update_all(md_path: &str) {
    let Some(sidecar) = read_sidecar(md_path).await else { return };
    if sidecar.excel_imports.is_empty() {
        return;
    }
    let auto_imports: Vec<ExcelImport> = sidecar.excel_imports.iter().filter(|i| i.auto_update).cloned().collect();
    if auto_imports.is_empty() {
        return;
    }

    let mut changed = Vec::new();
    for entry in auto_imports {
        // Datei nicht mehr erreichbar: uebergehen
        let Ok(wb) = read_excel_file(&entry.source).await else { continue };
        let Some(sheet) = wb.sheet(&entry.sheet) else { continue };
        let Some(parsed) = parse_range_string(&entry.range) else { continue };
        let rows = slice_sheet_data(sheet, &parsed);
        let new_hash = hash_rows(&rows);
        if new_hash != entry.hash {
            changed.push(Changed { entry, rows, new_hash });
        }
    }

    if changed.is_empty() {
        show_message("Alle Excel-Quellen sind aktuell.", "info").await;
        return;
    }

    show_update_dialog(md_path.to_string(), changed, sidecar);
}

fn show_update_dialog(md_path: String, changed: Vec<Changed>, sidecar: Sidecar) {
    let overlay = dom::el("div", "modal-overlay", None);
    let modal = dom::el("div", "modal modal-medium", None);

    let title = dom::el("h3", "", Some("Excel-Quellen aktualisieren"));
    let _ = modal.append_child(&title);

    let intro = dom::el("p", "", Some(&format!("{} Quelle(n) haben sich geaendert:", changed.len())));
    dom::set_style(&intro, "font-size", "13px");
    let _ = modal.append_child(&intro);

    let mut checks: Vec<(HtmlInputElement, Changed)> = Vec::new();
    for ch in changed {
        let row = dom::div("");
        dom::set_attr(&row, "style", "display:flex;align-items:center;gap:8px;margin:6px 0;");
        let cb: HtmlInputElement = dom::document().create_element("input").unwrap().unchecked_into();
        cb.set_type("checkbox");
        cb.set_checked(true);
        cb.set_id(&format!("upd-{}", ch.entry.id));
        let lbl = dom::el(
            "label",
            "",
            Some(&format!("{} — {}!{}", last_name(&ch.entry.source), ch.entry.sheet, ch.entry.range)),
        );
        let _ = lbl.set_attribute("for", &format!("upd-{}", ch.entry.id));
        dom::set_style(&lbl, "font-size", "13px");
        let _ = row.append_child(&cb);
        let _ = row.append_child(&lbl);
        let _ = modal.append_child(&row);
        checks.push((cb, ch));
    }

    let actions = dom::el("div", "modal-actions", None);

    let skip_btn = dom::el("button", "", Some("Alle ueberspringen"));
    {
        let overlay = overlay.clone();
        dom::on(&skip_btn, "click", move |_| overlay.remove());
    }

    let update_btn = dom::el("button", "btn-primary", Some("Aktualisieren"));
    {
        let overlay = overlay.clone();
        let sidecar = Rc::new(RefCell::new(sidecar));
        let checks = Rc::new(checks);
        dom::on(&update_btn, "click", move |_| {
            overlay.remove();
            let (sidecar, checks, md_path) = (sidecar.clone(), checks.clone(), md_path.clone());
            wasm_bindgen_futures::spawn_local(async move {
                for (cb, ch) in checks.iter() {
                    if !cb.checked() {
                        continue;
                    }
                    apply_update(&ch.entry, &ch.rows, &ch.new_hash, &mut sidecar.borrow_mut()).await;
                }
                let data = sidecar.borrow().clone();
                if let Err(e) = write_sidecar(&md_path, &data).await {
                    dom::log_err(&format!("excel:check-updates {e}"));
                }
            });
        });
    }

    let _ = actions.append_child(&skip_btn);
    let _ = actions.append_child(&update_btn);
    let _ = modal.append_child(&actions);

    let _ = overlay.append_child(&modal);
    {
        let overlay2 = overlay.clone();
        dom::on(&overlay, "click", move |e: Event| {
            if is_target(&e, &overlay2) {
                overlay2.remove();
            }
        });
    }
    let _ = dom::body().append_child(&overlay);
}

async fn apply_update(entry: &ExcelImport, new_rows: &[Vec<String>], new_hash: &str, sidecar: &mut Sidecar) {
    let content = bus::execute("editor:get-content", args![]).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
    let (updated, new_len) = apply_update_text(&content, entry.insert_line, entry.insert_length, new_rows);
    let _ = bus::execute("editor:set-content", args![updated]).await;

    if let Some(i) = sidecar.excel_imports.iter_mut().find(|i| i.id == entry.id) {
        i.hash = new_hash.to_string();
        i.insert_length = new_len;
    }
}
