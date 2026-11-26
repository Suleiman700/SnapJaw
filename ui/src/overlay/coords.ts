// Overlay CSS pixels <-> desktop units (see app/src/coords.rs). On macOS one CSS
// pixel is one point; elsewhere it is devicePixelRatio physical pixels.

import type { Rect, Units } from './types';

export interface Frame {
  originX: number;
  originY: number;
  unitsPerCss: number;
}

export interface Point {
  x: number;
  y: number;
}

export function unitsPerCss(units: Units, devicePixelRatio: number): number {
  return units === 'points' ? 1 : devicePixelRatio;
}

export function cssToDesktop(f: Frame, cssX: number, cssY: number): Point {
  return {
    x: Math.round(f.originX + cssX * f.unitsPerCss),
    y: Math.round(f.originY + cssY * f.unitsPerCss),
  };
}

export function desktopRectToCss(f: Frame, r: Rect): Rect {
  return {
    x: (r.x - f.originX) / f.unitsPerCss,
    y: (r.y - f.originY) / f.unitsPerCss,
    width: r.width / f.unitsPerCss,
    height: r.height / f.unitsPerCss,
  };
}

export function rectFromPoints(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

export function contains(r: Rect, p: Point): boolean {
  return p.x >= r.x && p.x < r.x + r.width && p.y >= r.y && p.y < r.y + r.height;
}

/** Front-to-back list: the first hit is the frontmost. */
export function hit<T extends Rect>(rects: T[], p: Point): T | undefined {
  return rects.find((r) => contains(r, p));
}
