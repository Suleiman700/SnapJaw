import { describe, expect, it } from 'vitest';
import type { Shape } from './types';
import { addShape, emptyDoc } from './shapes';
import { distToSegment, handleHit, hitShape, hitTest } from './hittest';

const outline: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 100, height: 50 }, color: '#f00', width: 4, fill: false };
const filled: Shape = { ...outline, id: 's2', fill: true };
const ellipse: Shape = { id: 's3', kind: 'ellipse', box: { x: 0, y: 0, width: 100, height: 50 }, color: '#f00', width: 2, fill: false };
const line: Shape = { id: 's4', kind: 'line', a: { x: 0, y: 0 }, b: { x: 100, y: 0 }, color: '#f00', width: 4 };
const pen: Shape = { id: 's5', kind: 'pen', points: [{ x: 0, y: 0 }, { x: 0, y: 100 }, { x: 100, y: 100 }], color: '#f00', width: 2 };
const step: Shape = { id: 's6', kind: 'step', at: { x: 50, y: 50 }, color: '#f00', radius: 10 };

describe('hit-testing', () => {
  it('measures distance to a segment', () => {
    expect(distToSegment({ x: 50, y: 10 }, { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(10);
    expect(distToSegment({ x: -3, y: 4 }, { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(5);
    expect(distToSegment({ x: 3, y: 4 }, { x: 0, y: 0 }, { x: 0, y: 0 })).toBe(5);
  });

  it('outlined rectangles hit on the edge only, filled ones inside', () => {
    expect(hitShape(outline, { x: 10, y: 30 }, 2)).toBe(true);
    expect(hitShape(outline, { x: 60, y: 35 }, 2)).toBe(false);
    expect(hitShape(filled, { x: 60, y: 35 }, 2)).toBe(true);
  });

  it('ellipses hit near the outline', () => {
    expect(hitShape(ellipse, { x: 100, y: 25 }, 2)).toBe(true);
    expect(hitShape(ellipse, { x: 50, y: 25 }, 2)).toBe(false);
    expect(hitShape({ ...ellipse, fill: true }, { x: 50, y: 25 }, 2)).toBe(true);
  });

  it('lines, strokes and steps', () => {
    expect(hitShape(line, { x: 50, y: 3 }, 2)).toBe(true);
    expect(hitShape(line, { x: 50, y: 6 }, 2)).toBe(false);
    expect(hitShape(pen, { x: 50, y: 101 }, 2)).toBe(true);
    expect(hitShape(pen, { x: 50, y: 50 }, 2)).toBe(false);
    expect(hitShape(step, { x: 58, y: 50 }, 0)).toBe(true);
    expect(hitShape(step, { x: 70, y: 50 }, 2)).toBe(false);
  });

  it('returns the topmost shape', () => {
    const doc = addShape(addShape(emptyDoc(200, 200), filled), step);
    expect(hitTest(doc, { x: 50, y: 50 }, 2)).toBe('s6');
    expect(hitTest(doc, { x: 100, y: 20 }, 2)).toBe('s2');
    expect(hitTest(doc, { x: 190, y: 190 }, 2)).toBeNull();
  });

  it('finds resize handles', () => {
    expect(handleHit(outline, { x: 111, y: 61 }, 3)).toBe('se');
    expect(handleHit(outline, { x: 60, y: 9 }, 3)).toBe('n');
    expect(handleHit(outline, { x: 60, y: 35 }, 3)).toBeNull();
    expect(handleHit(line, { x: 99, y: 1 }, 3)).toBe('b');
  });
});
