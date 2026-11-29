// The editor's vector document. Coordinates are image pixels of the capture;
// annotations may sit outside it (negative, or past width/height) and grow the canvas.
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

export interface Style {
  color: string;
  /** Stroke width in image pixels. */
  width: number;
  /** Text size in image pixels; also sizes step badges. */
  fontSize: number;
  fill: boolean;
  blurMode: BlurMode;
  arrow: ArrowHead;
}

export type Shape =
  /** `head` (arrows only): absent in documents from before head styles = 'plain'. */
  | { id: string; kind: 'arrow' | 'line'; a: Point; b: Point; color: string; width: number; head?: ArrowHead }
  | { id: string; kind: 'rect' | 'ellipse'; box: Box; color: string; width: number; fill: boolean }
  | { id: string; kind: 'pen' | 'highlighter'; points: Point[]; color: string; width: number }
  | { id: string; kind: 'text'; box: Box; text: string; color: string; fontSize: number }
  | { id: string; kind: 'step'; at: Point; color: string; radius: number }
  | { id: string; kind: 'blur'; box: Box; mode: BlurMode; block: number }
  | { id: string; kind: 'spotlight'; box: Box };

export type ShapeKind = Shape['kind'];

export const SHAPE_KINDS: ShapeKind[] = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step', 'blur', 'spotlight'];

export interface Doc {
  version: 1;
  width: number;
  height: number;
  /** Bottom to top. */
  shapes: Shape[];
  /** Output area; `null` = the whole canvas. May reach outside the image. */
  crop: Box | null;
  /** Fill of the canvas around the image (`#rrggbb`); `null` = transparent. */
  background: string | null;
  /** Uniform space around the image, in image pixels (0–200). */
  padding: number;
}

export type Handle = 'a' | 'b' | 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';
