import type { Box, Doc, Handle, Point, Shape } from './types';
import { grow, handlePoints, stepTail } from './shapes';

export function distToSegment(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

export const inBox = (b: Box, p: Point): boolean =>
  p.x >= b.x && p.x <= b.x + b.width && p.y >= b.y && p.y <= b.y + b.height;

export function hitShape(s: Shape, p: Point, tol: number): boolean {
  switch (s.kind) {
    case 'arrow':
      // A fat arrow's body is about twice the stroke wide.
      return distToSegment(p, s.a, s.b) <= tol + (s.head === 'fat' ? s.width : s.width / 2);
    case 'line':
      return distToSegment(p, s.a, s.b) <= tol + s.width / 2;
    case 'pen':
    case 'highlighter': {
      const reach = tol + s.width / 2;
      if (s.points.length === 1) return Math.hypot(p.x - s.points[0].x, p.y - s.points[0].y) <= reach;
      for (let i = 1; i < s.points.length; i += 1) {
        if (distToSegment(p, s.points[i - 1], s.points[i]) <= reach) return true;
      }
      return false;
    }
    case 'rect': {
      if (s.fill) return inBox(grow(s.box, tol), p);
      const reach = tol + s.width / 2;
      const inner = grow(s.box, -reach);
      const inside = inner.width > 0 && inner.height > 0 && inBox(inner, p);
      return inBox(grow(s.box, reach), p) && !inside;
    }
    case 'ellipse': {
      const rx = s.box.width / 2;
      const ry = s.box.height / 2;
      const reach = tol + s.width / 2;
      if (rx === 0 || ry === 0) {
        const a = { x: s.box.x, y: s.box.y };
        const b = { x: s.box.x + s.box.width, y: s.box.y + s.box.height };
        return distToSegment(p, a, b) <= reach;
      }
      const d = Math.hypot((p.x - s.box.x - rx) / rx, (p.y - s.box.y - ry) / ry);
      if (s.fill && d <= 1) return true;
      return Math.abs(d - 1) * Math.min(rx, ry) <= reach;
    }
    case 'step': {
      if (Math.hypot(p.x - s.at.x, p.y - s.at.y) <= s.radius + tol) return true;
      const tail = stepTail(s);
      return tail !== null && distToSegment(p, tail.a, tail.b) <= tol + tail.width;
    }
    default:
      return inBox(grow(s.box, tol), p);
  }
}

/** Id of the topmost shape under `p`. Image elements are drawn below every
 *  annotation, so annotations are tried first. */
export function hitTest(doc: Doc, p: Point, tol: number): string | null {
  for (const images of [false, true]) {
    for (let i = doc.shapes.length - 1; i >= 0; i -= 1) {
      const s = doc.shapes[i];
      if ((s.kind === 'image') === images && hitShape(s, p, tol)) return s.id;
    }
  }
  return null;
}

export function handleHit(s: Shape, p: Point, tol: number): Handle | null {
  for (const { handle, at } of handlePoints(s)) {
    if (Math.abs(p.x - at.x) <= tol && Math.abs(p.y - at.y) <= tol) return handle;
  }
  return null;
}
