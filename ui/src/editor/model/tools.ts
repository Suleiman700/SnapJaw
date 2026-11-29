// Pointer gestures as pure state transitions: begin → drag* → end.

import type { Box, Doc, Handle, Point, Shape, Style, Tool } from './types';
import { addShape, boxFromPoints, findShape, hasBox, isSegment, isStroke, nextId, replaceShape, resize, stepRadius, translate, withTail } from './shapes';
import { setCrop } from './canvas';
import { handleHit, hitTest } from './hittest';
import { HIGHLIGHTER_FACTOR } from './style';

export type Gesture =
  | { kind: 'idle' }
  | { kind: 'create'; start: Point; shape: Shape }
  | { kind: 'move'; start: Point; base: Shape; shape: Shape }
  | { kind: 'resize'; handle: Handle; base: Shape; shape: Shape }
  | { kind: 'crop'; start: Point; box: Box }
  /** Text tool press: the editor opens a text box at `at` on release. */
  | { kind: 'text'; at: Point; edit: string | null };

export const IDLE: Gesture = { kind: 'idle' };

/** Smaller drafts (image px) are treated as stray clicks. */
export const MIN_DRAG = 2;

export interface Begin {
  gesture: Gesture;
  selected: string | null;
  /** Set when the press itself changed the document (step badges). */
  doc?: Doc;
}

/** Resize the selected shape by a handle, or move the topmost shape under `p`. */
function grab(doc: Doc, p: Point, selected: string | null, tol: number): Begin | null {
  const current = selected ? findShape(doc, selected) : undefined;
  const handle = current ? handleHit(current, p, tol) : null;
  if (current && handle) return { gesture: { kind: 'resize', handle, base: current, shape: current }, selected };
  const id = hitTest(doc, p, tol);
  const base = id ? findShape(doc, id) : undefined;
  if (!id || !base) return null;
  return { gesture: { kind: 'move', start: p, base, shape: base }, selected: id };
}

export function begin(doc: Doc, tool: Tool, style: Style, p: Point, selected: string | null, tol: number): Begin {
  switch (tool) {
    case 'select':
      return grab(doc, p, selected, tol) ?? { gesture: IDLE, selected: null };
    case 'step': {
      // Placed on release; dragging away from the badge first gives it a tail.
      const grabbed = grab(doc, p, selected, tol);
      if (grabbed) return grabbed;
      const shape: Shape = { id: nextId(doc), kind: 'step', at: p, color: style.color, radius: stepRadius(style.fontSize) };
      return { gesture: { kind: 'create', start: p, shape }, selected: null };
    }
    case 'crop':
      return { gesture: { kind: 'crop', start: p, box: { x: p.x, y: p.y, width: 0, height: 0 } }, selected: null };
    case 'text': {
      // Opened on release: opening on press lets the press's own focus change
      // (mousedown on the canvas) blur the new box, which commits it empty.
      const id = hitTest(doc, p, tol);
      const edit = id && findShape(doc, id)?.kind === 'text' ? id : null;
      return { gesture: { kind: 'text', at: p, edit }, selected: edit };
    }
    case 'picker':
      return { gesture: IDLE, selected };
    default:
      // Drawing tools edit existing shapes too: press a shape to move it, a
      // handle of the selected shape to resize it, empty canvas to draw.
      return grab(doc, p, selected, tol) ?? { gesture: { kind: 'create', start: p, shape: draft(doc, tool, style, p) }, selected: null };
  }
}

function draft(doc: Doc, tool: Tool, style: Style, p: Point): Shape {
  const id = nextId(doc);
  const box = { x: p.x, y: p.y, width: 0, height: 0 };
  switch (tool) {
    case 'arrow':
      return { id, kind: 'arrow', a: p, b: p, color: style.color, width: style.width, head: style.arrow };
    case 'line':
      return { id, kind: 'line', a: p, b: p, color: style.color, width: style.width };
    case 'rect':
    case 'ellipse':
      return { id, kind: tool, box, color: style.color, width: style.width, fill: style.fill };
    case 'pen':
      return { id, kind: 'pen', points: [p], color: style.color, width: style.width };
    case 'highlighter':
      return { id, kind: 'highlighter', points: [p], color: style.color, width: style.width * HIGHLIGHTER_FACTOR };
    case 'blur':
      // The effects tool.
      switch (style.effect) {
        case 'erase':
          return { id, kind: 'erase', box, color: style.eraseFill };
        case 'eraseText':
          return { id, kind: 'erasetext', box, spots: [] };
        case 'blur':
          return { id, kind: 'blur', box, mode: 'blur', block: style.blurRadius };
        case 'pixelate':
          return { id, kind: 'blur', box, mode: 'pixelate', block: style.pixelSize };
      }
      break;
    case 'spotlight':
      return { id, kind: 'spotlight', box };
    default:
      throw new Error(`the ${tool} tool does not draw shapes`);
  }
}

