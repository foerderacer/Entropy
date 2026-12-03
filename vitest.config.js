import { defineConfig } from 'vitest/config';
import { entropyPlugins, pluginsDir } from './plugins.config.js';

// Mit ENTROPY_PLUGINS laufen die Tests der Erweiterungen mit.
const dir = pluginsDir();

export default defineConfig({
  plugins: [entropyPlugins()],
  test: {
    environment: 'node',
    include: ['test/**/*.test.js', ...(dir ? [`${dir}/**/*.test.js`] : [])],
    exclude: ['**/node_modules/**'],
  },
  server: dir ? { fs: { allow: ['.', dir] } } : undefined,
});
