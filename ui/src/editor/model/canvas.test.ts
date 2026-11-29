import { describe, expect, it } from 'vitest';
import type { Doc, Shape } from './types';
import { arrowGeometry } from './arrow';
import { CANVAS_LIMIT, CANVAS_MARGIN, canvasBox, extent, flattenPlan, outputBox, setBackground, setCrop, setPadding } from './canvas';
import { addShape, emptyDoc } from './shapes';

const doc = (...shapes: Shape[]): Doc => shapes.reduce(addShape, emptyDoc(100, 50));
const line = (ax: number, ay: number, bx: number, by: number, width = 2): Shape => ({
  id: `l${ax}${ay}${bx}${by}`,
  kind: 'line',
  a: { x: ax, y: ay },
  b: { x: bx, y: by },
  color: '#000',
  width,
});

describe('shape extent', () => {
  it('includes half the stroke on every kind', () => {
    expect(extent(line(10, 10, 30, 10, 4))).toEqual({ x: 8, y: 8, width: 24, height: 4 });
    const rect: Shape = { id: 'r', kind: 'rect', box: { x: 10, y: 10, width: 20, height: 10 }, color: '#000', width: 6, fill: false };
    expect(extent(rect)).toEqual({ x: 7, y: 7, width: 26, height: 16 });
    expect(extent({ ...rect, fill: true })).toEqual({ x: 10, y: 10, width: 20, height: 10 });
    const step: Shape = { id: 's', kind: 'step', at: { x: 0, y: 0 }, color: '#000', radius: 10 };
    const r = extent(step)!;
    expect(r.x).toBeLessThan(-10);
    expect(r.width).toBeGreaterThan(20);
  });

  it('includes the arrow head', () => {
    const arrow: Shape = { id: 'a', kind: 'arrow', a: { x: 0, y: 0 }, b: { x: 100, y: 0 }, color: '#000', width: 4 };
    const g = arrowGeometry(arrow.a, arrow.b, 4);
    const e = extent(arrow)!;
    // The head is wider than the stroke: its wings set the height.
    expect(e.y).toBeCloseTo(Math.min(g.head[1].y, g.head[2].y));
    expect(e.y).toBeLessThan(-2);
    expect(e.x + e.width).toBeGreaterThanOrEqual(100);
  });

  it('covers blur and spotlight areas too', () => {
    const box = { x: -50, y: -50, width: 10, height: 10 };
    expect(extent({ id: 'b', kind: 'blur', box, mode: 'blur', block: 6 })).toEqual(box);
    expect(extent({ id: 'e', kind: 'erase', box, color: null })).toEqual(box);
    expect(extent({ id: 't', kind: 'erasetext', box, spots: [] })).toEqual(box);
    expect(extent({ id: 'p', kind: 'spotlight', box })).toEqual(box);
  });

  it('uses the measured box for (multi-line) text', () => {
    const text: Shape = { id: 't', kind: 'text', box: { x: 90, y: 40, width: 60, height: 75 }, text: 'a\nb\nc', color: '#000', fontSize: 48 };
    expect(extent(text)).toEqual(text.box);
  });
});

describe('canvas bounds', () => {
  it('is the image when everything fits inside, even near the edge', () => {
    expect(canvasBox(doc())).toEqual({ x: 0, y: 0, width: 100, height: 50 });
    expect(canvasBox(doc(line(1, 1, 99, 49)))).toEqual({ x: 0, y: 0, width: 100, height: 50 });
  });

  it('grows left and up into negative coordinates, with a margin', () => {
    const c = canvasBox(doc(line(-40, -20, 50, 25, 2)));
    expect(c).toEqual({ x: -41 - CANVAS_MARGIN, y: -21 - CANVAS_MARGIN, width: 100 + 41 + CANVAS_MARGIN, height: 50 + 21 + CANVAS_MARGIN });
  });

  it('grows right and down past the image', () => {
    const c = canvasBox(doc(line(50, 25, 130, 70, 2)));
    expect(c).toEqual({ x: 0, y: 0, width: 131 + CANVAS_MARGIN, height: 71 + CANVAS_MARGIN });
  });

  it('rounds outwards to whole pixels', () => {
    const c = canvasBox(doc(line(-10.3, 10, 20, 10, 1)));
    expect(Number.isInteger(c.x) && Number.isInteger(c.width)).toBe(true);
    expect(c.x).toBeLessThanOrEqual(-10.8 - CANVAS_MARGIN);
  });

  it('adds uniform padding around the image', () => {
    expect(canvasBox(setPadding(doc(), 20))).toEqual({ x: -20, y: -20, width: 140, height: 90 });
    // A shape inside the padding does not grow it further.
    expect(canvasBox(setPadding(doc(line(-5, 5, 10, 5)), 20))).toEqual({ x: -20, y: -20, width: 140, height: 90 });
  });

  it('clamps padding to 0-200 px', () => {
    expect(setPadding(doc(), 999).padding).toBe(200);
    expect(setPadding(doc(), -4).padding).toBe(0);
    expect(setPadding(doc(), 12.6).padding).toBe(13);
  });

  it('never grows past the safety limit', () => {
    const c = canvasBox(doc(line(-1e6, 0, 1e6, 0)));
    expect(c.x).toBe(-CANVAS_LIMIT);
    expect(c.width).toBe(100 + 2 * CANVAS_LIMIT);
  });
});

