# Entropy.md

> **Typ:** baustein · **Zuordnung:** 03_Entropy / 02_tool · **Stand:** 2026-12-03 · **Autoren:** Lucas Hummel
>
> Technische Dokumentation von Entropy Lite (Entropy Core).
> Beschreibt Aufbau, Verzeichnisstruktur, Bauen, Starten und Benutzen.
> Kurzueberblick fuer Nutzer: `README.md`, Installation: `docs/kurzanleitung.md`.

## Index

**Lesemodus:** ganz


| Kapitelnummer | Kapiteltitel                          |
| ------------- | ------------------------------------- |
| 1             | [Beschreibung](#1-beschreibung)       |
| 2             | [Inhalte](#2-inhalte)                 |
| 2.1           | [Verzeichnisstruktur](#21-verzeichnisstruktur) |
| 2.2           | [Bauen und Starten](#22-bauen-und-starten) |
| 2.3           | [Benutzen](#23-benutzen)              |
| 3             | [Historie](#3-historie)               |
| 4             | [Learnings](#4-learnings)             |
| 5             | [Offene Projekte](#5-offene-projekte) |
| 6             | [Zeitplan](#6-zeitplan)               |
| 7             | [Aufgaben](#7-aufgaben)               |
| 8             | [Literatur](#8-literatur)             |
| 9             | [Headspace](#9-headspace)             |

### 1 Beschreibung

Entropy ist eine Tauri-2-Anwendung mit einem Rust-Backend und einem Web-Frontend. Der Editor basiert auf CodeMirror 6, die Markdown-Vorschau auf markdown-it.

Die Anwendung zeigt eine geteilte Ansicht: Texteditor links, gerenderte Vorschau rechts. Ein asynchroner Befehls-Bus verbindet Module mit der Werkzeugleiste.

### 2 Inhalte

#### 2.1 Verzeichnisstruktur

```
02_tool/
  README.md               — Ueberblick fuer GitHub
  LICENSE                 — GNU AGPL-3.0
  docs/                   — kurzanleitung.md (Installation, erster Start), release-notes.md (Text des Release-Entwurfs)
  .github/workflows/release.yml — Bau fuer Linux/Windows/macOS bei Tag vX.Y.Z, Entwurf, latest.json
  plugins.config.js       — Einbindung von Erweiterungen (ENTROPY_PLUGINS), virtuelles Modul entropy:plugins, Alias @core
  index.html              — Einstiegspunkt: Menue, Reiterleiste, #main-area mit #doc-column (Markdown-Leiste + Workspace); Seitenpanele sitzen neben #doc-column
  package.json            — Abhaengigkeiten und Skripte
  vite.config.js          — Vite-Konfiguration
  vitest.config.js        — Test-Konfiguration
  src/
    main.js               — Initialisierung, alle Module verdrahten, Erweiterungen ueber entropy:plugins starten
    edition.js            — Fassung (IS_INTERN, UPDATER_ACTIVE) aus __ENTROPY_INTERN__
    plugins-none.js       — leere Erweiterung (Entropy Lite ohne Erweiterungen)
    command-bus.js         — Asynchroner Befehls-Bus (Kern)
    logic/
      checkbox.js          — Checkbox-Umschaltlogik (rein, testbar)
      headings.js          — Ueberschriften-Extraktion
      doc-hierarchy.js     — Eltern/Kinder-Link-Erkennung
      file-types.js        — Dateiendung → Ansicht (Editor, PDF, Tabelle, extern), Pfadhilfen, Ausblendregeln
      notebook-model.js    — Notebook-Datenmodell (entries: Datei/Ordner), Umwandlung alter files[]
      formula.js           — Formel-Engine: Tokenizer, Parser, Auswertung, Bezuege verschieben/anpassen
      sheet-model.js       — Tabellen-Datenmodell: Adressen, Eingabe/Anzeige, Zeilen/Spalten, Sortieren, Filter, Verbinden
      menus.js             — Menueaufteilung: GLOBAL_MENUS (oben), MD_MENUS (Markdown-Kopfzeile), isMdOnlyCommand
      sheet-style.js       — Zellstile: Farbschema-Farben und Toenung, Rahmen pro Seite, Schrift, Ersatzschriften
    modules/
      editor.js            — CodeMirror-6-Integration, Wrap/Prefix-Befehle, move-line-Befehle (Alt+Shift+Pfeil)
      renderer.js          — markdown-it + KaTeX + highlight.js + Fussnoten + Mermaid
      sync-scroll.js       — Synchrones Scrollen Editor -> Vorschau
      toolbar.js           — Oberes Menue (nur allgemeine Funktionen aus logic/menus.js) + Menue "Plugins" (registerExtraGroup, flach oder Untermenues) + globale Tastenkuerzel; Markdown-Kuerzel nur bei Markdown-Tab
      md-header.js         — Markdown-Kopfzeile: Dateiname, Menues aus logic/menus.js (MD_MENUS), Oeffnen mit; view:cycle-split
      settings.js          — localStorage-Einstellungen (inkl. templateFolder, tocSide, editorZoom, formulaLibrary)
      theme.js             — Themen pro Bereich: Header (Wurzel), Notebook, Editor, Vorschau (.theme-area)
      shortcuts.js         — Globale Tastenkuerzel (von toolbar.js genutzt, Erweiterungen pruefen dagegen)
      zoom.js              — Drei-Ebenen-Zoom: global, Panel (Strg+Shift+Plus/Minus), Einstellungen
      toc.js               — Inhaltsverzeichnis als Seitenpanel (links/rechts, tocSide-Setting)
      tabs.js              — Reiter mit Dateiverlauf; Viewer-Tabs (meta.viewer) schalten auf viewer.js um; Reiterleiste = #tab-bar-actions (Notebook-Knopf) + .tab-list
      file-open.js         — Gemeinsamer Einstieg files:open (Editor, Viewer, Standardprogramm) + Menue "Oeffnen mit ..."
      viewer.js            — Viewer-Tabs fuer PDF und Tabellen: Leiste, Neu laden, Datei beobachten, Speichern nach Variante A
      popup-menu.js        — Kleines Popup-Menue (Viewer, Tabellen-Editor, Notebook-Baum)
      viewers/
        pdf-viewer.js        — PDF-Reader (pdf.js): Lazy-Rendering, Zoom, Seitensprung, Textebene, Suche
        sheet-editor.js      — Tabellen-Editor: Raster, Bearbeitungsleiste, Formatierung, Blaetter, Sortieren, Filter, Suchen
        sheet-io.js          — Laden/Speichern: xlsx (ExcelJS), xls/ods (SheetJS), csv (eigener Parser)
      doc-hierarchy.js     — Dokument-Hierarchie-Navigation
      insert-helpers.js    — Schreibhilfen + Link-Wizard (#link-wizard) + Bild-Wizard (#image-wizard) + H1-H6 + format:list + Clipboard-Paste (Bild per Strg+V → Bild-Wizard) (NICHT durch Nutzer geprueft — Wizards)
      auto-save.js         — Automatisches Speichern; ohne Speicherort kein Schreiben, "ungespeichert" erst nach Erfolg zurueckgesetzt
      export-html.js       — HTML-Ausgabe
      export-pdf.js        — PDF-Export und Drucken
      updater.js           — Selbstaktualisierung: beim Start leise pruefen, Auto-Update an = still installieren, aus = nachfragen; Menue "Updates pruefen"
      splitter.js          — Verschiebbarer Divider Editor/Preview (15-85%)
      settings-window.js   — Einstellungs-Dialog (inkl. Vorlagen-Ordner, Tutorial, TOC-Seite, Panel-Zoom)
      icon-toolbar.js      — Markdown-Leiste (10 Knoepfe), nur bei Markdown sichtbar (viewer.js setzt viewer-hidden)
      formula-editor.js    — Formel-Editor: 6 Symbol-Kategorien + "Formeln"-Tab (7 Fachgebiete, je 5 Formeln) + Bibliothek-Buttons (NICHT durch Nutzer geprueft — neue Tabs)
      table-wizard.js      — Tabellen-Wizard mit 10x10-Grid
      flowchart-wizard.js  — Flowchart-Wizard mit Mermaid-Vorschau
      gantt-wizard.js      — Gantt-Wizard mit Mermaid-Vorschau
      footnote-tool.js     — Fussnoten einfuegen und verwalten
      notebooks.js         — Notebooks-Seitenpanel: Dateien und Ordner, Ordner als Baum, Live-Abgleich ueber fs.watch; Seite (notebookSide), ziehbare Breite (notebooksWidth), Zustand (notebooksVisible), Ordner-Knopf in der Reiterleiste
      status-bar.js        — Untere Statusleiste: Zoom/Theme/Split/TOC/Outline-Buttons + Statistik (NICHT durch Nutzer geprueft)
      new-file.js          — Neue Datei (file:new), Neue aus Vorlage mit Template-Picker, Speichern unter (file:save-as, Ordner aus notebookLastFolder)
      drag-drop.js         — Drag & Drop auf Editor/Vorschau: Bild → Bild-Wizard, .md → neuer Tab, Excel → Event, URL → Link-Wizard (NICHT durch Nutzer geprueft)
      outline-numbering.js — Automatische Nummerierung: 4 Schemata, Enter/Tab/Backspace, Schema-Dropdown in Icon-Toolbar (NICHT durch Nutzer geprueft)
      formula-library.js   — Formel-Bibliothek: Speichern/Suchen/Bearbeiten/Export/Import via localStorage (NICHT durch Nutzer geprueft)
      excel-wizard.js      — Excel-zu-Markdown-Wizard + Auto-Update + Sidecar (.{name}.entropy.json); belegter Bereich statt !ref, Vorschau-/Import-Grenzen
      context-menu.js      — Rechtsklick-Kontextmenue: Basis-Aktionen + kontextsensitiv (Checkbox/Link/Code/Tabelle) (B 2026-09-22)
    styles/
      main.css             — Alle Stile inkl. Wizards, Dialoge, Icon-Leiste, Panels
  test/                    — Tests (vitest)
  src-tauri/               — Rust-Backend fuer Tauri 2
    capabilities/          — Tauri-2-Berechtigungen (inkl. fs:read-all/write-all, watch)
    icons/                 — App-Icons (PNG, ICO, ICNS), Logo ΔS
    src/
      main.rs              — Einstiegspunkt, Plugins (dialog, fs mit watch, persisted-scope, updater)
      open_with.rs         — Befehle open_default, list_open_with_apps, open_with_app, open_with_dialog
      display_backend.rs   — AppImage unter Linux: Wayland statt X11, Wahl pro Version, Kompatibilitaetsmodus
```

#### 2.2 Bauen und Starten

Voraussetzungen:
- Node.js (>= 20)
- Rust (>= 1.70, nur fuer Tauri-Build)
- Linux-Systempakete (nur fuer Tauri): `build-essential pkg-config libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev`

##### Erster Start

```bash
cd 02_tool
npm install
npm test          # alle Tests laufen lassen (Stand: 758)
```

##### Stufe 1 — Browser (empfohlen fuer Entwicklung und Debugging)

```bash
npm run dev       # Vite startet auf http://localhost:1421
```

In Claude Code: Server-Eintrag `entropy-dev` aus `.claude/launch.json` starten — die Browser-Pane oeffnet sich automatisch auf Port 1421.

**Vite HMR ist aktiv:** Jede gespeicherte Datei wird sofort im Browser aktualisiert, kein Neustart noetig. Alle Aenderungen an `src/`, `index.html` und `styles/` sind sofort sichtbar.

Zum Debuggen: Browser-DevTools (F12) zeigen Konsole, Netzwerk und Quelltext mit Source-Maps.

Was im Browser *nicht* geht:
- Datei von Disk oeffnen (faellt auf `<input type="file">` zurueck)
- Update-Pruefung (zeigt Hinweis-Dialog)
- Ordner im Notebook, Live-Abgleich, Speichern von Tabellen, "Oeffnen mit ..." (nur Desktop-App)

##### Stufe 2 — Tauri Dev (nur wenn Dateisystem-Features getestet werden)

```bash
npm run tauri dev
```

Startet Vite + nativen Tauri-Prozess. Fenster oeffnet sich als Desktop-Anwendung. Alle Tauri-APIs verfuegbar (Datei-Dialoge, Autosave auf Disk). Startet in ~30 Sekunden, kein Neucompile wenn nur Frontend-Dateien geaendert.

##### Stufe 3 — Release-Build (lokal, nur Linux-AppImage)

```bash
TAURI_SIGNING_PRIVATE_KEY="$(cat <pfad>/entropy-signing)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  npm run tauri build -- --bundles appimage
```

Ergebnis unter `src-tauri/target/release/bundle/appimage/`: `Entropy Lite_<version>_amd64.AppImage` plus `.sig` (Signatur fuer das Update). Programmname `entropy-lite`, Kennung `de.foerderacer.entropylite`.

##### Stufe 4 — Veroeffentlichen ueber GitHub

1. Versionsnummer in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` setzen.
2. Markierung `vX.Y.Z` hochladen (`git tag vX.Y.Z && git push origin vX.Y.Z`).
3. `.github/workflows/release.yml` baut Linux (AppImage), Windows (NSIS, Benutzer-Installation) und macOS (universal, ad-hoc signiert), legt einen **Entwurf** an und erzeugt `latest.json` aus den Signaturen.
4. Entwurf von Hand veroeffentlichen. Erst dann sehen installierte Programme das Update unter `https://github.com/foerderacer/Entropy/releases/latest/download/latest.json`.

Geheimnisse im GitHub-Projekt: `TAURI_SIGNING_PRIVATE_KEY` (Inhalt der privaten Schluesseldatei), `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (darf leer sein).

##### Erweiterungen

Mit `ENTROPY_PLUGINS=<Ordner>` bindet `plugins.config.js` `<Ordner>/index.js` ein (Export `initPlugins`) und laesst dessen Tests mitlaufen. Erweiterungen erreichen den Kern ueber `@core/...` und docken an `registerExtraGroup` (Menue), `registerSettingsExtension` (Einstellungsfenster) und `registerDefaults` (Standardwerte) an. Ein Bau mit Erweiterungen gilt als interne Fassung: Update-Funktion aus.

#### 2.3 Benutzen

Stufe 0 bietet:
- Geteilte Ansicht: Text links, Vorschau rechts
- Synchrones Scrollen
- Kontrollkaestchen in der Vorschau anklickbar
- Werkzeugleiste: Ansichtsmodus (Geteilt / Nur Text / Nur Vorschau), Aufteilung (50/50 / 34/66 / 66/34), Datei oeffnen

### 3 Historie

- **2026-12-03 · v1.0.4:** Datei-Bereiche mit Andock-System (`area-registry.js`, `areas.js`, `dock.js`, `logic/dock-model.js`), Reiter (`tabs.js`, `logic/tab-model.js`), Datei-Abgleich und Entwuerfe (`file-sync.js`, `drafts.js`, `logic/draft-store.js`, `logic/external-change.js`), letzter Stand (`logic/session-model.js`, Einstellung `dockLayout` Version 2), Zoom pro Reiter (`zoom.js`, `logic/zoom-store.js`, Einstellung `fileZoom`), Content (`toc.js`, links oder rechts), Beenden-Abfrage (`exit-guard.js`, Rechte `core:window:allow-destroy`/`allow-close`), Kopfzeile mit hoechstens zwei Zeilen (`bar-overflow.js`, `logic/bar-fit.js`), Drucken im selben Fenster (`export-pdf.js`, `#print-root`). Dateien von aussen ueber `getCurrentWebview().onDragDropEvent`. Der Abschnitt Verzeichnisstruktur oben beschreibt noch den Stand 1.0.3 und ist nicht nachgezogen. 522 Tests.
- **2026-12-03 · v1.0.3:** Neu `display_backend.rs` (vor GTK-Start in `main.rs`: unter Wayland `GDK_BACKEND=x11` des AppImage-Hooks aufheben; Zustand `testing`/`wayland`/`x11` pro Version in `display-backend.json`, Oberflaeche meldet `display_backend_ready`, Notschalter `display_backend_set_compat`). Menue "Plugins": `buildPluginItems` in `logic/menus.js`, Einstellung `pluginMenuStyle` (`flat`/`submenu`), `toolbar:refresh`. Themen: `headerTheme`, `notebookTheme`, `editorTheme`, `previewTheme` (Standard hell/hell/dunkel/dunkel), Befehl `theme:open-settings` ersetzt `theme:cycle`, globale Einstellung `theme` entfaellt. `file-tree.js` und Strg+J entfernt. Speichern: `file:save` ohne Pfad ruft `file:save-as`; `viewer:save-as` fuer Tabellen und PDF; `auto-save:mark-clean`; Notebook merkt `notebookLastFolder`. Neuer Test `plugin-menu.test.js`, 417 Tests.
- **2026-10-31 · v0.2.0:** Version 0.2.0 in `package.json`, `tauri.conf.json`, `Cargo.toml`. `main.rs` erzeugt das Hauptfenster selbst (`"create": false` in `tauri.conf.json`) mit dem Titel "Entropy — Anton — <version>" aus `package_info()`, Dev-Build mit "(dev)". Ein spaeteres `set_title` erreichte unter Wayland die Titelleiste nicht. Bundle- und Installationspfade oben auf `<version>` umgestellt.
- **2026-10-31:** `zoom.js` (Panes rechnen globalen Zoom mal Panel-Zoom), `editor.js` (Schrift relativ), `renderer.js` (Ueberschriften-IDs, Anker-Klick). 758 Tests.
- **2026-10-31:** Menuezeile: Hoehe 32 px, `.toolbar-trigger` mit `appearance: none`, fester Hoehe und `line-height: 1`; gleiche Absicherung fuer `.sheet-btn`, `.icon-tool-btn`, `.tab-bar-btn`. Behebt zu grossen Abstand oben in der Desktop-App. Durch Nutzer bestaetigt.
- **2026-10-31:** Menueaufteilung und Excel-Import-Fix, durch Nutzer bestaetigt. Neu: logic/menus.js, modules/md-header.js; toolbar.js nutzt GLOBAL_MENUS und sperrt Markdown-Kuerzel ueber isMdOnlyCommand; viewer.js blendet md-header und icon-toolbar aus; auto-save meldet `entropy:md-dirty`; Speichern unter nutzt tabs:rename. excel-wizard: usedRange statt `!ref` (Blatt mit `A1:T1048576` erzeugte rund 21 Mio. Vorschauzellen), Vorschau 200x50, Import max. 50.000 Zellen, `readFile` statt `readBinaryFile` (Tauri 2), Pfad der aktiven Datei aus `tab.meta.path`. 8 neue Tests (534 gesamt).
- **2026-10-31:** Folgerunde, durch Nutzer bestaetigt. Neues Modul logic/sheet-style.js; sheet-io liest/schreibt Schrift, Rahmen pro Seite, Farbschema-Farben, vertikale Ausrichtung, Umbruch, Zoom, Standard-Zeilenhoehe/-Spaltenbreite; sheet-editor mit Schrift-/Groessenauswahl, Rahmen-Menue, Ausrichtungs-Menue, Zoom, Papier-Look. Formel-Engine: `TRUE()`/`FALSE()`, `VLOOKUP`/`HLOOKUP`/`MATCH` mit leerem Suchwert → `#N/A`, `""+Zahl` → `#VALUE!`, `IFERROR`/`IFNA` pro Zelle ueber Bereiche, Fehler in Bereichen werden an Funktionen weitergereicht. Notebook-Panel links mit Ziehgriff, Ordner-Knopf in der Reiterleiste, Markdown-Leiste unter die Reiter in #doc-column. 12 neue Tests (526 gesamt). Der Notebook-Ausbau davor ist damit ebenfalls bestaetigt.
- **2026-10-31:** Benutzer-Installation unter Ubuntu aktualisiert (neuer Build, Logo ΔS, Starter mit PDF/Tabellen-Typen, Standard fuer `.md`). Installationsschritte in 2.2 ergaenzt.
- **2026-10-31:** Notebook-Ausbau. Neue Module file-open, viewer, popup-menu, viewers/ (pdf-viewer, sheet-editor, sheet-io), logic/ (file-types, notebook-model, formula, sheet-model), Rust open_with.rs. Neue Abhaengigkeiten: pdfjs-dist 4.10.38, exceljs 4.4.0, xlsx 0.20.3 (SheetJS-CDN), @formulajs/formulajs 4.6.1, tauri-plugin-persisted-scope, tauri-plugin-opener, fs-Feature watch. `@tauri-apps/api` auf ~2.11.1 festgelegt. 26 neue Tests (514 gesamt), 3 Rust-Tests. Build erfolgreich. NICHT durch Nutzer geprueft.
- **2026-09-22:** Feature-Erweiterung Runde 3. Zeilen verschieben (Alt+Shift+Pfeil), Clipboard-Paste Bild (Strg+V → Bild-Wizard), Kontextmenue (Rechtsklick). 15 neue Tests (299 gesamt, 31 Dateien). Browser-Abnahme abgeschlossen.
- **2026-09-21:** Pruefversuch im echten Tauri-Fenster blockiert: kein zugreifbares Desktop-Fenster und kein laufender `entropy`-Prozess in der Ausfuehrungsumgebung.
- **2026-09-21:** Feature-Erweiterung R2 S3. excel-wizard (Import-Wizard, Auto-Update, Sidecar), main.js verdrahtet. 31 neue Tests (284 gesamt), Build erfolgreich. NICHT durch Nutzer geprueft.
- **2026-09-21:** Feature-Erweiterung R2 S2. insert-helpers Wizard, drag-drop, outline-numbering, formula-editor Standard-Formeln, formula-library. 75 neue Tests (253 gesamt), Build erfolgreich. NICHT durch Nutzer geprueft.
- **2026-09-21:** Feature-Erweiterung R2 S1. status-bar, new-file, zoom-3-Ebenen, toolbar-Refactor (Format-Menue), toc seitlich, icon-toolbar vereinfacht, settings-window erweitert. 39 neue Tests (178 gesamt), Build erfolgreich. NICHT durch Nutzer geprueft.
- **2026-09-21:** Feature-Erweiterung. 9 neue Module implementiert, 51 neue Tests (139 gesamt), Build erfolgreich. Noch nicht manuell geprueft — siehe "Offene Pruefungen".
- **2026-09-21:** Stufe 3 abgeschlossen. Bundle-Konfiguration, Icon-Set, tauri-plugin-updater, 88 Tests. Installer: deb 7,2 MB, rpm, AppImage.
- **2026-09-21:** Debugging-Workflow dokumentiert: Browser-Dev-Server (Port 1421) als bevorzugte Umgebung, HMR aktiv, launch.json korrigiert.
- **2026-09-21:** Stufe 2 abgeschlossen. PDF-Export, Drucken, 85 Tests.
- **2026-09-21:** Stufe 1 abgeschlossen. KaTeX, Mermaid, Fussnoten, highlight.js, HTML-Export, Dropdown-Werkzeugleiste, Tastenkuerzel, 72 Tests.
- **2026-09-21:** Stufe 0 funktional abgeschlossen. 42 Tests gruen.
- **2026-09-21:** Baustein-Dokumentation angelegt.

### 4 Learnings

- Unter Wayland baut tao eine eigene GTK-Titelleiste (`WlHeader`) und uebernimmt nur den Titel beim Erzeugen des Fensters. `window.set_title()` danach aendert die sichtbare Leiste nicht (unter X11 schon). Dynamische Titel deshalb beim Erzeugen setzen.
- Checkbox-Rendering ueber HTML-Regex-Nachbearbeitung scheitert bei verschachtelten Listen. Stattdessen markdown-it Core-Ruler-Plugin verwenden.
- Vite analysiert dynamische Imports statisch. Tauri-Plugins muessen als npm-Abhaengigkeit installiert sein, selbst wenn sie nur zur Laufzeit geladen werden.
- `window.__TAURI_INTERNALS__` als Laufzeitpruefung, ob die Anwendung in Tauri oder im Browser laeuft.
- Der Sync von `02_HIVE_Sync` entfernt Ausfuehrungsrechte in `src-tauri/target`. Cargo bricht dann mit "Permission denied (os error 13)" bei Build-Skripten ab. Abhilfe: `find target -type f -name 'build[-_]script[-_]build*' ! -name '*.d' -exec chmod u+x {} +`.
- `tauri build` bricht ab, wenn `@tauri-apps/api` (npm) und das Rust-Crate `tauri` in Major/Minor abweichen. npm-Version deshalb mit `~` festlegen, nicht mit `^`.
- Der Ordner-Dialog mit `recursive: true` erweitert den fs-Scope zur Laufzeit; `tauri-plugin-persisted-scope` haelt diese Freigaben ueber Neustarts. So sind beliebige vom Nutzer gewaehlte Ordner nutzbar, ohne das ganze Dateisystem freizugeben.
- pdf.js: Der Scroll-Container braucht `position: relative`, sonst beziehen sich `offsetTop`-Werte der Seiten auf einen aeusseren Container und der Seitensprung landet daneben.
- WebKitGTK (Tauri unter Linux) gibt Buttons eigene Abstaende und Zeilenhoehen, die im Browser-Pane (Chromium) nicht auftreten. Leisten-Knoepfe deshalb mit `appearance: none`, fester Hoehe, `line-height` und `font-family: inherit` gestalten und Layout-Fragen in der Desktop-App gegenpruefen.
- `!ref` eines Blatts ist kein verlaesslicher Inhaltsbereich: LibreOffice schreibt z. B. `A1:T1048576`, wenn Formate bis ganz nach unten reichen. Vor dem Aufbau von Vorschauen immer den belegten Bereich aus den Zellen ermitteln und Groessen begrenzen.
- `settings.js` speichert beim Schreiben alle Werte, auch Standardwerte. Ein geaenderter Standard greift bei bestehenden Installationen deshalb nicht; neuer Standard braucht einen neuen Schluessel (z. B. `notebookSide` statt `notebooksSide`).
- Formel-Engine gegen echte Dateien pruefen: Ergebnisse der eigenen Engine mit den von LibreOffice/Excel gespeicherten Ergebnissen vergleichen. Zellen ohne gespeichertes Ergebnis und Zellen innerhalb verbundener Bereiche dabei ausnehmen.
- Tasteneingabe im Tabellen-Raster ohne `preventDefault` an das Eingabefeld weiterreichen, damit Tottasten und AltGr-Zeichen ankommen. AltGr meldet unter Windows Strg+Alt.

### 5 Offene Projekte

#### Pruefungen — Stand 2026-09-21 nach Browser-Abnahme

**Legende:** (B) = im Browser-Dev-Server geprueft · (T) = nur in echtem Tauri-Fenster pruefbar · (o) = offen

**Pruefversuch 2026-09-21:** Blockiert. Die Computer-Use-Schnittstelle stellte kein Desktop-Fenster bereit; der Prozess `entropy` war in der Ausfuehrungsumgebung nicht vorhanden. Die folgenden offenen Punkte wurden deshalb nicht erneut geprueft.

**Stufe 2:**
- (T) Druckdialog im echten Tauri-Fenster (Strg+Shift+P): TOC, Kopfzeile, Seitenzahlen

**Stufe 3:**
- (T) Installer installieren und Entropy daraus starten
- (T) Update-Pruefung im echten Tauri-Fenster

**Feature-Erweiterung Runde 3 (2026-09-22):**
- (B) Zeile verschieben: Alt+Shift+Pfeil-Hoch/Runter verschiebt aktuelle Zeile, auch ueber Bearbeiten-Menue
- (B) Clipboard-Paste Bild: Strg+V mit Bild in Zwischenablage oeffnet Bild-Wizard mit vorausgefuelltem URL und Alt-Text
- (B) Kontextmenue: Rechtsklick auf Editor oeffnet Menue (Ausschneiden/Kopieren/Einfuegen/Bild/Link)
- (B) Kontextmenue: Rechtsklick auf Vorschau-Checkbox zeigt Abhaken/Abhaken-rueckgaengig
- (B) Kontextmenue: Rechtsklick auf Link zeigt Link-oeffnen/Link-kopieren
- (B) Kontextmenue: Rechtsklick auf Code-Block zeigt Inhalt-kopieren
- (B) Kontextmenue: Rechtsklick auf Tabelle zeigt Zeile-einfuegen/Tabelle-loeschen

**Feature-Erweiterung R2 S3:**
- (B) Excel-Import-Wizard: Dialog oeffnet sich, Drag-Zone, Sheet-Dropdown, Bereich-Textfeld, Markdown-Vorschau, Auto-Update-Checkbox, Einfuegen-Button
- (T) Sidecar-Datei: Anlegen, Inhalt (id/source/sheet/range/hash/autoUpdate)
- (T) Drag & Drop: Excel auf Editor/Preview → Wizard mit vorausgefuelltem Pfad
- (T) Auto-Update-Button in Toolbar nach Oeffnen einer MD mit Sidecar
- (T) Excel-Check: Hash-Vergleich, Auswahl-Dialog, Tabellen-Ersatz, Sidecar-Update

**Geplant: Versionierung**

Lokale Versionshistorie fuer MD-Dateien. Konzept: Snapshots bei Speichern, Diff-Ansicht, Wiederherstellen aelterer Versionen. Zeitplan und Architektur noch offen.

**Feature-Erweiterung R2 S2:**
- (B) Bild-Wizard: Dialog, URL-Feld, Datei-Auswahl-Button, Alt-Text, Breite
- (B) Link-Wizard: Dialog, URL, Anzeige-Text, Titel, neuer-Tab-Checkbox
- (T/o) Drag & Drop: Bild → Wizard; .md → neuer Tab; URL → Link-Wizard
- (B) Outline-Nummerierung: Toggle (Status-Bar), Schema-Dropdown (Numerisch/Gemischt/Roemisch/Aus)
- (o) Outline: Enter/Tab/Backspace-Verhalten (nur interaktiv pruefbar)
- (B) Formel-Editor: "Formeln"-Tab, Kategorien aufklappbar (Mathematik/Physik/Mechanik/Stroemungsmechanik/Ingenieur)
- (o) Formel-Editor: Klick belegt LaTeX-Feld (interaktiv)
- (B) Formel-Bibliothek: Suchen-Feld, Importieren, Exportieren, Schliessen

**Feature-Erweiterung R2 S1:**
- (B) Status-Bar: Zeilen/Woerter/Zeichen, Theme-Toggle, Ansichtsmodus, TOC-Toggle, Nummerierung-Toggle, Zoom-Anzeige
- (B) Neue Datei: Tab "Unbenannt.md", leerer Inhalt
- (o) Neue aus Vorlage: Template-Picker-Dialog (Vorlagen-Ordner nicht eingerichtet)
- (o) Drei-Ebenen-Zoom: Tastenkuerzel im Browser-Tool nicht sicher verifikabel
- (B) Format-Menue: H1-H6, Fett, Kursiv, Durchgestrichen, Code, Blockzitat, Nummerierung alle vorhanden
- (B) TOC: Seitenpanel rechts, Toggle aus Status-Bar, Suche und Struktur
- (B) Einstellungen-Dialog: Vorlagen-Ordner, Tutorial-Datei, TOC-Seite, Panel-Zoom Editor/Vorschau
- (B) Icon-Toolbar: Liste- und Nummerierungs-Buttons vorhanden

**Feature-Erweiterung (aeltere Runde):**
- (B) Splitter: Drag aendert Editor/Preview-Verhaeltnis korrekt
- (B) Einstellungen-Dialog: Editor-Thema, Vorschau-Thema, Zoom, Auto-Save, Zeilennummern, Zeilenumbruch
- (B) Icon-Leiste: B, I, Code, H, Liste, Nummerierung, Tabelle, Formel, Bild, Link sichtbar; (o) Drag-Umsortierung
- (B) Formel-Editor: Kategorien, "Formeln"-Tab; (o) Symbol-Einfuegung interaktiv
- (B) Tabellen-Wizard: Grid, Ausrichtung, GFM-Tabelle eingefuegt — Minor-Bug: kein vorangehendes Newline
- (B) Flowchart-Wizard: Knoten, Verbindungen, Entscheidungsknoten, Live-Mermaid-Vorschau
- (B) Gantt-Wizard: Abschnitte, Aufgaben, Status, Abhaengigkeiten, Live-Vorschau
- (B) Fussnoten-Tool: Autor/Titel/Jahr/URL/Notizen-Felder, Verwalten-Button; (o) Auto-Nummerierung
- (B) Notebooks-Panel: oeffnet sich, "Neues Notebook"-Dialog; (o) Dateien hinzufuegen/oeffnen/loeschen
- (B) Per-Panel-Theming: Einstellungen-Dialog mit separaten Editor/Vorschau-Thema-Dropdowns
- (B) Formatierungsbefehle: Format-Menue mit allen Befehlen; Markdown **fett** rendert korrekt

**Bugs (2026-09-21):**
- ~~Tabellen-Wizard: GFM-Tabelle ohne Leerzeile~~ — behoben (`\n` → `\n\n` in table-wizard.js)
- format:bold-Code korrekt; Beobachtung ohne Selektion war Simulationsartefakt

Uebergreifende Punkte stehen in `../Entropy.md`.

### 6 Zeitplan

Folgt dem Stufenplan in `../Entropy.md`.

### 7 Aufgaben

- [ ] Verzeichnisstruktur dokumentieren, sobald das Projekt steht
- [ ] Bauanleitung schreiben

### 8 Literatur

- [Tauri 2 Dokumentation](https://v2.tauri.app/)
- [CodeMirror 6](https://codemirror.net/)
- [markdown-it](https://github.com/markdown-it/markdown-it)
- [pdf.js](https://github.com/mozilla/pdf.js)
- [ExcelJS](https://github.com/exceljs/exceljs)
- [SheetJS](https://docs.sheetjs.com/)
- [formula.js](https://github.com/formulajs/formulajs)

### 9 Headspace

Noch keine Eintraege.
