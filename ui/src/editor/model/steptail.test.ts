import { describe, expect, it } from 'vitest';
import type { Shape, Style } from './types';
import { extent } from './canvas';
import { hitShape } from './hittest';
import { addShape, bounds, emptyDoc, handlePoints, parseDoc, resize, serialize, stepTail, translate } from './shapes';
import { begin, drag, end, preview } from './tools';

const style: Style = { color: '#e5484d', width: 4, fontSize: 20, fill: false, effect: 'pixelate', blurRadius: 8, pixelSize: 8, eraseFill: null, arrow: 'fat' };
type Step = Extract<Shape, { kind: 'step' }>;
const badge: Step = { id: 's1', kind: 'step', at: { x: 50, y: 50 }, color: '#f00', radius: 10 };
const tailed: Step = { ...badge, tail: { x: 120, y: 50 } };

describe('step badge tails', () => {
  it('a click places a badge without a tail; a drag points a tail at the release point', () => {
    const doc = emptyDoc(200, 200);
    const r = begin(doc, 'step', style, { x: 40, y: 40 }, null, 2);
    expect(r.doc).toBeUndefined();
    const click = end(doc, r.gesture)!;
    expect(click.doc.shapes[0]).toMatchObject({ kind: 'step', at: { x: 40, y: 40 }, radius: 15 });
    expect(click.doc.shapes[0]).not.toHaveProperty('tail');
    expect(click.selected).toBe('s1');
    const g = drag(r.gesture, { x: 90, y: 80 }, false);
    expect(preview(doc, g).shapes[0]).toMatchObject({ tail: { x: 90, y: 80 } });
    expect(end(doc, g)!.doc.shapes[0]).toMatchObject({ at: { x: 40, y: 40 }, tail: { x: 90, y: 80 } });
    // Released inside the badge: no tail.
    expect(end(doc, drag(r.gesture, { x: 45, y: 42 }, false))!.doc.shapes[0]).not.toHaveProperty('tail');
  });

  it('the tail tip is a handle, also for adding a tail later', () => {
    expect(handlePoints(tailed)).toEqual([{ handle: 'b', at: { x: 120, y: 50 } }]);
    expect(handlePoints(badge)).toEqual([{ handle: 'b', at: { x: 60, y: 50 } }]);
    expect(resize(badge, 'b', { x: 10, y: 90 })).toMatchObject({ tail: { x: 10, y: 90 } });
    expect(resize(tailed, 'b', { x: 52, y: 52 })).not.toHaveProperty('tail');
  });

  it('moves with the badge and counts in bounds, canvas extent and hits', () => {
    expect(translate(tailed, 5, 5)).toMatchObject({ at: { x: 55, y: 55 }, tail: { x: 125, y: 55 } });
    expect(bounds(tailed).x + bounds(tailed).width).toBeGreaterThanOrEqual(120);
    const e = extent(tailed);
    expect(e.x + e.width).toBeGreaterThanOrEqual(120);
    expect(e.x).toBeLessThan(40);
    expect(hitShape(tailed, { x: 100, y: 51 }, 1)).toBe(true);
    expect(hitShape(badge, { x: 100, y: 51 }, 1)).toBe(false);
  });

  it('runs from the badge rim to the tip', () => {
    const t = stepTail(tailed)!;
    expect(t.a.x).toBeCloseTo(60);
    expect(t.b).toEqual({ x: 120, y: 50 });
    expect(t.width).toBeGreaterThan(1);
    expect(stepTail(badge)).toBeNull();
  });

  it('round-trips and drops a broken tail', () => {
    const doc = addShape(emptyDoc(100, 100), tailed);
    expect(parseDoc(serialize(doc), 100, 100).shapes[0]).toEqual(tailed);
    const broken = JSON.parse(serialize(doc));
    broken.shapes[0].tail = { x: 'a' };
    expect(parseDoc(JSON.stringify(broken), 100, 100).shapes[0]).toEqual(badge);
  });
});
