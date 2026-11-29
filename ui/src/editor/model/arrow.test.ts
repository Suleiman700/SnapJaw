import { describe, expect, it } from 'vitest';
import type { Point } from './types';
import { ARROW_HEADS, arrowShape } from './arrow';
import { extent } from './canvas';

const a = { x: 0, y: 0 };
const b = { x: 100, y: 0 };
const xs = (ps: Point[][]) => ps.flat().map((p) => p.x);
const ys = (ps: Point[][]) => ps.flat().map((p) => p.y);

describe('arrow heads', () => {
  it('offers four styles', () => {
    expect(ARROW_HEADS).toEqual(['plain', 'fat', 'double', 'none']);
  });

  it('plain: a shaft and one filled head at the tip', () => {
    const s = arrowShape(a, b, 4, 'plain');
    expect(s.strokes).toHaveLength(1);
    expect(s.fills).toHaveLength(1);
    expect(s.fills[0][0]).toEqual(b);
    expect(Math.max(...xs(s.strokes))).toBeLessThan(100);
  });

  it('double: heads at both ends, the shaft between them', () => {
    const s = arrowShape(a, b, 4, 'double');
    expect(s.fills).toHaveLength(2);
    expect(s.fills.map((f) => f[0])).toEqual([b, a]);
    expect(Math.min(...xs(s.strokes))).toBeGreaterThan(0);
    expect(Math.max(...xs(s.strokes))).toBeLessThan(100);
  });

  it('none: just the line', () => {
    expect(arrowShape(a, b, 4, 'none')).toEqual({ strokes: [[a, b]], fills: [] });
  });

  it('fat: one filled body, narrow at the tail and widest at the head', () => {
    const s = arrowShape(a, b, 6, 'fat');
    expect(s.strokes).toEqual([]);
    expect(s.fills).toHaveLength(1);
    const body = s.fills[0];
    expect(body).toContainEqual(b);
    const tail = body.filter((p) => p.x === 0).map((p) => Math.abs(p.y));
    expect(Math.max(...tail)).toBeLessThan(3);
    expect(Math.max(...ys(s.fills))).toBeGreaterThan(6);
    expect(Math.min(...xs(s.fills))).toBeCloseTo(0);
  });

  it('keeps a short fat arrow inside its own length', () => {
    const body = arrowShape(a, { x: 10, y: 0 }, 20, 'fat').fills[0];
    expect(Math.min(...body.map((p) => p.x))).toBeGreaterThanOrEqual(0);
  });

  it('extents cover every head style', () => {
    for (const head of ARROW_HEADS) {
      const e = extent({ id: 'a', kind: 'arrow', a, b, color: '#000', width: 4, head })!;
      const s = arrowShape(a, b, 4, head);
      for (const p of s.fills.flat()) {
        expect(p.x).toBeGreaterThanOrEqual(e.x - 1e-9);
        expect(p.x).toBeLessThanOrEqual(e.x + e.width + 1e-9);
        expect(p.y).toBeGreaterThanOrEqual(e.y - 1e-9);
        expect(p.y).toBeLessThanOrEqual(e.y + e.height + 1e-9);
      }
    }
    // A double head reaches behind the start point's stroke cap.
    const d = extent({ id: 'a', kind: 'arrow', a, b, color: '#000', width: 4, head: 'double' })!;
    expect(d.y).toBeLessThan(-2);
  });
});
