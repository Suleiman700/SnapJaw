import { describe, expect, it } from 'vitest';
import { movedBeyond, nextZoom, opacityFromPercent } from './gesture';

describe('pin gestures', () => {
  it('zooms in on scroll up and out on scroll down, symmetrically', () => {
    const up = nextZoom(1, -100, 0);
    const down = nextZoom(1, 100, 0);
    expect(up).toBeGreaterThan(1);
    expect(down).toBeLessThan(1);
    expect(up * down).toBeCloseTo(1);
    expect(nextZoom(1, 1, 1)).toBeCloseTo(nextZoom(1, 16, 0));
  });

  it('tells clicks from drags', () => {
    expect(movedBeyond({ x: 0, y: 0 }, { x: 3, y: -3 })).toBe(false);
    expect(movedBeyond({ x: 0, y: 0 }, { x: 0, y: 4 })).toBe(true);
  });

  it('keeps opacity visible', () => {
    expect(opacityFromPercent(100)).toBe(1);
    expect(opacityFromPercent(55)).toBe(0.55);
    expect(opacityFromPercent(0)).toBe(0.2);
    expect(opacityFromPercent(Number.NaN)).toBe(1);
  });
});
