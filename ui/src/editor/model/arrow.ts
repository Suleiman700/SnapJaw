// Arrow geometry, shared by drawing and by the canvas bounds.

import type { Point } from './types';

export function arrowGeometry(a: Point, b: Point, width: number): { shaftEnd: Point; head: [Point, Point, Point] } {
  const angle = Math.atan2(b.y - a.y, b.x - a.x);
  const length = Math.max(10, width * 4);
  const spread = Math.PI / 7;
  const left = { x: b.x - length * Math.cos(angle - spread), y: b.y - length * Math.sin(angle - spread) };
  const right = { x: b.x - length * Math.cos(angle + spread), y: b.y - length * Math.sin(angle + spread) };
  // Stop the shaft inside the head so its round cap does not poke through the tip.
  const back = length * Math.cos(spread) * 0.9;
  return { shaftEnd: { x: b.x - back * Math.cos(angle), y: b.y - back * Math.sin(angle) }, head: [b, left, right] };
}

export const ARROW_HEADS = ['plain', 'fat', 'double', 'none'] as const;
export type ArrowHead = (typeof ARROW_HEADS)[number];

export const isArrowHead = (v: unknown): v is ArrowHead => (ARROW_HEADS as readonly unknown[]).includes(v);

/** An arrow as round-capped stroked polylines plus filled polygons. */
export interface ArrowShape {
  strokes: Point[][];
  fills: Point[][];
}

/** A tapered body: a hair at the tail, swept-back barbs at the tip. */
function fatBody(a: Point, b: Point, width: number): Point[] {
  const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
  const u = { x: (b.x - a.x) / len, y: (b.y - a.y) / len };
  const n = { x: -u.y, y: u.x };
  const headLen = Math.min(Math.max(12, width * 5), len * 0.6);
  const headHalf = Math.max(width * 1.6, headLen * 0.55);
  const neckHalf = Math.max(1, width * 0.7);
  const tailHalf = Math.max(0.5, width * 0.15);
  const at = (d: number, side: number): Point => ({ x: b.x - u.x * d + n.x * side, y: b.y - u.y * d + n.y * side });
  return [
    at(len, tailHalf),
    at(headLen * 0.8, neckHalf),
    at(headLen, headHalf),
    b,
    at(headLen, -headHalf),
    at(headLen * 0.8, -neckHalf),
    at(len, -tailHalf),
  ];
}

export function arrowShape(a: Point, b: Point, width: number, head: ArrowHead): ArrowShape {
  switch (head) {
    case 'none':
      return { strokes: [[a, b]], fills: [] };
    case 'fat':
      return { strokes: [], fills: [fatBody(a, b, width)] };
    case 'double': {
      const end = arrowGeometry(a, b, width);
      const start = arrowGeometry(b, a, width);
      return { strokes: [[start.shaftEnd, end.shaftEnd]], fills: [end.head, start.head] };
    }
    case 'plain': {
      const g = arrowGeometry(a, b, width);
      return { strokes: [[a, g.shaftEnd]], fills: [g.head] };
    }
  }
}
