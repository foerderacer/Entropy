# Erweiterungen (Plugins)

Rust-Gegenstueck zu "Erweiterungen" in `Entropy.md` (dort: `ENTROPY_PLUGINS`, `plugins.config.js`, `entropy:plugins`).

## Aufbau

Eine Erweiterung ist ein Cargo-Crate mit dem Namen `entropy-plugins`. Standard ist `crates/plugins-none`
(leer, Entropy Lite ohne Erweiterungen, `IS_INTERN = false`). Das Crate muss anbieten:

```rust
pub const IS_INTERN: bool = true;        // interne Fassung: Auto-Update aus (edition.js)
pub async fn init_plugins() { /* ... */ } // wie initPlugins() in index.js
```

Die Erweiterung haengt vom Crate `entropy-ui` ab (Pfadabhaengigkeit auf `crates/ui`) und dockt ueber dessen
Kern-API an: Befehls-Bus, `registerExtraGroup` (Menue), `registerSettingsExtension` (Einstellungsfenster),
`registerDefaults` (Standardwerte). Ihr Ordner muss ausserhalb dieses Arbeitsbereichs liegen (eigenes
`[workspace]` in der Cargo.toml der Erweiterung ist moeglich und empfohlen).

`crates/app` (der WASM-Einstieg) liest `entropy_plugins::IS_INTERN` und ruft `entropy_plugins::init_plugins()` auf.
`updater_active()` ist `!is_intern()`: in der internen Fassung ist die Update-Funktion ausgeschaltet
(Meldung beim Menuepunkt "Updates pruefen", kein Start-Update).

## Einbinden beim Bau

```bash
ENTROPY_PLUGINS=/pfad/zur/erweiterung scripts/build.sh            # entspricht cargo tauri build
ENTROPY_PLUGINS=/pfad/zur/erweiterung scripts/build.sh dev        # cargo tauri dev
ENTROPY_PLUGINS=/pfad/zur/erweiterung scripts/build.sh build --bundles appimage
```

Ohne `ENTROPY_PLUGINS` baut das Skript Entropy Lite (leere Erweiterung).

### Wie es funktioniert

- `crates/app/Cargo.toml` hat `entropy-plugins = "*"` (Registry-Abhaengigkeit).
- Das Wurzel-`Cargo.toml` legt per `[patch.crates-io]` das Crate `crates/plugins-none` darueber
  (`crates/plugins-none` ist per `exclude` kein Workspace-Mitglied, sonst gaebe es zwei Pakete gleichen Namens).
- `scripts/build.sh` legt bei `ENTROPY_PLUGINS` voruebergehend `.cargo/config.toml` mit einem
  `[patch.crates-io]` auf den Ordner an (die Konfiguration hat Vorrang vor dem Wurzel-`Cargo.toml`), startet vorher die Tests der
  Erweiterung (`cargo test --manifest-path`) und raeumt danach auf (Datei entfernen, `Cargo.lock` zuruecksetzen).
  Eine Datei statt `--config`, weil auch `trunk` (beforeBuildCommand) `cargo` aufruft.
- Getestet: `cargo tree -p entropy-app` zeigt mit der Konfiguration den Pfad der Erweiterung, ohne sie `plugins-none`.
  Nicht moeglich sind `[patch]` fuer reine Pfadabhaengigkeiten und eine Umgebungsvariable fuer `[patch]`; deshalb
  der Umweg ueber die Registry-Abhaengigkeit.

## Fassungen

| Fassung | `entropy-plugins` | `IS_INTERN` | Auto-Update |
|---|---|---|---|
| Entropy Lite (Release) | `crates/plugins-none` | `false` | an |
| Intern (mit Erweiterungen) | `ENTROPY_PLUGINS` | `true` | aus, lokal bauen und installieren |

Das Release (`.github/workflows/release.yml`) baut immer ohne Erweiterungen.
