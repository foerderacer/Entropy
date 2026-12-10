# Entropy Lite (Rust) unter Ubuntu bauen

Entropy Lite ab 1.0.5 ist in Rust geschrieben (Nachbau der JavaScript-Fassung 1.0.4). Kein Node.js nötig.

## 1. Voraussetzungen (einmalig)

```bash
# Systempakete (Ubuntu 22.04 / 24.04)
sudo apt-get update
sudo apt-get install -y build-essential curl pkg-config libssl-dev \
  libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev libayatana-appindicator3-dev \
  patchelf file

# Rust (falls noch nicht vorhanden)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"

# WASM-Ziel und Werkzeuge
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install tauri-cli --version '^2' --locked
```

Getestete Versionen: rustc 1.97, trunk 0.22.2, tauri-cli 2.13.

## 2. Tests

```bash
cargo test -p entropy-core --features io   # reine Logik (Formeln, Markdown, Tabellen-IO, Modelle ...)
cargo test -p entropy                      # Backend (open_with)
```

## 3. Starten (Entwicklung)

```bash
cargo tauri dev
```

## 4. Release-Build (ohne Update-Signatur)

Ohne privaten Signatur-Schlüssel die Update-Artefakte per Zusatz-Konfiguration abschalten
(die Datei `tauri.conf.json` bleibt unverändert):

```bash
echo '{"bundle":{"createUpdaterArtifacts":false}}' > /tmp/nosign.json
cargo tauri build --bundles deb,appimage -c /tmp/nosign.json
```

So wurde das Paket in der Entwicklungsumgebung (Ubuntu 24.04, Rust 1.97) erfolgreich gebaut:
`.deb` ca. 10 MB, AppImage ca. 84 MB. Das AppImage-Bündeln lädt beim ersten Mal
linuxdeploy von github.com herunter.

Ergebnis unter `target/release/bundle/` (`deb/…_amd64.deb`, `appimage/…AppImage`).
Installieren: `sudo apt install ./target/release/bundle/deb/*.deb` oder das AppImage
ausführbar machen und starten.

Mit Signatur (für Updates über GitHub):
```bash
TAURI_SIGNING_PRIVATE_KEY="$(cat <pfad>/entropy-signing)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  cargo tauri build --bundles appimage
```

## 5. Nur die Oberfläche im Browser (wie „Stufe 1“ des Originals)

```bash
cd crates/app && trunk serve      # http://localhost:1421
```
Dateisystem, Dialoge, Updates und „Öffnen mit“ gehen dort (wie im Original) nur eingeschränkt.

## 6. Mit Erweiterungen bauen

```bash
ENTROPY_PLUGINS=/pfad/zur/erweiterung scripts/build.sh build --bundles appimage
```
Siehe `docs/plugins.md`.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/core` | Reine Logik in Rust (Markdown-Renderer, Formel-Engine, Tabellen-Modell, xlsx/xls/ods/csv-IO, Dock-/Reiter-/Sitzungsmodell, Wizards …), mit Tests |
| `crates/ui` | Oberfläche in Rust (WASM, web-sys), ein Modul je JS-Modul des Originals |
| `crates/app` | WASM-Einstieg + `index.html` für trunk |
| `crates/plugins-none` | leere Erweiterung (Entropy Lite) |
| `ABWEICHUNGEN.md` | Liste aller Abweichungen vom Original |
| `src-tauri` | Backend (Tauri 2): Dateien, Beobachtung, Dialoge, Updater, Tabellen laden/speichern, „Öffnen mit“, Wayland/X11 |
| `crates/ui/vendor` | fertig gebündelte Fremdbibliotheken: CodeMirror 6, KaTeX, highlight.js, Mermaid, pdf.js |
| `vendor-src` | nur zum Neuerzeugen von `crates/ui/vendor` (`npm install && node build.mjs`) |

