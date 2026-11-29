// Canvas 2D drawing of the annotation document (no drawing library). Shapes are
// drawn in image coordinates: the caller sets the transform (zoom/pan on screen,
// identity when flattening).

import type { BlurMode, Box, Doc, Point, Shape } from './model/types';
import { arrowShape, type ArrowHead } from './model/arrow';
import { canvasBox, imageBox, pixelsBox } from './model/canvas';
import { bounds, clampBox, handlePoints, stepNumber, stepTail } from './model/shapes';
import { FONT_FAMILY, LINE_HEIGHT, fontFor } from './model/style';
import { toScreen, type View } from './model/viewport';

export const SPOTLIGHT_DIM = 'rgba(0, 0, 0, 0.55)';
export const CROP_SHADE = 'rgba(0, 0, 0, 0.6)';
export const SELECTION = '#1f7aff';

type BlurShape = Extract<Shape, { kind: 'blur' }>;
type EraseShape = Extract<Shape, { kind: 'erase' | 'erasetext' }>;

/** The capture's pixels and those of the captures added to it, by part number. */
export interface Pixels {
  base: CanvasImageSource;
  parts: ReadonlyMap<number, CanvasImageSource>;
  /** The capture's colour around an area (erase areas with an automatic fill). */
  autoFill?: (box: Box) => string;
}

/** Erase fills without a known surrounding colour. */
const FALLBACK_FILL = '#ffffff';

/** The capture, then every added capture (image elements), in image coordinates.
 *  Image elements are drawn here, below every annotation. */
export function drawPixels(ctx: CanvasRenderingContext2D, pixels: Pixels, doc: Doc): void {
  ctx.drawImage(pixels.base, 0, 0);
  for (const s of doc.shapes) {
    if (s.kind !== 'image') continue;
    const source = pixels.parts.get(s.part);
    if (source) ctx.drawImage(source, s.box.x, s.box.y, s.box.width, s.box.height);
  }
}

export function intersect(a: Box, b: Box): Box | null {
  const x1 = Math.max(a.x, b.x);
  const y1 = Math.max(a.y, b.y);
  const x2 = Math.min(a.x + a.width, b.x + b.width);
  const y2 = Math.min(a.y + a.height, b.y + b.height);
  return x2 > x1 && y2 > y1 ? { x: x1, y: y1, width: x2 - x1, height: y2 - y1 } : null;
}

/** `outer` minus the union of `holes`, as non-overlapping rectangles (grid cells). */
export function complementRects(outer: Box, holes: Box[]): Box[] {
  const hs = holes.map((h) => intersect(h, outer)).filter((h): h is Box => h !== null);
  if (hs.length === 0) return [outer];
  const xs = [...new Set([outer.x, outer.x + outer.width, ...hs.flatMap((h) => [h.x, h.x + h.width])])].sort((a, b) => a - b);
  const ys = [...new Set([outer.y, outer.y + outer.height, ...hs.flatMap((h) => [h.y, h.y + h.height])])].sort((a, b) => a - b);
  const out: Box[] = [];
  for (let j = 0; j + 1 < ys.length; j += 1) {
    for (let i = 0; i + 1 < xs.length; i += 1) {
      const cx = (xs[i] + xs[i + 1]) / 2;
      const cy = (ys[j] + ys[j + 1]) / 2;
      const covered = hs.some((h) => cx > h.x && cx < h.x + h.width && cy > h.y && cy < h.y + h.height);
      if (!covered) out.push({ x: xs[i], y: ys[j], width: xs[i + 1] - xs[i], height: ys[j + 1] - ys[j] });
    }
  }
  return out;
}

/** Downscale size for a blur/pixelate area; `smooth` = bilinear upscale (blur). */
export function blurPlan(box: Box, block: number, mode: BlurMode): { sw: number; sh: number; smooth: boolean } {
  return {
    sw: Math.max(1, Math.ceil(box.width / block)),
    sh: Math.max(1, Math.ceil(box.height / block)),
    smooth: mode === 'blur',
  };
}

