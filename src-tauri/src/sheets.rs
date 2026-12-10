//! Vorbild: src/modules/viewers/sheet-io.js (loadWorkbook/saveWorkbook) und src/modules/excel-wizard.js (XLSX.read)
//!
//! ABWEICHUNG: Im Original liest und schreibt die Oberflaeche die Dateien selbst (ExcelJS/SheetJS im
//! Browser). Hier erledigt das Backend Dateizugriff und Umwandlung mit `entropy_core::sheet_io`.
//! Die Formelergebnisse fuer das Speichern (JS: `computeValue` des Editors) berechnet das Backend
//! selbst mit der Formel-Engine (`WorkbookCalc`), weil die Oberflaeche sie nicht mitschickt.
use entropy_core::sheet_io::{load_workbook, read_excel, save_workbook_with_original, ExcelWorkbook, WorkbookCalc};
use entropy_core::sheet_model::Workbook;

/// `loadWorkbook(path, bytes)`: Datei lesen und als Arbeitsmappe liefern.
#[tauri::command]
pub async fn sheet_load(path: String) -> Result<Workbook, String> {
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut wb = load_workbook(&path, &bytes)?;
    if let Some(src) = wb.source.as_mut() {
        src.origin = Some(path);
    }
    Ok(wb)
}

/// `saveWorkbook(wb, computeValue)` und Schreiben der Datei (Format nach `workbook.source.type`).
#[tauri::command]
pub async fn sheet_save(path: String, workbook: Workbook) -> Result<(), String> {
    // Zusatz ab 1.0.5: Originaldatei (geladene Datei, sonst das Ziel), damit Diagramme, Bilder,
    // Kommentare usw. erhalten bleiben (entropy_core::sheet_io::save_workbook_with_original)
    let is_xlsx = workbook.source.as_ref().map(|s| s.kind == "xlsx").unwrap_or(false);
    let original = if is_xlsx {
        workbook.source.as_ref().and_then(|s| s.origin.clone()).and_then(|o| std::fs::read(o).ok()).or_else(|| std::fs::read(&path).ok())
    } else {
        None
    };
    let bytes = {
        let calc = WorkbookCalc::new(&workbook);
        save_workbook_with_original(&workbook, &|s, r, c| calc.value(s, r, c), original.as_deref())?
    };
    std::fs::write(&path, bytes).map_err(|e| e.to_string())
}

/// Excel-Import-Assistent: `{ sheets: [{ name, cells: [[wert|null, ...], ...] }] }`.
#[tauri::command]
pub async fn excel_read(path: String) -> Result<ExcelWorkbook, String> {
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    read_excel(&path, &bytes)
}
