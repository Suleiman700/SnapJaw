import { isArrowHead } from './arrow';
import { clamp, strengthRange } from './slider';
import { DEFAULT_STRENGTH, HIGHLIGHTER_FACTOR } from './style';
import { SHAPE_KINDS, type Box, type Doc, type Handle, type Point, type Shape, type Style } from './types';

export type BoxShape = Extract<Shape, { box: Box }>;
export type SegmentShape = Extract<Shape, { a: Point }>;
export type StrokeShape = Extract<Shape, { points: Point[] }>;

export const hasBox = (s: Shape): s is BoxShape => 'box' in s;
export const isSegment = (s: Shape): s is SegmentShape => 'a' in s;
export const isStroke = (s: Shape): s is StrokeShape => 'points' in s;

/** Step badge radius for a text size. */
export const stepRadius = (fontSize: number): number => Math.round(fontSize * 0.75);

export function emptyDoc(width: number, height: number): Doc {
  return { version: 1, width, height, shapes: [], scale: null, crop: null, background: null, padding: 0 };
}

export function boxFromPoints(a: Point, b: Point): Box {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

export function grow(b: Box, d: number): Box {
  return { x: b.x - d, y: b.y - d, width: b.width + 2 * d, height: b.height + 2 * d };
}

/** `s<n>` with n one above the highest id in use. */
export function nextId(doc: Doc): string {
  let max = 0;
  for (const s of doc.shapes) {
    const n = Number(s.id.slice(1));
    if (Number.isFinite(n) && n > max) max = n;
  }
  return `s${max + 1}`;
}

type StepShape = Extract<Shape, { kind: 'step' }>;

/** A step badge's tail as an arrow from the badge rim to its tip (`null`: none,
 *  or a tip inside the badge). Drawn in the badge colour. */
export function stepTail(s: Shape): { a: Point; b: Point; width: number } | null {
  if (s.kind !== 'step' || !s.tail) return null;
  const dx = s.tail.x - s.at.x;
  const dy = s.tail.y - s.at.y;
  const len = Math.hypot(dx, dy);
  if (len <= s.radius) return null;
  return {
    a: { x: s.at.x + (dx / len) * s.radius, y: s.at.y + (dy / len) * s.radius },
    b: s.tail,
    width: Math.max(2, Math.round(s.radius * 0.3)),
  };
}

/** `s` pointing its tail at `p`, or without a tail when `p` is inside the badge. */
export function withTail(s: StepShape, p: Point): StepShape {
  const { tail: _drop, ...rest } = s;
  return Math.hypot(p.x - s.at.x, p.y - s.at.y) > s.radius ? { ...rest, tail: p } : rest;
}

export function bounds(s: Shape): Box {
  switch (s.kind) {
    case 'arrow':
    case 'line':
      return grow(boxFromPoints(s.a, s.b), s.width / 2);
    case 'pen':
    case 'highlighter': {
      const xs = s.points.map((p) => p.x);
      const ys = s.points.map((p) => p.y);
      const box = { x: Math.min(...xs), y: Math.min(...ys), width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys) };
      return grow(box, s.width / 2);
    }
    case 'step': {
      const badge = { x: s.at.x - s.radius, y: s.at.y - s.radius, width: s.radius * 2, height: s.radius * 2 };
      const tail = stepTail(s);
      if (!tail) return badge;
      const t = grow(boxFromPoints(tail.a, tail.b), tail.width);
      const x = Math.min(badge.x, t.x);
      const y = Math.min(badge.y, t.y);
      return { x, y, width: Math.max(badge.x + badge.width, t.x + t.width) - x, height: Math.max(badge.y + badge.height, t.y + t.height) - y };
    }
    default:
      return s.box;
  }
}

export function translate(s: Shape, dx: number, dy: number): Shape {
  const move = (p: Point): Point => ({ x: p.x + dx, y: p.y + dy });
  if (isSegment(s)) return { ...s, a: move(s.a), b: move(s.b) };
  if (isStroke(s)) return { ...s, points: s.points.map(move) };
  if (s.kind === 'step') return { ...s, at: move(s.at), ...(s.tail ? { tail: move(s.tail) } : {}) };
  // Erased text is filled where its text was found: it does not move.
  if (s.kind === 'erasetext') return s;
  return { ...s, box: { ...s.box, x: s.box.x + dx, y: s.box.y + dy } };
}