export interface Layers {
  /** Erase areas and erased text, in document order (drawn first: on the capture). */
  erases: EraseShape[];
  blurs: BlurShape[];
  spotlights: Box[];
  marks: Shape[];
}

export function layers(doc: Doc): Layers {
  const out: Layers = { erases: [], blurs: [], spotlights: [], marks: [] };
  for (const s of doc.shapes) {
    if (s.kind === 'erase' || s.kind === 'erasetext') out.erases.push(s);
    else if (s.kind === 'blur') out.blurs.push(s);
    else if (s.kind === 'spotlight') out.spotlights.push(s.box);
    else if (s.kind !== 'image') out.marks.push(s);
  }
  return out;
}

/** The rectangles that erase areas and erased text fill: inside the capture
 *  (whose colours they continue), in whole pixels. `autoFill` gives the colour
 *  around an area with an automatic fill. */
export function eraseFills(doc: Doc, erases: EraseShape[], autoFill: ((box: Box) => string) | undefined): { box: Box; color: string }[] {
  const image = imageBox(doc);
  const out: { box: Box; color: string }[] = [];
  for (const s of erases) {
    if (s.kind === 'erase') {
      const box = clampBox(s.box, image);
      if (box) out.push({ box, color: s.color ?? autoFill?.(s.box) ?? FALLBACK_FILL });
      continue;
    }
    for (const spot of s.spots) {
      const box = clampBox(spot, image);
      if (box) out.push({ box, color: spot.color });
    }
  }
  return out;
}

function drawErases(ctx: CanvasRenderingContext2D, pixels: Pixels, doc: Doc, erases: EraseShape[]): void {
  if (erases.length === 0) return;
  ctx.save();
  for (const f of eraseFills(doc, erases, pixels.autoFill)) {
    ctx.fillStyle = f.color;
    ctx.fillRect(f.box.x, f.box.y, f.box.width, f.box.height);
  }
  ctx.restore();
}

/** Everything in `doc` on top of the already-drawn pixels (`drawPixels`).
 *  `scratch` is a spare canvas. */
export function drawAnnotations(ctx: CanvasRenderingContext2D, pixels: Pixels, doc: Doc, scratch: HTMLCanvasElement): void {
  const { erases, blurs, spotlights, marks } = layers(doc);
  drawErases(ctx, pixels, doc, erases);
  for (const b of blurs) drawBlur(ctx, pixels, doc, b, scratch, erases);
  if (spotlights.length > 0) {
    ctx.save();
    ctx.fillStyle = SPOTLIGHT_DIM;
    // Dims the whole canvas (grown area included) outside the spotlights.
    for (const r of complementRects(canvasBox(doc), spotlights)) ctx.fillRect(r.x, r.y, r.width, r.height);
    ctx.restore();
  }
  for (const s of marks) drawMark(ctx, doc, s);
}

function drawBlur(ctx: CanvasRenderingContext2D, pixels: Pixels, doc: Doc, s: BlurShape, scratch: HTMLCanvasElement, erases: EraseShape[]): void {
  // Only the captures have pixels to blur: clamp to them (outside, the canvas
  // background shows).
  const box = intersect(s.box, pixelsBox(doc));
  if (!box) return;
  const plan = blurPlan(box, s.block, s.mode);
  scratch.width = plan.sw;
  scratch.height = plan.sh;
  const small = scratch.getContext('2d')!;
  small.imageSmoothingEnabled = true;
  small.clearRect(0, 0, plan.sw, plan.sh);
  // The pixels under the area, captures added to it and erased parts included,
  // at the small size.
  const kx = plan.sw / box.width;
  const ky = plan.sh / box.height;
  small.setTransform(kx, 0, 0, ky, -box.x * kx, -box.y * ky);
  drawPixels(small, pixels, doc);
  drawErases(small, pixels, doc, erases);
  small.setTransform(1, 0, 0, 1, 0, 0);
  ctx.save();
  ctx.imageSmoothingEnabled = plan.smooth;
  ctx.drawImage(scratch, 0, 0, plan.sw, plan.sh, box.x, box.y, box.width, box.height);
  ctx.restore();
}

