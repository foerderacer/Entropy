// Einbindung von Erweiterungen beim Bau (Vite und Vitest).
//
// Ohne Umgebungsvariable ENTROPY_PLUGINS entsteht Entropy Lite ohne
// Erweiterungen. Mit ENTROPY_PLUGINS=<Ordner> wird <Ordner>/index.js
// eingebunden (Export: async initPlugins()). Der Ordner liegt ausserhalb
// dieses Projekts; seine Dateien erreichen den Kern ueber '@core/...',
// npm-Pakete werden aus diesem Projekt aufgeloest.
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const VIRTUAL = 'entropy:plugins';
const RESOLVED = '\0entropy:plugins';

export function pluginsDir() {
  const dir = process.env.ENTROPY_PLUGINS;
  if (!dir) return null;
  const abs = path.resolve(ROOT, dir);
  if (!fs.existsSync(path.join(abs, 'index.js'))) {
    throw new Error(`ENTROPY_PLUGINS: ${abs}/index.js nicht gefunden`);
  }
  return abs;
}

export function entropyPlugins() {
  const dir = pluginsDir();
  const anchor = path.join(ROOT, 'src', 'main.js');
  return {
    name: 'entropy-plugins',
    enforce: 'pre',
    config() {
      return {
        define: { __ENTROPY_INTERN__: JSON.stringify(!!dir) },
        resolve: { alias: { '@core': path.join(ROOT, 'src') } },
        server: dir ? { fs: { allow: [ROOT, dir] } } : undefined,
      };
    },
    async resolveId(source, importer, options) {
      if (source === VIRTUAL) return RESOLVED;
      // Bare Imports aus dem Erweiterungs-Ordner (npm-Pakete) aus diesem Projekt aufloesen
      if (dir && importer && importer.startsWith(dir)
        && !source.startsWith('.') && !source.startsWith('/') && !source.startsWith('\0')
        && !source.startsWith('@core/') && !source.startsWith('node:')) {
        return this.resolve(source, anchor, { ...options, skipSelf: true });
      }
      return null;
    },
    load(id) {
      if (id !== RESOLVED) return null;
      if (!dir) return `export { initPlugins } from ${JSON.stringify(path.join(ROOT, 'src', 'plugins-none.js'))};`;
      return `export { initPlugins } from ${JSON.stringify(path.join(dir, 'index.js'))};`;
    },
  };
}