describe('every kind grows the canvas past each edge', () => {
  // Image 100×50. Each case sticks out of one edge; the expected canvas edge is
  // the shape's full visual bound plus the margin.
  const M = CANVAS_MARGIN;
  const text = (x: number, y: number): Shape => ({ id: 't', kind: 'text', box: { x, y, width: 40, height: 30 }, text: 'Hi\nthere', color: '#000', fontSize: 12 });
  const pen = (pts: [number, number][]): Shape => ({ id: 'p', kind: 'pen', points: pts.map(([x, y]) => ({ x, y })), color: '#000', width: 6 });
  const rect = (x: number, y: number): Shape => ({ id: 'r', kind: 'rect', box: { x, y, width: 20, height: 20 }, color: '#000', width: 16, fill: false });
  const step = (x: number, y: number): Shape => ({ id: 's', kind: 'step', at: { x, y }, color: '#000', radius: 10 });
  const rim = 10 + Math.max(1, 10 * 0.12) / 2;

  it('left', () => {
    expect(canvasBox(doc(text(-30, 5))).x).toBe(-30 - M);
    expect(canvasBox(doc(pen([[-20, 10], [10, 10]]))).x).toBe(-23 - M);
    expect(canvasBox(doc(rect(-10, 10))).x).toBe(-18 - M);
    expect(canvasBox(doc(step(0, 25))).x).toBe(Math.floor(-rim - M));
  });

  it('top', () => {
    expect(canvasBox(doc(text(10, -20))).y).toBe(-20 - M);
    expect(canvasBox(doc(pen([[10, -15], [10, 10]]))).y).toBe(-18 - M);
    expect(canvasBox(doc(rect(10, -5))).y).toBe(-13 - M);
    expect(canvasBox(doc(step(50, 0))).y).toBe(Math.floor(-rim - M));
  });

  it('right', () => {
    const right = (s: Shape) => {
      const c = canvasBox(doc(s));
      return c.x + c.width;
    };
    expect(right(text(80, 5))).toBe(120 + M);
    expect(right(pen([[50, 10], [110, 10]]))).toBe(113 + M);
    expect(right(rect(90, 10))).toBe(118 + M);
    expect(right(step(100, 25))).toBe(Math.ceil(100 + rim + M));
  });

  it('bottom', () => {
    const bottom = (s: Shape) => {
      const c = canvasBox(doc(s));
      return c.y + c.height;
    };
    expect(bottom(text(10, 40))).toBe(70 + M);
    expect(bottom(pen([[10, 10], [10, 60]]))).toBe(63 + M);
    expect(bottom(rect(10, 40))).toBe(68 + M);
    expect(bottom(step(50, 50))).toBe(Math.ceil(50 + rim + M));
  });

  it('blur and spotlight areas', () => {
    expect(canvasBox(doc({ id: 'b', kind: 'blur', box: { x: -30, y: 0, width: 50, height: 10 }, mode: 'pixelate', block: 6 })).x).toBe(-30 - M);
    const c = canvasBox(doc({ id: 'p', kind: 'spotlight', box: { x: 80, y: 40, width: 40, height: 30 } }));
    expect([c.x + c.width, c.y + c.height]).toEqual([120 + M, 70 + M]);
  });
});

describe('output and flattening', () => {
  it('outputs the whole canvas, or the crop', () => {
    const d = doc(line(-40, 10, 20, 10));
    expect(outputBox(d)).toEqual(canvasBox(d));
    const cropped = setCrop(d, { x: -30, y: 0, width: 40, height: 20 });
    expect(cropped.crop).toEqual({ x: -30, y: 0, width: 40, height: 20 });
    expect(outputBox(cropped)).toEqual({ x: -30, y: 0, width: 40, height: 20 });
  });

  it('keeps the crop inside the canvas', () => {
    expect(setCrop(doc(), { x: -10.4, y: 20.6, width: 50, height: 100 }).crop).toEqual({ x: 0, y: 21, width: 40, height: 29 });
    expect(setCrop(doc(), { x: 200, y: 0, width: 10, height: 10 }).crop).toBeNull();
  });

  it('plans a native-resolution output offset for negative coordinates', () => {
    const d = doc(line(-40, -20, 50, 25, 2));
    const c = canvasBox(d);
    expect(flattenPlan(d)).toEqual({ width: c.width, height: c.height, offsetX: -c.x, offsetY: -c.y, scale: 1, background: null });
    expect(flattenPlan(doc())).toEqual({ width: 100, height: 50, offsetX: 0, offsetY: 0, scale: 1, background: null });
  });

  it('plans the background fill and padding', () => {
    const d = setBackground(setPadding(doc(), 10), '#ffffff');
    expect(flattenPlan(d)).toEqual({ width: 120, height: 70, offsetX: 10, offsetY: 10, scale: 1, background: '#ffffff' });
    expect(setBackground(d, null).background).toBeNull();
  });

  it('plans a crop at its own offset', () => {
    const d = setCrop(doc(), { x: 10, y: 5, width: 30, height: 20 });
    expect(flattenPlan(d)).toEqual({ width: 30, height: 20, offsetX: -10, offsetY: -5, scale: 1, background: null });
  });
});
