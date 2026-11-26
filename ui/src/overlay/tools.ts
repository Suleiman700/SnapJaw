// Pure helpers for the overlay tools (phase 2): colour picker and ruler.

import type { ColorFormat, Units } from './types';

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface CssPoint {
  x: number;
  y: number;
}

const hex2 = (n: number) => n.toString(16).toUpperCase().padStart(2, '0');

/** Same text as `snapjaw_core::color::Rgb::format` (what gets copied). */
export function formatColor(c: Rgb, format: ColorFormat): string {
  return format === 'hex' ? `#${hex2(c.r)}${hex2(c.g)}${hex2(c.b)}` : `rgb(${c.r}, ${c.g}, ${c.b})`;
}

export const otherFormat = (f: ColorFormat): ColorFormat => (f === 'hex' ? 'rgb' : 'hex');

/** Frame-image pixel under a CSS point, clamped into the image. */
export function imagePixel(p: CssPoint, imagePerCss: number, width: number, height: number): CssPoint {
  const clamp = (v: number, max: number) => Math.min(Math.max(Math.floor(v), 0), max - 1);
  return { x: clamp(p.x * imagePerCss, width), y: clamp(p.y * imagePerCss, height) };
}

/** With Shift, keep the drag horizontal or vertical (the longer direction wins). */
export function constrain(a: CssPoint, b: CssPoint, shift: boolean): CssPoint {
  if (!shift) return b;
  return Math.abs(b.x - a.x) >= Math.abs(b.y - a.y) ? { x: b.x, y: a.y } : { x: a.x, y: b.y };
}

export interface Measure {
  width: number;
  height: number;
  length: number;
}

/** Size of the box spanned by `a`–`b` and the length of the line, in units of `perCss` per CSS pixel. */
export function measure(a: CssPoint, b: CssPoint, perCss: number): Measure {
  const width = Math.abs(b.x - a.x) * perCss;
  const height = Math.abs(b.y - a.y) * perCss;
  return { width, height, length: Math.hypot(width, height) };
}

const fmt = (m: Measure, unit: string) =>
  `${Math.round(m.width)} × ${Math.round(m.height)} ${unit} · ${Math.round(m.length)} ${unit}`;

/**
 * Ruler label lines. Pixels are frame (physical) pixels; on macOS, where one CSS
 * pixel is one point, a second line gives points.
 */
export function rulerLabels(a: CssPoint, b: CssPoint, imagePerCss: number, units: Units): string[] {
  const lines = [fmt(measure(a, b, imagePerCss), 'px')];
  if (units === 'points') lines.push(fmt(measure(a, b, 1), 'pt'));
  return lines;
}