/** Shapes whose box can be resized freely by its handles. */
const isArea = (s: Shape): s is Extract<Shape, { kind: 'rect' | 'ellipse' | 'blur' | 'erase' | 'spotlight' }> =>
  s.kind === 'rect' || s.kind === 'ellipse' || s.kind === 'blur' || s.kind === 'erase' || s.kind === 'spotlight';

const BOX_HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];

function boxHandle(b: Box, h: Handle): Point {
  const x = h.includes('w') ? b.x : h.includes('e') ? b.x + b.width : b.x + b.width / 2;
  const y = h.includes('n') ? b.y : h.includes('s') ? b.y + b.height : b.y + b.height / 2;
  return { x, y };
}

/** Resize handles; text and strokes only move. A step badge has one at its tail
 *  tip (on its rim when it has no tail, to pull one out). */
export function handlePoints(s: Shape): { handle: Handle; at: Point }[] {
  if (s.kind === 'step') return [{ handle: 'b', at: s.tail ?? { x: s.at.x + s.radius, y: s.at.y } }];
  if (isSegment(s)) {
    return [
      { handle: 'a', at: s.a },
      { handle: 'b', at: s.b },
    ];
  }
  if (isArea(s) || s.kind === 'image') {
    return BOX_HANDLES.map((handle) => ({ handle, at: boxHandle(s.box, handle) }));
  }
  return [];
}

/** Smallest side an image element can be resized to (image pixels). */
export const MIN_IMAGE_SIDE = 4;

type ImageShape = Extract<Shape, { kind: 'image' }>;

/** Resize an image element by a handle: the opposite corner or edge stays put
 *  and the image keeps its pixels' aspect, unless `free` (Shift). */
export function resizeImage(s: ImageShape, h: Handle, p: Point, free: boolean): ImageShape {
  if (h === 'a' || h === 'b') return s;
  const { x, y, width, height } = s.box;
  const right = x + width;
  const bottom = y + height;
  const horizontal = h.includes('w') || h.includes('e');
  const vertical = h.includes('n') || h.includes('s');
  let w = horizontal ? Math.max(MIN_IMAGE_SIDE, h.includes('w') ? right - p.x : p.x - x) : width;
  let ht = vertical ? Math.max(MIN_IMAGE_SIDE, h.includes('n') ? bottom - p.y : p.y - y) : height;
  if (!free) {
    const aspect = s.pw / s.ph;
    if (horizontal && vertical) {
      // Corners follow whichever side moved further, relative to its size.
      if (w / width >= ht / height) ht = w / aspect;
      else w = ht * aspect;
    } else if (horizontal) {
      ht = w / aspect;
    } else {
      w = ht * aspect;
    }
    if (w < MIN_IMAGE_SIDE || ht < MIN_IMAGE_SIDE) {
      const k = MIN_IMAGE_SIDE / Math.min(w, ht);
      w *= k;
      ht *= k;
    }
  }
  return {
    ...s,
    box: { x: h.includes('w') ? right - w : x, y: h.includes('n') ? bottom - ht : y, width: w, height: ht },
  };
}

/** Move handle `h` of `s` to `p`. `free` (Shift) lets image elements lose their aspect. */
export function resize(s: Shape, h: Handle, p: Point, free = false): Shape {
  if (isSegment(s)) {
    if (h === 'a') return { ...s, a: p };
    if (h === 'b') return { ...s, b: p };
    return s;
  }
  if (s.kind === 'image') return resizeImage(s, h, p, free);
  if (s.kind === 'step') return h === 'b' ? withTail(s, p) : s;
  if (!isArea(s)) return s;
  let x1 = s.box.x;
  let y1 = s.box.y;
  let x2 = s.box.x + s.box.width;
  let y2 = s.box.y + s.box.height;
  if (h.includes('w')) x1 = p.x;
  if (h.includes('e')) x2 = p.x;
  if (h.includes('n')) y1 = p.y;
  if (h.includes('s')) y2 = p.y;
  return { ...s, box: boxFromPoints({ x: x1, y: y1 }, { x: x2, y: y2 }) };
}