function strokePath(ctx: CanvasRenderingContext2D, points: Point[]): void {
  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  if (points.length === 1) ctx.lineTo(points[0].x, points[0].y);
  for (const p of points.slice(1)) ctx.lineTo(p.x, p.y);
  ctx.stroke();
}

function drawArrow(ctx: CanvasRenderingContext2D, a: Point, b: Point, width: number, head: ArrowHead, color: string): void {
  const g = arrowShape(a, b, width, head);
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = width;
  for (const line of g.strokes) strokePath(ctx, line);
  for (const poly of g.fills) {
    ctx.beginPath();
    ctx.moveTo(poly[0].x, poly[0].y);
    for (const p of poly.slice(1)) ctx.lineTo(p.x, p.y);
    ctx.closePath();
    ctx.fill();
  }
}

function drawMark(ctx: CanvasRenderingContext2D, doc: Doc, s: Shape): void {
  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  switch (s.kind) {
    case 'line':
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      strokePath(ctx, [s.a, s.b]);
      break;
    case 'arrow':
      drawArrow(ctx, s.a, s.b, s.width, s.head ?? 'plain', s.color);
      break;
    case 'rect':
      if (s.fill) {
        ctx.fillStyle = s.color;
        ctx.fillRect(s.box.x, s.box.y, s.box.width, s.box.height);
      } else {
        ctx.strokeStyle = s.color;
        ctx.lineWidth = s.width;
        ctx.lineJoin = 'miter';
        ctx.strokeRect(s.box.x, s.box.y, s.box.width, s.box.height);
      }
      break;
    case 'ellipse': {
      const { x, y, width, height } = s.box;
      ctx.beginPath();
      ctx.ellipse(x + width / 2, y + height / 2, width / 2, height / 2, 0, 0, Math.PI * 2);
      if (s.fill) {
        ctx.fillStyle = s.color;
        ctx.fill();
      } else {
        ctx.strokeStyle = s.color;
        ctx.lineWidth = s.width;
        ctx.stroke();
      }
      break;
    }
    case 'pen':
    case 'highlighter':
      if (s.kind === 'highlighter') {
        ctx.globalAlpha = 0.4;
        ctx.globalCompositeOperation = 'multiply';
      }
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      strokePath(ctx, s.points);
      break;
    case 'text': {
      const lineHeight = s.fontSize * LINE_HEIGHT;
      ctx.fillStyle = s.color;
      ctx.font = fontFor(s.fontSize);
      ctx.textBaseline = 'top';
      s.text.split('\n').forEach((line, i) => {
        ctx.fillText(line, s.box.x, s.box.y + i * lineHeight + (lineHeight - s.fontSize) / 2);
      });
      break;
    }
    case 'step': {
      // The tail first, so the badge sits on top of where it starts.
      const tail = stepTail(s);
      if (tail) drawArrow(ctx, tail.a, tail.b, tail.width, 'plain', s.color);
      ctx.beginPath();
      ctx.arc(s.at.x, s.at.y, s.radius, 0, Math.PI * 2);
      ctx.fillStyle = s.color;
      ctx.fill();
      ctx.lineWidth = Math.max(1, s.radius * 0.12);
      ctx.strokeStyle = '#ffffff';
      ctx.stroke();
      ctx.fillStyle = '#ffffff';
      ctx.font = `700 ${Math.round(s.radius * 1.1)}px ${FONT_FAMILY}`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(String(stepNumber(doc, s.id)), s.at.x, s.at.y + s.radius * 0.05);
      break;
    }
    default:
      break; // effects and spotlights are drawn as layers
  }
  ctx.restore();
}

/** A two-tone dashed outline of an area being drawn, readable on any
 *  background (editor view only, not flattened). */
