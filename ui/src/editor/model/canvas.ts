// The output canvas: the image and any captures added to it, grown to hold
// annotations drawn outside them and any padding. Everything here is in image
// pixels (flattening multiplies by `outputScale`, so every capture keeps its
// native resolution); outside the image coordinates are negative or past
// width/height.

import type { Box, Doc, Point, Shape } from './types';
import { arrowShape } from './arrow';
import { boxFromPoints, clampBox, clampPadding, grow, stepTail } from './shapes';

/** Space kept past an annotation that sticks out of the image. */
export const CANVAS_MARGIN = 8;
/** How far the canvas may grow past the image on each side (keeps it drawable). */
export const CANVAS_LIMIT = 4000;

export const imageBox = (doc: Doc): Box => ({ x: 0, y: 0, width: doc.width, height: doc.height });

/** The capture plus every capture added to it: everything with pixels. */
export function pixelsBox(doc: Doc): Box {
  let box = imageBox(doc);
  for (const s of doc.shapes) if (s.kind === 'image') box = union(box, s.box);
  return box;
}

/** Output pixels per image pixel: the highest pixel density among the capture
 *  and the captures added to it, so none of them loses pixels. */
export function outputScale(doc: Doc): number {
  let scale = 1;
  for (const s of doc.shapes) if (s.kind === 'image' && s.scale > scale) scale = s.scale;
  return Math.round(scale * 1000) / 1000;
}

function pointsBox(points: Point[]): Box {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

export function union(a: Box, b: Box): Box {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, width: Math.max(a.x + a.width, b.x + b.width) - x, height: Math.max(a.y + a.height, b.y + b.height) - y };
}

/** Everything a shape covers: strokes, arrow heads, badge rims, text, areas. */
export function extent(s: Shape): Box {
  switch (s.kind) {
    case 'arrow': {
      const g = arrowShape(s.a, s.b, s.width, s.head ?? 'plain');
      const parts = [...g.strokes.map((line) => grow(pointsBox(line), s.width / 2)), ...g.fills.map(pointsBox)];
      return parts.reduce(union);
    }
    case 'line':
      return grow(boxFromPoints(s.a, s.b), s.width / 2);
    case 'pen':
    case 'highlighter':
      return grow(pointsBox(s.points), s.width / 2);
    case 'rect':
    case 'ellipse':
      return s.fill ? s.box : grow(s.box, s.width / 2);
    case 'step': {
      const r = s.radius + Math.max(1, s.radius * 0.12) / 2;
      const badge = { x: s.at.x - r, y: s.at.y - r, width: 2 * r, height: 2 * r };
      const tail = stepTail(s);
      return tail ? union(badge, extent({ id: s.id, kind: 'arrow', a: tail.a, b: tail.b, color: s.color, width: tail.width })) : badge;
    }
    case 'text':
      // Measured when committed: covers every line at its font size.
      return s.box;
    case 'image':
      return s.box;
    case 'blur':
    case 'erase':
    case 'erasetext':
    case 'spotlight':
      // Blur has no source pixels outside the image: there it shows the
      // canvas background (drawing clamps it to the image).
      return s.box;
  }
}

/** The canvas before cropping: the (padded) capture and added captures, grown
 *  on each side an annotation sticks out of, plus a margin; whole pixels. */
export function canvasBox(doc: Doc): Box {
  const pad = clampPadding(doc.padding);
  const pixels = pixelsBox(doc);
  const base = grow(pixels, pad);
  let x1 = base.x;
  let y1 = base.y;
  let x2 = base.x + base.width;
  let y2 = base.y + base.height;
  for (const s of doc.shapes) {
    if (s.kind === 'image') continue;
    const e = extent(s);
    if (e.x < x1) x1 = e.x - CANVAS_MARGIN;
    if (e.y < y1) y1 = e.y - CANVAS_MARGIN;
    if (e.x + e.width > x2) x2 = e.x + e.width + CANVAS_MARGIN;
    if (e.y + e.height > y2) y2 = e.y + e.height + CANVAS_MARGIN;
  }
  x1 = Math.max(Math.min(base.x, pixels.x - CANVAS_LIMIT), Math.floor(x1));
  y1 = Math.max(Math.min(base.y, pixels.y - CANVAS_LIMIT), Math.floor(y1));
  x2 = Math.min(Math.max(base.x + base.width, pixels.x + pixels.width + CANVAS_LIMIT), Math.ceil(x2));
  y2 = Math.min(Math.max(base.y + base.height, pixels.y + pixels.height + CANVAS_LIMIT), Math.ceil(y2));
  return { x: x1, y: y1, width: x2 - x1, height: y2 - y1 };
}

/** What Copy, Save and Pin produce: the crop, else the whole canvas. */
export const outputBox = (doc: Doc): Box => doc.crop ?? canvasBox(doc);

/** Crop to `crop`, kept inside the canvas and rounded; `null` resets it. */
export const setCrop = (doc: Doc, crop: Box | null): Doc => ({ ...doc, crop: crop && clampBox(crop, canvasBox({ ...doc, crop: null })) });

export const setBackground = (doc: Doc, background: string | null): Doc => ({ ...doc, background });

export const setPadding = (doc: Doc, padding: number): Doc => ({ ...doc, padding: clampPadding(padding) });

export interface FlattenPlan {
  /** Output size in output pixels. */
  width: number;
  height: number;
  /** Add to image coordinates, then multiply by `scale`, to get output pixels. */
  offsetX: number;
  offsetY: number;
  /** Output pixels per image pixel (`outputScale`). */
  scale: number;
  /** Fill behind the image; `null` = transparent. */
  background: string | null;
}

export function flattenPlan(doc: Doc): FlattenPlan {
  const out = outputBox(doc);
  const scale = outputScale(doc);
  return {
    width: Math.max(1, Math.round(out.width * scale)),
    height: Math.max(1, Math.round(out.height * scale)),
    offsetX: 0 - out.x,
    offsetY: 0 - out.y,
    scale,
    background: doc.background,
  };
}
