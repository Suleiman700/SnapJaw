import { describe, expect, it } from 'vitest';
import type { Box, Shape } from './model/types';
import { arrowGeometry } from './model/arrow';
import { addShape, emptyDoc } from './model/shapes';
import { blurPlan, complementRects, intersect, layers } from './render';

const area = (boxes: Box[]) => boxes.reduce((sum, b) => sum + b.width * b.height, 0);
const overlaps = (a: Box, b: Box) => intersect(a, b) !== null;

describe('render helpers', () => {
  it('builds a symmetric arrow head ending at the tip', () => {
    const g = arrowGeometry({ x: 0, y: 0 }, { x: 100, y: 0 }, 5);
    const [tip, left, right] = g.head;
    expect(tip).toEqual({ x: 100, y: 0 });
    expect(left.x).toBeCloseTo(right.x);
    expect(left.y).toBeCloseTo(-right.y);
    expect(left.x).toBeCloseTo(100 - 20 * Math.cos(Math.PI / 7));
    expect(g.shaftEnd.y).toBeCloseTo(0);
    expect(g.shaftEnd.x).toBeGreaterThan(left.x);
    expect(g.shaftEnd.x).toBeLessThan(100);
  });

  it('covers exactly the area outside the holes', () => {
    const outer = { x: 0, y: 0, width: 100, height: 100 };
    expect(complementRects(outer, [])).toEqual([outer]);
    const one = complementRects(outer, [{ x: 25, y: 25, width: 50, height: 50 }]);
    expect(area(one)).toBe(10_000 - 2_500);
    expect(one.some((r) => overlaps(r, { x: 25, y: 25, width: 50, height: 50 }))).toBe(false);
    const two = complementRects(outer, [
      { x: 0, y: 0, width: 60, height: 60 },
      { x: 40, y: 40, width: 60, height: 60 },
    ]);
    expect(area(two)).toBe(10_000 - (3_600 + 3_600 - 400));
    expect(complementRects(outer, [{ x: -10, y: -10, width: 200, height: 200 }])).toEqual([]);
  });

  it('plans blur sizes', () => {
    expect(blurPlan({ x: 0, y: 0, width: 100, height: 45 }, 10, 'pixelate')).toEqual({ sw: 10, sh: 5, smooth: false });
    expect(blurPlan({ x: 0, y: 0, width: 3, height: 3 }, 10, 'blur')).toEqual({ sw: 1, sh: 1, smooth: true });
  });

  it('orders layers: blurs, spotlights, then marks', () => {
    const blur: Shape = { id: 's1', kind: 'blur', box: { x: 0, y: 0, width: 9, height: 9 }, mode: 'blur', block: 6 };
    const spot: Shape = { id: 's2', kind: 'spotlight', box: { x: 1, y: 1, width: 5, height: 5 } };
    const line: Shape = { id: 's3', kind: 'line', a: { x: 0, y: 0 }, b: { x: 5, y: 5 }, color: '#000', width: 2 };
    const doc = [line, spot, blur].reduce(addShape, emptyDoc(10, 10));
    const l = layers(doc);
    expect(l.blurs.map((b) => b.id)).toEqual(['s1']);
    expect(l.spotlights).toEqual([spot.box]);
    expect(l.marks.map((m) => m.id)).toEqual(['s3']);
  });

  it('leaves image elements out of the annotation layers', () => {
    const image: Shape = { id: 's4', kind: 'image', box: { x: 20, y: 0, width: 5, height: 5 }, part: 1, pw: 5, ph: 5, scale: 1 };
    const l = layers(addShape(emptyDoc(10, 10), image));
    expect([...l.blurs, ...l.marks]).toEqual([]);
    expect(l.spotlights).toEqual([]);
  });

});
