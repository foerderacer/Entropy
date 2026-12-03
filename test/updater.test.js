import { describe, it, expect, vi, beforeEach } from 'vitest';

// Mock command-bus
vi.mock('../src/command-bus.js', () => ({
  register: vi.fn(),
}));

import { register } from '../src/command-bus.js';
import { initUpdater } from '../src/modules/updater.js';

describe('updater', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('registriert den Befehl update:check', () => {
    initUpdater();
    expect(register).toHaveBeenCalledWith('update:check', expect.any(Function));
  });

  it('registriert genau einen Befehl', () => {
    initUpdater();
    expect(register).toHaveBeenCalledTimes(1);
  });

  it('zeigt Hinweis wenn nicht in Tauri', async () => {
    initUpdater();
    const handler = register.mock.calls[0][1];

    const alertMock = vi.fn();
    globalThis.alert = alertMock;

    try {
      await handler();
      expect(alertMock).toHaveBeenCalledWith(
        expect.stringContaining('installierten App')
      );
    } finally {
      delete globalThis.alert;
    }
  });
});
