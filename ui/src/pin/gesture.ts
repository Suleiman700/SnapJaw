// Pure helpers for the pin window: wheel zoom, drag threshold, opacity.

/** Pointer travel (CSS px) before a press becomes a window drag; shorter is a click. */
export const DRAG_SLOP = 3;
/** Zoom factor per wheel pixel (exponential, so in and out feel the same). */
export const WHEEL_STEP = 0.0015;
export const MIN_OPACITY = 0.2;

/** The zoom after one wheel event. `deltaMode` 1 = lines, 2 = pages. */
export function nextZoom(zoom: number, deltaY: number, deltaMode: number): number {
  const px = deltaMode === 1 ? deltaY * 16 : deltaMode === 2 ? deltaY * 400 : deltaY;
  return zoom * Math.exp(-px * WHEEL_STEP);
}

export function movedBeyond(a: { x: number; y: number }, b: { x: number; y: number }, slop = DRAG_SLOP): boolean {
  return Math.abs(b.x - a.x) > slop || Math.abs(b.y - a.y) > slop;
}

/** Slider percent (any number) → opacity in [MIN_OPACITY, 1]. */
export function opacityFromPercent(percent: number): number {
  if (!Number.isFinite(percent)) return 1;
  return Math.min(1, Math.max(MIN_OPACITY, percent / 100));
}
