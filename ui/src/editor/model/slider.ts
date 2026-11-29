// Size sliders (stroke width, text size): a squared track so thin strokes get
// most of the travel, and `[` / `]` steps that grow with the size.

export interface Range {
  min: number;
  max: number;
}

/** Stroke width in image pixels. */
export const WIDTH_RANGE: Range = { min: 1, max: 64 };
/** Text size in image pixels (also sizes step badges). */
export const FONT_RANGE: Range = { min: 10, max: 96 };
/** Pixel block size of pixelate areas, at native resolution. */
export const PIXEL_RANGE: Range = { min: 4, max: 64 };
/** Strength of blur areas, at native resolution. */
export const BLUR_RANGE: Range = { min: 2, max: 48 };
export const strengthRange = (mode: 'blur' | 'pixelate'): Range => (mode === 'blur' ? BLUR_RANGE : PIXEL_RANGE);
/** Positions on a slider track: 0…SLIDER_STEPS. */
export const SLIDER_STEPS = 1000;

export const clamp = (v: number, r: Range): number => Math.min(r.max, Math.max(r.min, v));

export function toSlider(value: number, r: Range): number {
  const t = (clamp(value, r) - r.min) / (r.max - r.min);
  return Math.round(Math.sqrt(t) * SLIDER_STEPS);
}

export function fromSlider(pos: number, r: Range): number {
  const t = Math.min(1, Math.max(0, pos / SLIDER_STEPS));
  return Math.round(r.min + (r.max - r.min) * t * t);
}

const stepAt = (v: number): number => (v < 8 ? 1 : v < 16 ? 2 : v < 32 ? 4 : 8);

/** One `]` (dir 1) or `[` (dir -1) step; values outside the range snap onto it. */
export function stepValue(value: number, dir: 1 | -1, r: Range): number {
  const v = Math.round(value);
  if (v < r.min || v > r.max) return clamp(v, r);
  return clamp(dir > 0 ? v + stepAt(v) : v - stepAt(v - 1), r);
}
