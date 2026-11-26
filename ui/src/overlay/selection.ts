// Region selection state. Plain drag: select one area and finish on release.
// With multi-capture on: Shift+drag adds an area and keeps going, a click on an
// area removes it, a plain drag adds its area and finishes, Enter finishes.

import { contains, rectFromPoints, type Point } from './coords';
import type { Rect } from './types';

/** Drags shorter than this (desktop units) count as clicks. */
export const CLICK_SLOP = 3;

export interface RegionState {
  multi: boolean;
  areas: Rect[];
  drag: { from: Point; to: Point; additive: boolean } | null;
}

export type Step = { state: RegionState; done: Rect[] | null };

export function initial(multi: boolean): RegionState {
  return { multi, areas: [], drag: null };
}

export function press(s: RegionState, p: Point, shift: boolean): RegionState {
  return { ...s, drag: { from: p, to: p, additive: s.multi && shift } };
}

export function move(s: RegionState, p: Point): RegionState {
  return s.drag ? { ...s, drag: { ...s.drag, to: p } } : s;
}

export function release(s: RegionState): Step {
  const drag = s.drag;
  if (!drag) return { state: s, done: null };
  const rect = rectFromPoints(drag.from, drag.to);
  const base = { ...s, drag: null };
  if (rect.width < CLICK_SLOP && rect.height < CLICK_SLOP) {
    // A click: in multi mode it removes the area under it.
    const areas = s.multi ? s.areas.filter((a) => !contains(a, drag.from)) : s.areas;
    return { state: { ...base, areas }, done: null };
  }
  const areas = [...s.areas, rect];
  if (drag.additive) return { state: { ...base, areas }, done: null };
  return { state: { ...base, areas }, done: areas };
}

/** Enter: finish with the areas so far (nothing if there are none). */
export function confirm(s: RegionState): Rect[] | null {
  return s.areas.length > 0 ? s.areas : null;
}

/** Areas to draw, including the one being dragged. */
export function visible(s: RegionState): Rect[] {
  if (!s.drag) return s.areas;
  return [...s.areas, rectFromPoints(s.drag.from, s.drag.to)];
}
