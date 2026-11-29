// Erase: fill an area, or each piece of text in it, with the colour around it.
// The colour is the per-channel median of a thin ring just outside the box, read
// from the original capture, so text or edges crossing the ring do not tint it.

import type { Box } from './types';
import { toHex } from './style';

/** The original capture's pixels: `read` gives RGBA rows of a whole-pixel box inside it. */
export interface PixelSource {
  width: number;
  height: number;
  read(b: Box): Uint8ClampedArray;
}

/** A filled spot of an "Erase text" area (image pixels). */
export interface Spot extends Box {
  color: string;
}

/** Ring width around an erased area (image pixels). */
export const RING = 3;
/** How far each found text box is grown before it is filled. */
export const TEXT_PAD = 2;

/** Whole pixels covering `b`, limited to `limit`; `null` when nothing is left. */
function cover(b: Box, limit: Box): Box | null {
  if (![b.x, b.y, b.width, b.height].every(Number.isFinite)) return null;
  const x1 = Math.max(limit.x, Math.floor(b.x));
  const y1 = Math.max(limit.y, Math.floor(b.y));
  const x2 = Math.min(limit.x + limit.width, Math.ceil(b.x + b.width));
  const y2 = Math.min(limit.y + limit.height, Math.ceil(b.y + b.height));
  return x2 > x1 && y2 > y1 ? { x: x1, y: y1, width: x2 - x1, height: y2 - y1 } : null;
}

/** The strips of a `ring`-wide band just outside `b` (rounded outwards),
 *  clamped to a `width`×`height` image. Empty when `b` covers the image. */
export function ringStrips(b: Box, ring: number, width: number, height: number): Box[] {
  const image = { x: 0, y: 0, width, height };
  const x0 = Math.floor(b.x);
  const y0 = Math.floor(b.y);
  const x1 = Math.ceil(b.x + b.width);
  const y1 = Math.ceil(b.y + b.height);
  const clampX = (v: number) => Math.min(width, Math.max(0, v));
  const clampY = (v: number) => Math.min(height, Math.max(0, v));
  const [ox0, ox1, oy0, oy1] = [clampX(x0 - ring), clampX(x1 + ring), clampY(y0 - ring), clampY(y1 + ring)];
  const [ix0, ix1, iy0, iy1] = [clampX(x0), clampX(x1), clampY(y0), clampY(y1)];
  const strips: (Box | null)[] = [
    cover({ x: ox0, y: oy0, width: ox1 - ox0, height: iy0 - oy0 }, image),
    cover({ x: ox0, y: iy1, width: ox1 - ox0, height: oy1 - iy1 }, image),
    cover({ x: ox0, y: iy0, width: ix0 - ox0, height: iy1 - iy0 }, image),
    cover({ x: ix1, y: iy0, width: ox1 - ix1, height: iy1 - iy0 }, image),
  ];
  return strips.filter((s): s is Box => s !== null);
}

/** Per-channel median of RGBA pixel runs as `#rrggbb` (`null` without pixels). */
export function medianColor(chunks: Uint8ClampedArray[]): string | null {
  const hist = [new Uint32Array(256), new Uint32Array(256), new Uint32Array(256)];
  let n = 0;
  for (const data of chunks) {
    for (let i = 0; i + 3 < data.length; i += 4) {
      hist[0][data[i]] += 1;
      hist[1][data[i + 1]] += 1;
      hist[2][data[i + 2]] += 1;
      n += 1;
    }
  }
  if (n === 0) return null;
  // The lower median: the value at position ⌊(n − 1) / 2⌋ in sorted order.
  const target = Math.floor((n - 1) / 2);
  const channel = (h: Uint32Array) => {
    let seen = 0;
    for (let v = 0; v < 256; v += 1) {
      seen += h[v];
      if (seen > target) return v;
    }
    return 255;
  };
  return toHex(channel(hist[0]), channel(hist[1]), channel(hist[2]));
}

/** The colour around `b` in `src`: the median of a `ring`-wide band outside it.
 *  A box covering the whole image uses the band just inside its edge instead. */
export function ringMedian(src: PixelSource, b: Box, ring = RING): string | null {
  let strips = ringStrips(b, ring, src.width, src.height);
  if (strips.length === 0) {
    const inside = cover(b, { x: 0, y: 0, width: src.width, height: src.height });
    if (!inside) return null;
    const inner = { x: inside.x + ring, y: inside.y + ring, width: inside.width - 2 * ring, height: inside.height - 2 * ring };
    strips = inner.width > 0 && inner.height > 0 ? ringStrips(inner, ring, src.width, src.height) : [inside];
  }
  return medianColor(strips.map((s) => src.read(s)));
}

/** Found text boxes grown by `pad` and limited to `area` (whole pixels). */
export function textSpots(boxes: Box[], area: Box, pad = TEXT_PAD): Box[] {
  const out: Box[] = [];
  for (const b of boxes) {
    const spot = cover({ x: b.x - pad, y: b.y - pad, width: b.width + 2 * pad, height: b.height + 2 * pad }, area);
    if (spot) out.push(spot);
  }
  return out;
}

/** The spots that remove the text in `boxes`, each with its own surrounding colour. */
export function eraseSpots(src: PixelSource, boxes: Box[], area: Box): Spot[] {
  return textSpots(boxes, area).flatMap((b) => {
    const color = ringMedian(src, b);
    return color ? [{ ...b, color }] : [];
  });
}