export function drawDraftOutline(ctx: CanvasRenderingContext2D, box: Box, zoom: number): void {
  ctx.save();
  ctx.lineWidth = 1 / zoom;
  ctx.setLineDash([5 / zoom, 4 / zoom]);
  ctx.strokeStyle = 'rgba(0, 0, 0, 0.7)';
  ctx.strokeRect(box.x, box.y, box.width, box.height);
  ctx.lineDashOffset = 4.5 / zoom;
  ctx.strokeStyle = '#ffffff';
  ctx.strokeRect(box.x, box.y, box.width, box.height);
  ctx.restore();
}

/** Dim everything outside `crop` and outline it (editor view only, not flattened). */
export function drawCropShade(ctx: CanvasRenderingContext2D, doc: Doc, crop: Box, zoom: number): void {
  ctx.save();
  ctx.fillStyle = CROP_SHADE;
  for (const r of complementRects(canvasBox(doc), [crop])) ctx.fillRect(r.x, r.y, r.width, r.height);
  ctx.strokeStyle = '#ffffff';
  ctx.lineWidth = 1 / zoom;
  ctx.setLineDash([6 / zoom, 4 / zoom]);
  ctx.strokeRect(crop.x, crop.y, crop.width, crop.height);
  ctx.restore();
}

/** Selection frame and handles in CSS pixels (identity × dpr transform),
 *  snapped to the pixel grid so they stay crisp at any zoom. */
export function drawSelection(ctx: CanvasRenderingContext2D, s: Shape, view: View): void {
  const b = bounds(s);
  const tl = toScreen(view, b.x, b.y);
  const br = toScreen(view, b.x + b.width, b.y + b.height);
  const snap = (v: number) => Math.round(v) + 0.5;
  const handles = handlePoints(s);
  const segment = s.kind === 'arrow' || s.kind === 'line';
  ctx.save();
  ctx.strokeStyle = SELECTION;
  ctx.lineWidth = 1;
  if (!segment) {
    // Segments show only their end handles; a frame would hide the line.
    ctx.setLineDash(handles.length ? [] : [4, 3]);
    ctx.strokeRect(snap(tl.x - 1), snap(tl.y - 1), Math.round(br.x - tl.x + 2), Math.round(br.y - tl.y + 2));
    ctx.setLineDash([]);
  }
  ctx.shadowColor = 'rgba(0, 0, 0, 0.25)';
  ctx.shadowBlur = 3;
  ctx.shadowOffsetY = 1;
  for (const { at } of handles) {
    const p = toScreen(view, at.x, at.y);
    ctx.beginPath();
    if (segment) ctx.arc(Math.round(p.x), Math.round(p.y), 5, 0, Math.PI * 2);
    else ctx.rect(snap(p.x - 4.5), snap(p.y - 4.5), 8, 8);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
    ctx.shadowColor = 'transparent';
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.25)';
  }
  ctx.restore();
}

/** Two-tone tile that stands for transparency (editor view only). */
export function checkerPattern(ctx: CanvasRenderingContext2D, cell: number, light: string, dark: string): CanvasPattern | null {
  const tile = document.createElement('canvas');
  tile.width = cell * 2;
  tile.height = cell * 2;
  const t = tile.getContext('2d')!;
  t.fillStyle = light;
  t.fillRect(0, 0, cell * 2, cell * 2);
  t.fillStyle = dark;
  t.fillRect(0, 0, cell, cell);
  t.fillRect(cell, cell, cell, cell);
  return ctx.createPattern(tile, 'repeat');
}

/** The canvas sheet under the image, in device pixels: a soft shadow, then the
 *  background colour or the transparency checkerboard. */
export function drawSheet(ctx: CanvasRenderingContext2D, rect: Box, fill: string | CanvasPattern, shadow: string, dpr: number): void {
  ctx.save();
  ctx.shadowColor = shadow;
  ctx.shadowBlur = 28 * dpr;
  ctx.shadowOffsetY = 8 * dpr;
  ctx.fillStyle = '#808080';
  ctx.fillRect(rect.x, rect.y, rect.width, rect.height);
  ctx.restore();
  ctx.save();
  ctx.fillStyle = fill;
  ctx.fillRect(rect.x, rect.y, rect.width, rect.height);
  ctx.restore();
}
