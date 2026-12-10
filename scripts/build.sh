#!/usr/bin/env bash
# Bau von Entropy Lite, optional mit Erweiterungen (Rust-Gegenstueck zu plugins.config.js / ENTROPY_PLUGINS).
#
#   scripts/build.sh [build|dev] [weitere Argumente fuer `cargo tauri build|dev`]
#   ENTROPY_PLUGINS=/pfad/zur/erweiterung scripts/build.sh build --bundles appimage
#
# Ohne ENTROPY_PLUGINS wird das leere Crate crates/plugins-none benutzt (Entropy Lite, Auto-Update an).
# Mit ENTROPY_PLUGINS=<Ordner> wird das Crate `entropy-plugins` darin eingebunden (interne Fassung,
# Auto-Update aus ueber IS_INTERN). Mechanismus: [patch.crates-io] im Wurzel-Cargo.toml verweist auf
# plugins-none; hier wird der Pfad ueber eine voruebergehende .cargo/config.toml ersetzt. Eine Datei
# statt `--config`, weil auch trunk (beforeBuildCommand) cargo aufruft. Cargo.lock wird danach
# zurueckgesetzt. Siehe docs/plugins.md.
set -euo pipefail
cd "$(dirname "$0")/.."

mode=build
case "${1:-}" in
  build|dev) mode=$1; shift ;;
esac

if [ -n "${ENTROPY_PLUGINS:-}" ]; then
  dir=$(cd "$ENTROPY_PLUGINS" && pwd)
  if [ ! -f "$dir/Cargo.toml" ]; then
    echo "ENTROPY_PLUGINS=$ENTROPY_PLUGINS: Cargo.toml fehlt" >&2; exit 1
  fi
  if ! grep -Eq '^name *= *"entropy-plugins"' "$dir/Cargo.toml"; then
    echo "ENTROPY_PLUGINS: das Crate muss \"entropy-plugins\" heissen" >&2; exit 1
  fi
  if [ -e .cargo/config.toml ]; then
    echo ".cargo/config.toml existiert bereits; bitte entfernen (wird vom Skript voruebergehend angelegt)" >&2; exit 1
  fi
  cp Cargo.lock .Cargo.lock.bak
  cleanup() { rm -f .cargo/config.toml; rmdir .cargo 2>/dev/null || true; mv -f .Cargo.lock.bak Cargo.lock; }
  trap cleanup EXIT
  mkdir -p .cargo
  # Pfad in TOML-Literalstring ('...'): Backslashes (Windows) bleiben unveraendert
  printf "[patch.crates-io]\nentropy-plugins = { path = '%s' }\n" "$dir" > .cargo/config.toml
  echo "Erweiterungen: $dir (interne Fassung)"
  # Tests der Erweiterung (wie bei plugins.config.js: deren Tests laufen mit)
  cargo test --manifest-path "$dir/Cargo.toml"
fi

cargo tauri "$mode" "$@"
