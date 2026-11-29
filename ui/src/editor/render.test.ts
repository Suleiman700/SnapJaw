import { describe, expect, it } from 'vitest';
import type { Box, Shape } from './model/types';
import { arrowGeometry } from './model/arrow';
import { addShape, emptyDoc } from './model/shapes';
import { blurPlan, complementRects, eraseFills, intersect, layers } from './render';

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

  it('fills erase areas inside the image with their own or the surrounding colour', () => {
    const erase: Shape = { id: 's1', kind: 'erase', box: { x: -5, y: 2.4, width: 10, height: 4.2 }, color: null };
    const custom: Shape = { id: 's2', kind: 'erase', box: { x: 4, y: 4, width: 2, height: 2 }, color: '#00ff00' };
    const outside: Shape = { id: 's3', kind: 'erase', box: { x: 40, y: 4, width: 2, height: 2 }, color: '#00ff00' };
    const text: Shape = {
      id: 's4',
      kind: 'erasetext',
      box: { x: 0, y: 0, width: 10, height: 10 },
      spots: [
        { x: 1, y: 1, width: 3, height: 2, color: '#123456' },
        { x: 8, y: 8, width: 5, height: 5, color: '#654321' },
      ],
    };
    const doc = [erase, custom, outside, text].reduce(addShape, emptyDoc(10, 10));
    const asked: Box[] = [];
    const fills = eraseFills(doc, layers(doc).erases, (b) => {
      asked.push(b);
      return '#abcdef';
    });
    expect(fills).toEqual([
      // Clamped to the image and to whole pixels.
      { box: { x: 0, y: 2, width: 5, height: 5 }, color: '#abcdef' },
      { box: { x: 4, y: 4, width: 2, height: 2 }, color: '#00ff00' },
      { box: { x: 1, y: 1, width: 3, height: 2 }, color: '#123456' },
      { box: { x: 8, y: 8, width: 2, height: 2 }, color: '#654321' },
    ]);
    // The surrounding colour is sampled around the whole area, not the clamped part.
    expect(asked).toEqual([erase.box]);
    // Without a sampler (no pixels yet): white.
    expect(eraseFills(doc, [erase], undefined)[0].color).toBe('#ffffff');
  });

  it('orders layers: erases, blurs, spotlights, then marks', () => {
    const blur: Shape = { id: 's1', kind: 'blur', box: { x: 0, y: 0, width: 9, height: 9 }, mode: 'blur', block: 6 };
    const spot: Shape = { id: 's2', kind: 'spotlight', box: { x: 1, y: 1, width: 5, height: 5 } };
    const line: Shape = { id: 's3', kind: 'line', a: { x: 0, y: 0 }, b: { x: 5, y: 5 }, color: '#000', width: 2 };
    const doc = [line, spot, blur].reduce(addShape, emptyDoc(10, 10));
    const l = layers(doc);
    expect(l.blurs.map((b) => b.id)).toEqual(['s1']);
    expect(l.spotlights).toEqual([spot.box]);
    expect(l.marks.map((m) => m.id)).toEqual(['s3']);
    const erase: Shape = { id: 's5', kind: 'erase', box: { x: 0, y: 0, width: 2, height: 2 }, color: null };
    const text: Shape = { id: 's6', kind: 'erasetext', box: { x: 0, y: 0, width: 2, height: 2 }, spots: [] };
    const withErases = layers([text, erase].reduce(addShape, doc));
    expect(withErases.erases.map((e) => e.id)).toEqual(['s6', 's5']);
    expect(withErases.marks.map((m) => m.id)).toEqual(['s3']);
  });

  it('leaves image elements out of the annotation layers', () => {
    const image: Shape = { id: 's4', kind: 'image', box: { x: 20, y: 0, width: 5, height: 5 }, part: 1, pw: 5, ph: 5, scale: 1 };
    const l = layers(addShape(emptyDoc(10, 10), image));
    expect([...l.blurs, ...l.erases, ...l.marks]).toEqual([]);
    expect(l.spotlights).toEqual([]);
  });

});
