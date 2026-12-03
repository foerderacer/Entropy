import { describe, it, expect, vi, beforeEach } from 'vitest';

const install = vi.fn(async () => {});
let nextUpdate = null;
vi.mock('@tauri-apps/plugin-updater', () => ({
  check: vi.fn(async () => nextUpdate),
}));

const settings = {};
vi.mock('../src/modules/settings.js', () => ({
  getSetting: (k) => settings[k],
}));

import { checkOnStartup } from '../src/modules/updater.js';

describe('Update beim Start', () => {
  beforeEach(() => {
    install.mockClear();
    nextUpdate = { version: '9.9.9', downloadAndInstall: install };
    globalThis.confirm = vi.fn(() => true);
    globalThis.alert = vi.fn();
    delete settings.autoUpdate;
  });

  it('kein Update: nichts passiert', async () => {
    nextUpdate = null;
    await checkOnStartup();
    expect(globalThis.confirm).not.toHaveBeenCalled();
    expect(install).not.toHaveBeenCalled();
  });

  it('Auto-Update an (Standard): installiert still ohne Rueckfrage', async () => {
    await checkOnStartup();
    expect(install).toHaveBeenCalledTimes(1);
    expect(globalThis.confirm).not.toHaveBeenCalled();
    expect(globalThis.alert).not.toHaveBeenCalled();
  });

  it('Auto-Update aus: fragt nach und installiert bei Ja', async () => {
    settings.autoUpdate = false;
    await checkOnStartup();
    expect(globalThis.confirm).toHaveBeenCalledWith(expect.stringContaining('9.9.9'));
    expect(install).toHaveBeenCalledTimes(1);
  });

  it('Auto-Update aus: bei Nein keine Installation', async () => {
    settings.autoUpdate = false;
    globalThis.confirm = vi.fn(() => false);
    await checkOnStartup();
    expect(install).not.toHaveBeenCalled();
  });
});
