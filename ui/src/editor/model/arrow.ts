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
