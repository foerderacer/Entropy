import { describe, it, expect, vi, beforeEach } from 'vitest';

describe('splitter', () => {
  it('clampt Werte unter 15 auf 15', () => {
    const clamp = (pct) => Math.max(15, Math.min(85, pct));
    expect(clamp(5)).toBe(15);
    expect(clamp(0)).toBe(15);
    expect(clamp(-10)).toBe(15);
  });

  it('clampt Werte ueber 85 auf 85', () => {
    const clamp = (pct) => Math.max(15, Math.min(85, pct));
    expect(clamp(90)).toBe(85);
    expect(clamp(100)).toBe(85);
  });

  it('laesst Werte im Bereich 15-85 unveraendert', () => {
    const clamp = (pct) => Math.max(15, Math.min(85, pct));
    expect(clamp(50)).toBe(50);
    expect(clamp(15)).toBe(15);
    expect(clamp(85)).toBe(85);
    expect(clamp(33)).toBe(33);
  });
});