export const addShape = (doc: Doc, s: Shape): Doc => ({ ...doc, shapes: [...doc.shapes, s] });

export const replaceShape = (doc: Doc, s: Shape): Doc => ({
  ...doc,
  shapes: doc.shapes.map((x) => (x.id === s.id ? s : x)),
});

export const removeShape = (doc: Doc, id: string): Doc => ({
  ...doc,
  shapes: doc.shapes.filter((x) => x.id !== id),
});

export const findShape = (doc: Doc, id: string): Shape | undefined => doc.shapes.find((s) => s.id === id);

/** `b` limited to `area` and rounded to whole pixels; `null` if nothing is left. */
export function clampBox(b: Box, area: Box): Box | null {
  const x1 = Math.max(area.x, Math.round(b.x));
  const y1 = Math.max(area.y, Math.round(b.y));
  const x2 = Math.min(area.x + area.width, Math.round(b.x + b.width));
  const y2 = Math.min(area.y + area.height, Math.round(b.y + b.height));
  return x2 > x1 && y2 > y1 ? { x: x1, y: y1, width: x2 - x1, height: y2 - y1 } : null;
}

/** 1-based position among the step badges, so numbers stay consecutive. */
export function stepNumber(doc: Doc, id: string): number {
  let n = 0;
  for (const s of doc.shapes) {
    if (s.kind !== 'step') continue;
    n += 1;
    if (s.id === id) return n;
  }
  return 0;
}

export const isEmpty = (doc: Doc): boolean =>
  doc.shapes.length === 0 && doc.crop === null && doc.background === null && doc.padding === 0;

export const MAX_PADDING = 200;
export const clampPadding = (p: number): number => Math.min(MAX_PADDING, Math.max(0, Math.round(p)));

export const serialize = (doc: Doc): string => JSON.stringify(doc);

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;
const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const isPoint = (v: unknown): boolean => isObject(v) && isNum(v.x) && isNum(v.y);
const isHex = (v: unknown): v is string => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v);
const isCount = (v: unknown): v is number => Number.isInteger(v) && (v as number) > 0;
const isBox = (v: unknown): v is Box => isObject(v) && isNum(v.x) && isNum(v.y) && isNum(v.width) && isNum(v.height);

function isShape(v: unknown): v is Shape {
  if (!isObject(v) || typeof v.id !== 'string' || !SHAPE_KINDS.includes(v.kind as Shape['kind'])) return false;
  switch (v.kind) {
    case 'arrow':
    case 'line':
      return isPoint(v.a) && isPoint(v.b) && isNum(v.width);
    case 'pen':
    case 'highlighter':
      return Array.isArray(v.points) && v.points.length > 0 && v.points.every(isPoint) && isNum(v.width);
    case 'step':
      return isPoint(v.at) && isNum(v.radius);
    case 'text':
      return isBox(v.box) && typeof v.text === 'string' && isNum(v.fontSize);
    case 'erasetext':
      return isBox(v.box) && Array.isArray(v.spots);
    case 'image':
      return isBox(v.box) && isCount(v.part) && isCount(v.pw) && isCount(v.ph) && isNum(v.scale) && v.scale > 0;
    default:
      return isBox(v.box);
  }
}

const isSpot = (v: unknown): boolean => isBox(v) && isHex((v as { color?: unknown }).color);

/** A blur area's mode and strength; older documents had no limits on it. */
function normalizeBlur(s: Extract<Shape, { kind: 'blur' }>): Shape {
  const mode = s.mode === 'blur' ? 'blur' : 'pixelate';
  const block = isNum(s.block) && s.block > 0 ? clamp(Math.round(s.block), strengthRange(mode)) : DEFAULT_STRENGTH;
  return { ...s, mode, block };
}

/** Drop an unknown arrow head (drawn as plain), a broken step tail, broken
 *  erase colours and text spots; limit blur strengths. */
