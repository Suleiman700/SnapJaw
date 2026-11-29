// The editor's vector document. Coordinates are image pixels of the capture;
// annotations and added captures may sit outside it (negative, or past
// width/height) and grow the canvas.
// `Doc` is what the history stores as `annotations` (JSON) for re-editing.

import type { ArrowHead } from './arrow';

export interface Point {
  x: number;
  y: number;
}

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Tool =
  | 'select'
  | 'arrow'
  | 'line'
  | 'rect'
  | 'ellipse'
  | 'pen'
  | 'highlighter'
  | 'text'
  | 'step'
  | 'blur'
  | 'spotlight'
  | 'crop'
  | 'picker';

export const TOOLS: Tool[] = [
  'select',
  'arrow',
  'line',
  'rect',
  'ellipse',
  'pen',
  'highlighter',
  'text',
  'step',
  'blur',
  'spotlight',
  'crop',
  'picker',
];

export type BlurMode = 'blur' | 'pixelate';
/** What the effects tool draws: a blur or pixelate area, an erased area (filled
 *  with the colour around it), or erased text (each piece of text filled). */
export type EffectMode = BlurMode | 'erase' | 'eraseText';

/** A filled spot of erased text, in image pixels. */
export interface Spot extends Box {
  color: string;
}

export interface Style {
  color: string;
  /** Stroke width in image pixels. */
  width: number;
  /** Text size in image pixels; also sizes step badges. */
  fontSize: number;
  fill: boolean;
  effect: EffectMode;
  /** Blur strength (image pixels) of new blur areas. */
  blurRadius: number;
  /** Pixel block size (image pixels) of new pixelate areas. */
  pixelSize: number;
  /** Fill of new erase areas; `null` = the colour around the area. */
  eraseFill: string | null;
  arrow: ArrowHead;
}

export type Shape =
  /** `head` (arrows only): absent in documents from before head styles = 'plain'. */
  | { id: string; kind: 'arrow' | 'line'; a: Point; b: Point; color: string; width: number; head?: ArrowHead }
  | { id: string; kind: 'rect' | 'ellipse'; box: Box; color: string; width: number; fill: boolean }
  | { id: string; kind: 'pen' | 'highlighter'; points: Point[]; color: string; width: number }
  | { id: string; kind: 'text'; box: Box; text: string; color: string; fontSize: number }
  /** `tail`: optional pointer tip; the badge points at it with an arrow. */
  | { id: string; kind: 'step'; at: Point; color: string; radius: number; tail?: Point }
  /** `block`: the strength in image pixels (blur radius or pixel size). */
  | { id: string; kind: 'blur'; box: Box; mode: BlurMode; block: number }
  /** Filled with `color`, or with the colour around it in the capture (`null`). */
  | { id: string; kind: 'erase'; box: Box; color: string | null }
  /** The text found in `box` when it was drawn, each piece filled with the
   *  colour around it (kept, so reopening needs no text recognition). */
  | { id: string; kind: 'erasetext'; box: Box; spots: Spot[] }
  | { id: string; kind: 'spotlight'; box: Box }
  /** A capture added to this one ("Add capture"): `part` names its pixels (the
   *  history stores them next to the capture); `pw`×`ph` is its pixel size and
   *  `scale` its pixels per image pixel at natural size (mixed pixel densities). */
  | { id: string; kind: 'image'; box: Box; part: number; pw: number; ph: number; scale: number };

export type ShapeKind = Shape['kind'];

export const SHAPE_KINDS: ShapeKind[] = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step', 'blur', 'erase', 'erasetext', 'spotlight', 'image'];

export interface Doc {
  version: 1;
  width: number;
  height: number;
  /** Bottom to top; image elements are always drawn below the annotations. */
  shapes: Shape[];
  /** The capture's pixels per desktop unit, when known (sizes added captures). */
  scale: number | null;
  /** Output area; `null` = the whole canvas. May reach outside the image. */
  crop: Box | null;
  /** Fill of the canvas around the image (`#rrggbb`); `null` = transparent. */
  background: string | null;
  /** Uniform space around the image, in image pixels (0–200). */
  padding: number;
}

export type Handle = 'a' | 'b' | 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';
