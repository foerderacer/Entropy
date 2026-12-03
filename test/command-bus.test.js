import { describe, it, expect, beforeEach } from 'vitest';

let bus;

beforeEach(async () => {
  bus = await import('../src/command-bus.js');
  for (const cmd of bus.list()) {
    bus.unregister(cmd);
  }
});

describe('command-bus', () => {
  it('registriert und fuehrt einen Befehl aus', async () => {
    let called = false;
    bus.register('test:run', async () => { called = true; });
    await bus.execute('test:run');
    expect(called).toBe(true);
  });

  it('gibt Argumente an den Handler weiter', async () => {
    let received;
    bus.register('test:args', async (a, b) => { received = [a, b]; });
    await bus.execute('test:args', 'foo', 42);
    expect(received).toEqual(['foo', 42]);
  });

  it('gibt den Rueckgabewert des Handlers zurueck', async () => {
    bus.register('test:return', async () => 'ergebnis');
    const result = await bus.execute('test:return');
    expect(result).toBe('ergebnis');
  });

  it('wirft bei unbekanntem Befehl', async () => {
    await expect(bus.execute('gibts:nicht')).rejects.toThrow('Unbekannter Befehl');
  });

  it('verhindert doppelte Registrierung', () => {
    bus.register('test:doppelt', async () => {});
    expect(() => bus.register('test:doppelt', async () => {})).toThrow('bereits registriert');
  });

  it('listet registrierte Befehle', () => {
    bus.register('a', async () => {});
    bus.register('b', async () => {});
    expect(bus.list()).toContain('a');
    expect(bus.list()).toContain('b');
  });

  it('unregister entfernt einen Befehl', () => {
    bus.register('test:temp', async () => {});
    expect(bus.has('test:temp')).toBe(true);
    bus.unregister('test:temp');
    expect(bus.has('test:temp')).toBe(false);
  });
});