function normalize(s: Shape): Shape {
  if (s.kind === 'blur') return normalizeBlur(s);
  if (s.kind === 'erase') return { ...s, color: isHex(s.color) ? s.color : null };
  if (s.kind === 'erasetext') return { ...s, spots: s.spots.filter(isSpot) };
  if (s.kind === 'step' && s.tail !== undefined && !isPoint(s.tail)) {
    const { tail: _drop, ...rest } = s;
    return rest;
  }
  if (s.kind !== 'arrow' || s.head === undefined || isArrowHead(s.head)) return s;
  const { head: _drop, ...rest } = s;
  return rest;
}

/** A stored document for an image of `width`×`height`; anything unusable gives an empty one.
 *  Documents from before the canvas settings load with a transparent, unpadded canvas;
 *  from before added captures, with an unknown pixel density. */
export function parseDoc(json: string | null, width: number, height: number): Doc {
  if (!json) return emptyDoc(width, height);
  try {
    const v: unknown = JSON.parse(json);
    if (isObject(v) && v.version === 1 && v.width === width && v.height === height && Array.isArray(v.shapes)) {
      return {
        version: 1,
        width,
        height,
        shapes: v.shapes.filter(isShape).map(normalize),
        scale: isNum(v.scale) && v.scale > 0 ? v.scale : null,
        crop: isBox(v.crop) ? v.crop : null,
        background: isHex(v.background) ? v.background : null,
        padding: isNum(v.padding) ? clampPadding(v.padding) : 0,
      };
    }
  } catch {
    // fall through
  }
  return emptyDoc(width, height);
}

/** The parts of a style change that apply to `s`. Text boxes are re-measured by the caller. */
export function applyStyle(s: Shape, patch: Partial<Style>): Shape {
  switch (s.kind) {
    case 'arrow': {
      const head = patch.arrow ?? s.head;
      return { ...s, color: patch.color ?? s.color, width: patch.width ?? s.width, ...(head ? { head } : {}) };
    }
    case 'line':
    case 'pen':
    case 'highlighter':
      return { ...s, color: patch.color ?? s.color, width: patch.width ?? s.width };
    case 'rect':
    case 'ellipse':
      return { ...s, color: patch.color ?? s.color, width: patch.width ?? s.width, fill: patch.fill ?? s.fill };
    case 'text':
      return { ...s, color: patch.color ?? s.color, fontSize: patch.fontSize ?? s.fontSize };
    case 'step':
      return {
        ...s,
        color: patch.color ?? s.color,
        radius: patch.fontSize === undefined ? s.radius : stepRadius(patch.fontSize),
      };
    case 'blur': {
      const mode = patch.effect === 'blur' || patch.effect === 'pixelate' ? patch.effect : s.mode;
      const strength = mode === 'blur' ? patch.blurRadius : patch.pixelSize;
      return { ...s, mode, block: clamp(Math.round(strength ?? s.block), strengthRange(mode)) };
    }
    case 'erase':
      return patch.eraseFill === undefined ? s : { ...s, color: patch.eraseFill };
    case 'erasetext':
    case 'spotlight':
    case 'image':
      return s;
  }
}

/** `style` with the values of `s`, so the controls show the selected shape. */
export function styleFrom(s: Shape, style: Style): Style {
  switch (s.kind) {
    case 'arrow':
      return { ...style, color: s.color, width: s.width, arrow: s.head ?? 'plain' };
    case 'line':
    case 'pen':
      return { ...style, color: s.color, width: s.width };
    case 'highlighter':
      return { ...style, color: s.color, width: Math.max(1, Math.round(s.width / HIGHLIGHTER_FACTOR)) };
    case 'rect':
    case 'ellipse':
      return { ...style, color: s.color, width: s.width, fill: s.fill };
    case 'text':
      return { ...style, color: s.color, fontSize: s.fontSize };
    case 'step':
      return { ...style, color: s.color, fontSize: Math.round(s.radius / 0.75) };
    case 'blur':
      return { ...style, effect: s.mode, ...(s.mode === 'blur' ? { blurRadius: s.block } : { pixelSize: s.block }) };
    case 'erase':
      return { ...style, effect: 'erase', eraseFill: s.color };
    case 'erasetext':
      return { ...style, effect: 'eraseText' };
    case 'spotlight':
    case 'image':
      return style;
  }
}
