// The editor's colour picker: the magnifier loupe that follows the pointer and
// the copied colour text (same formats as the overlay's colour picker).

import type { ColorFormat } from '../../overlay/types';
import { formatColor } from '../../overlay/tools';
import type { Point } from './types';

/** Pixels across the loupe (odd, so one sits in the middle). */
export const LOUPE_CELLS = 11;
/** CSS pixels per enlarged pixel. */
export const LOUPE_ZOOM = 10;
/** Distance from the pointer to the loupe (CSS pixels). */
export const LOUPE_OFFSET = 20;

/** `#rrggbb` as the user's colour format copies it; `null` if it is not a colour. */
export function colorValue(hex: string, format: ColorFormat): string | null {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) return null;
  const [r, g, b] = m.slice(1).map((h) => parseInt(h, 16));
  return formatColor({ r, g, b }, format);
}

/** The image pixels the loupe enlarges: a square around the pixel under `p`. */
export function loupeCells(p: Point): { sx: number; sy: number; cells: number } {
  const half = Math.floor(LOUPE_CELLS / 2);
  return { sx: Math.floor(p.x) - half, sy: Math.floor(p.y) - half, cells: LOUPE_CELLS };
}

/** Where a `size` loupe goes for a pointer at `at` (stage CSS pixels): below
 *  right of it, flipped to the other side near the stage's right or bottom edge. */
export function loupePlacement(at: Point, size: number, stage: { width: number; height: number }): { left: number; top: number } {
  const right = at.x + LOUPE_OFFSET;
  const below = at.y + LOUPE_OFFSET;
  return {
    left: right + size > stage.width ? at.x - LOUPE_OFFSET - size : right,
    top: below + size > stage.height ? at.y - LOUPE_OFFSET - size : below,
  };
}