/** Snap `p` so the line from `a` runs at a multiple of 45°. */
export function snap45(a: Point, p: Point): Point {
  const len = Math.hypot(p.x - a.x, p.y - a.y);
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(p.y - a.y, p.x - a.x) / step) * step;
  return { x: a.x + len * Math.cos(angle), y: a.y + len * Math.sin(angle) };
}

/** Corner opposite `a` for a square towards `p`. */
export function square(a: Point, p: Point): Point {
  const dx = p.x - a.x;
  const dy = p.y - a.y;
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return { x: a.x + Math.sign(dx || 1) * side, y: a.y + Math.sign(dy || 1) * side };
}

function extend(s: Shape, start: Point, p: Point, shift: boolean): Shape {
  if (isSegment(s)) return { ...s, b: shift ? snap45(start, p) : p };
  if (isStroke(s)) return { ...s, points: [...s.points, p] };
  if (s.kind === 'step') return withTail(s, p);
  if (hasBox(s)) return { ...s, box: boxFromPoints(start, shift ? square(start, p) : p) };
  return s;
}

export function drag(g: Gesture, p: Point, shift: boolean): Gesture {
  switch (g.kind) {
    case 'create':
      return { ...g, shape: extend(g.shape, g.start, p, shift) };
    case 'move':
      return { ...g, shape: translate(g.base, p.x - g.start.x, p.y - g.start.y) };
    case 'resize':
      return { ...g, shape: resize(g.base, g.handle, p, shift) };
    case 'crop':
      return { ...g, box: boxFromPoints(g.start, shift ? square(g.start, p) : p) };
    default:
      return g;
  }
}

function tooSmall(s: Shape): boolean {
  if (isSegment(s)) return Math.hypot(s.b.x - s.a.x, s.b.y - s.a.y) < MIN_DRAG;
  if (isStroke(s)) return s.points.length < 2;
  if (hasBox(s)) return s.box.width < MIN_DRAG || s.box.height < MIN_DRAG;
  return false;
}

export function end(doc: Doc, g: Gesture): { doc: Doc; selected: string | null } | null {
  switch (g.kind) {
    case 'create':
      // Erased text is added once its text has been found (`textEraseArea`).
      if (g.shape.kind === 'erasetext') return null;
      return tooSmall(g.shape) ? null : { doc: addShape(doc, g.shape), selected: g.shape.id };
    case 'move':
    case 'resize':
      return g.shape === g.base ? null : { doc: replaceShape(doc, g.shape), selected: g.shape.id };
    case 'crop':
      if (g.box.width < MIN_DRAG || g.box.height < MIN_DRAG) return null;
      return { doc: setCrop(doc, g.box), selected: null };
    default:
      return null;
  }
}

/** The document as it should look while the gesture is in progress. */
export function preview(doc: Doc, g: Gesture): Doc {
  switch (g.kind) {
    case 'create':
      return addShape(doc, g.shape);
    case 'move':
    case 'resize':
      return replaceShape(doc, g.shape);
    default:
      return doc;
  }
}

/** The area of an effect or spotlight being drawn, outlined while dragging: the
 *  effect alone can be invisible (a blur over a flat area). */
export function draftOutline(g: Gesture): Box | null {
  if (g.kind !== 'create') return null;
  const k = g.shape.kind;
  return k === 'blur' || k === 'erase' || k === 'erasetext' || k === 'spotlight' ? g.shape.box : null;
}

/** The area an "Erase text" drag ends with (`null`: another gesture, or a stray click). */
export function textEraseArea(g: Gesture): Box | null {
  if (g.kind !== 'create' || g.shape.kind !== 'erasetext' || tooSmall(g.shape)) return null;
  return g.shape.box;
}
