// Unlimited undo/redo over immutable values (spec §4).

export interface History<T> {
  past: T[];
  present: T;
  future: T[];
}

export const start = <T>(present: T): History<T> => ({ past: [], present, future: [] });

export function commit<T>(h: History<T>, next: T): History<T> {
  if (next === h.present) return h;
  return { past: [...h.past, h.present], present: next, future: [] };
}

export function undo<T>(h: History<T>): History<T> {
  if (h.past.length === 0) return h;
  return { past: h.past.slice(0, -1), present: h.past[h.past.length - 1], future: [h.present, ...h.future] };
}

export function redo<T>(h: History<T>): History<T> {
  if (h.future.length === 0) return h;
  return { past: [...h.past, h.present], present: h.future[0], future: h.future.slice(1) };
}

export const canUndo = <T>(h: History<T>): boolean => h.past.length > 0;
export const canRedo = <T>(h: History<T>): boolean => h.future.length > 0;

/** Show `next` without a history step (a slider being dragged). */
export const live = <T>(h: History<T>, next: T): History<T> => ({ ...h, present: next });

/** End a live edit that started from `base`: one step from `base` to `next`. */
export const commitFrom = <T>(h: History<T>, base: T, next: T): History<T> => commit({ ...h, present: base }, next);
