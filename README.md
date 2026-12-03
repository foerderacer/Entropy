# Entropy Lite

Ein schlanker Markdown-Editor und -Viewer für Windows, macOS und Linux,
gebaut mit [Tauri](https://tauri.app).

- Editor und Vorschau nebeneinander, synchrones Scrollen
- Einfügen-Hilfen: Tabellen, Formeln (KaTeX), Diagramme (Mermaid), Fußnoten
- Notebooks (Ordner-Ansicht), PDF-Reader, Tabellen-Editor (xlsx, ods, csv)
- Export als HTML und PDF, Drucken
- Aktualisiert sich selbst (abschaltbar unter Extras → Einstellungen)

## Installation

Die neueste Version liegt unter
[Releases](https://github.com/foerderacer/Entropy/releases/latest).
Schritt für Schritt, inklusive der Warnung beim ersten Start unter Windows
und Mac: [Kurzanleitung](docs/kurzanleitung.md).

## Selbst bauen

Voraussetzungen: Node.js 22, Rust (stable) und die
[Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/) des
jeweiligen Systems.

```bash
npm ci
npm test
npm run tauri dev      # Entwicklung mit Hot-Reload
npm run tauri build    # Release-Build
```

Ein Release-Build mit Update-Dateien braucht den Signatur-Schlüssel in
`TAURI_SIGNING_PRIVATE_KEY`. Ohne Schlüssel in `src-tauri/tauri.conf.json`
den Wert `createUpdaterArtifacts` auf `false` setzen.

## Veröffentlichen

Versionsnummer in `package.json`, `src-tauri/tauri.conf.json` und
`src-tauri/Cargo.toml` setzen, dann eine Markierung `vX.Y.Z` hochladen.
GitHub baut alle drei Systeme und legt einen Entwurf an. Erst das
Veröffentlichen des Entwurfs gibt das Update frei.

## Lizenz

[GNU AGPL-3.0](LICENSE). Wer Entropy verändert und weitergibt (auch als
Netzdienst), muss seine Änderungen unter derselben Lizenz offenlegen.
