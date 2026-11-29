// Captures added to the document ("Add capture"): image elements placed right
// of the existing content, drawn below every annotation, and flattened at the
// highest pixel density among all captures.

import type { Box, Doc, Shape } from './types';
import { extent, pixelsBox, union, type FlattenPlan } from './canvas';
import { nextId } from './shapes';

export { outputScale, pixelsBox } from './canvas';
export { resizeImage } from './shapes';

export type ImageShape = Extract<Shape, { kind: 'image' }>;

/** Space between the existing content and an added capture (image pixels). */
export const IMAGE_GAP = 24;

export const isImage = (s: Shape): s is ImageShape => s.kind === 'image';

/** The capture, added captures and every annotation (no padding or margin). */
export function contentBox(doc: Doc): Box {
  return doc.shapes.reduce((box, s) => union(box, extent(s)), pixelsBox(doc));
}

/** Add part `part` (`pw`×`ph` pixels at `partScale` pixels per desktop unit) to
 *  the right of the content, top-aligned, at its natural size: a capture of
 *  another pixel density is scaled to match the capture's (`doc.scale`). It goes
 *  above earlier images and below every annotation. */
export function addImage(doc: Doc, part: number, pw: number, ph: number, partScale: number | null): { doc: Doc; id: string } {
  const scale = doc.scale && partScale ? partScale / doc.scale : 1;
  const content = contentBox(doc);
  const shape: ImageShape = {
    id: nextId(doc),
    kind: 'image',
    box: { x: Math.ceil(content.x + content.width) + IMAGE_GAP, y: Math.floor(content.y), width: pw / scale, height: ph / scale },
    part,
    pw,
    ph,
    scale,
  };
  let at = 0;
  doc.shapes.forEach((s, i) => {
    if (isImage(s)) at = i + 1;
  });
  return { doc: { ...doc, shapes: [...doc.shapes.slice(0, at), shape, ...doc.shapes.slice(at)] }, id: shape.id };
}

/** Parts the document shows (the history keeps only these). */
export const partsInUse = (doc: Doc): number[] => [...new Set(doc.shapes.filter(isImage).map((s) => s.part))].sort((a, b) => a - b);

/** `doc` without image elements whose pixels are not `available` (a missing file). */
export function keepParts(doc: Doc, available: ReadonlySet<number>): Doc {
  const shapes = doc.shapes.filter((s) => !isImage(s) || available.has(s.part));
  return shapes.length === doc.shapes.length ? doc : { ...doc, shapes };
}

/** One `drawImage` of the flattened output, in output pixels. */
export interface Blit {
  /** `'base'`: the capture; a number: that part. */
  source: 'base' | number;
  x: number;
  y: number;
  width: number;
  height: number;
  /** Interpolate; off for 1:1 and whole-number upscales (pixels are repeated). */
  smooth: boolean;
}

const whole = (v: number) => Math.abs(v - Math.round(v)) < 1e-6 && Math.round(v) >= 1;

/** The capture, then every added capture in order, snapped to whole output pixels. */
export function blits(doc: Doc, plan: FlattenPlan): Blit[] {
  const place = (source: Blit['source'], b: Box, pw: number, ph: number): Blit => {
    const x = Math.round((b.x + plan.offsetX) * plan.scale);
    const y = Math.round((b.y + plan.offsetY) * plan.scale);
    const width = Math.max(1, Math.round((b.x + b.width + plan.offsetX) * plan.scale) - x);
    const height = Math.max(1, Math.round((b.y + b.height + plan.offsetY) * plan.scale) - y);
    return { source, x, y, width, height, smooth: !(whole(width / pw) && whole(height / ph)) };
  };
  return [
    place('base', { x: 0, y: 0, width: doc.width, height: doc.height }, doc.width, doc.height),
    ...doc.shapes.filter(isImage).map((s) => place(s.part, s.box, s.pw, s.ph)),
  ];
}
