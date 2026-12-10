//! entropy-core: reine Logik von Entropy, ohne DOM und ohne Dateisystem.
//! Entspricht `src/logic/*` der JavaScript-Fassung 1.0.4 (plus reine Teile
//! einzelner Module). Jede Datei nennt ihr Vorbild.

pub mod stats;
pub mod checkbox;
pub mod headings;
pub mod doc_hierarchy;
pub mod file_types;
pub mod notebook_model;
pub mod menus;
pub mod external_change;
pub mod scroll_anchors;
pub mod zoom_model;
pub mod zoom_store;
pub mod tab_model;
pub mod bar_fit;
pub mod image_paths;
pub mod session_model;
pub mod dock_model;
pub mod draft_store;
pub mod sheet_style;
pub mod clock;
pub mod formula;
pub mod sheet_model;
pub mod markdown;
#[cfg(feature = "io")]
pub mod sheet_io;
// Weitere Module bitte nur HIER UNTEN anhaengen (je eine Zeile):
pub mod context_menu;
pub mod updater_logic;
pub mod icon_toolbar_model;
pub mod splitter_model;
pub mod status_bar_model;
pub mod toc_model;
pub mod wizard_text;
pub mod insert_helpers;
pub mod table_wizard;
pub mod flowchart_wizard;
pub mod gantt_wizard;
pub mod footnote_tool;
pub mod formula_editor;
pub mod formula_library;
pub mod outline_numbering;
pub mod notebooks;
pub mod new_file;
pub mod drag_drop;
pub mod excel_wizard;
pub mod export_html;
pub mod export_pdf;
pub mod shell_logic;
pub mod sheet_editor_logic;
pub mod zoom_panel;
