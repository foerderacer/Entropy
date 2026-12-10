# Abweichungen von der JavaScript-Fassung (Entropy Lite 1.0.4)

Grundsatz: Texte, CSS-Klassen, Befehlsnamen, Einstellungs-Schlüssel und Dateiformate sind 1:1
übernommen. Jede bewusste Abweichung steht im Code mit dem Kommentar `ABWEICHUNG`
(`grep -rn ABWEICHUNG crates src-tauri`). Hier die für Nutzer spürbaren Punkte.

## Architektur
- Oberfläche: Rust/WebAssembly (`crates/ui`, web-sys) statt JavaScript. JavaScript bleibt nur
  für CodeMirror 6, KaTeX, highlight.js, Mermaid und pdf.js – vorgebündelt in
  `crates/ui/vendor/`, zum Bauen ist kein Node nötig (Quelle: `vendor-src/`).
- Markdown-Renderer (markdown-it 14 + Fußnoten + Linkify), Formel-Engine, Tabellenmodell und
  alle Logik-Module sind reines Rust (`crates/core`), testbar ohne Browser.
- Tabellen (xlsx/xls/ods/csv) werden im Rust-Backend gelesen/geschrieben
  (Befehle `sheet_load`, `sheet_save`, `excel_read`) statt mit ExcelJS/SheetJS im Browser.
- Gleiche App-Kennung, gleicher Updater-Schlüssel und -Endpunkt wie das Original:
  Updates über GitHub-Releases funktionieren weiter.

## Tabellen
- **xlsx speichern** schreibt die Datei neu (rust_xlsxwriter) und übernimmt danach aus der
  geladenen Datei, was das Tabellenmodell nicht kennt: **Diagramme, Bilder, Kommentare**
  (auch mit Antworten), bedingte Formatierung, Gültigkeitsregeln, Links und das Farbschema
  (ab 1.0.5, `crates/core/src/sheet_io/xlsx_merge.rs`). Das Original schrieb in das geladene
  ExcelJS-Buch zurück. Nicht übernommen: Tabellen-Objekte („Als Tabelle formatieren“),
  Pivot-Tabellen, Makros, Druckbereiche, definierte Namen. Diagramme und Bilder bleiben an
  ihrer Zelle; nach Einfügen oder Löschen von Zeilen/Spalten verrutschen sie.
- Designfarben (Theme-Farben) bleiben Verweise auf das Farbschema, solange die Farbe nicht
  geändert wird (ab 1.0.5; vorher feste RGB-Farben).
- xls/ods laden: Spaltenbreiten, Zeilenhöhen und Zahlenformate werden direkt aus der Datei
  gelesen (ab 1.0.5, `sheet_io/layout.rs`), bei .ods auch verbundene Zellen; .ods-Datumswerte
  kommen als Zahl mit Datumsformat. SheetJS las aus .ods keine Breiten/Höhen und aus .xls zu
  breite Spalten; Breiten gelten jetzt für alle Formate gleich (7 px je Zeichen), auch beim
  Schreiben von .xls.
- Excel-Assistent: Fehlerwerte kommen als Text (z. B. `#DIV/0!`) statt als SheetJS-Fehlercode.
- Formelergebnisse für die gespeicherte Datei berechnet das Backend selbst.

## Formeln
- Alle Funktionen des Originals sind vorhanden (ab 1.0.5 auch Technik-, Datenbank- und
  Wertpapierfunktionen) und gegen die Werte des Original-formulajs geprüft
  (363 + 607 Vergleichsformeln, Toleranz 1e-9), siehe `docs/formula-functions.md`.
- Datumsfunktionen rechnen ohne Zeitzone (wie Excel). Das Original rechnete in Ortszeit und
  lieferte dabei Fehler (Berlin: `DATEVALUE("2020-01-15")` = 43845,0417 statt 43845,
  `HOUR` am Tag der Zeitumstellung um eine Stunde daneben). JETZT/HEUTE liefern die Ortszeit
  des Rechners (ab 1.0.5; in der Oberfläche vorher ohne Ergebnis).
- Text-zu-Datum ist ein vereinfachter Nachbau des Browser-Datumsparsers.
- XIRR bricht nach 100 000 Schritten ab (Original: ohne Grenze).
- RAND nutzt einen eigenen Zufallsgenerator.

## Oberfläche
- Sortierung „wie localeCompare (de)“ ist eine Annäherung an ICU (Dateilisten, Tabellen-Sortierung).
- Menüeinträge von Plugins sind reine Befehlseinträge (keine JS-Callbacks), siehe `docs/plugins.md`.
- `tabs:get-active` liefert eine Momentaufnahme des Reiters statt des lebenden JS-Objekts.
- KaTeX-Fehlerdarstellung: Fehler werden wie im Original mit `throwOnError: false` von KaTeX
  selbst rot dargestellt; der zusätzliche Fallback-Pfad des Originals ist nicht erreichbar.
- PDF-Export: KaTeX-/highlight.js-CSS wird zur Laufzeit geladen statt per `?inline`-Import.
- Excel-Assistent: Ablagefläche öffnet den Dateidialog statt `<input type=file>`.
- Dateizugriff und -beobachtung: eigene Backend-Befehle (`fs_*`, Crate notify 8) statt `tauri-plugin-fs` mit JS-API.

## Plugins
- Plugins sind Rust-Crates (`entropy-plugins`), die beim Bauen eingebunden werden
  (`ENTROPY_PLUGINS=<pfad> scripts/build.sh`), statt JS-Dateien. Siehe `docs/plugins.md`.

## Korrigierte Fehler des Originals
- **Strg+Umschalt+Buchstabe** (N, E, P, M, T) griff nie: Das Original vergleicht `e.key`
  exakt, mit Umschalt liefert der Browser aber Großbuchstaben. Buchstaben werden jetzt ohne
  Groß-/Kleinschreibung verglichen (`crates/ui/src/modules/shortcuts.rs`).

## Bewusst übernommene Fehler des Originals
- ISERROR/ISNA liefern bei Zellbezügen auf Fehlerzellen `false` (wie im Original).
- Versteckte Zeilen werden in xlsx geschrieben, beim Laden aber nicht übernommen (wie im Original).
- Nach dem Speichern als .xls sind keine Formeln mehr enthalten, nur Werte (wie der SheetJS-Schreiber).
