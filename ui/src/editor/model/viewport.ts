import type { Box, Point } from './types';

/** Screen (CSS px, relative to the canvas) = image px × zoom + pan. */
export interface View {
  zoom: number;
  panX: number;
  panY: number;
}

export const MIN_ZOOM = 0.05;
export const MAX_ZOOM = 32;

export const clampZoom = (z: number): number => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

export const toImage = (v: View, sx: number, sy: number): Point => ({
  x: (sx - v.panX) / v.zoom,
  y: (sy - v.panY) / v.zoom,
});

export const toScreen = (v: View, ix: number, iy: number): Point => ({
  x: ix * v.zoom + v.panX,
  y: iy * v.zoom + v.panY,
});

/** Zoom by `factor`, keeping the image point under (sx, sy) where it is. */
export function zoomAt(v: View, factor: number, sx: number, sy: number): View {
  const zoom = clampZoom(v.zoom * factor);
  const k = zoom / v.zoom;
  return { zoom, panX: sx - (sx - v.panX) * k, panY: sy - (sy - v.panY) * k };
}

export const panBy = (v: View, dx: number, dy: number): View => ({ ...v, panX: v.panX + dx, panY: v.panY + dy });

/** Room kept free around a fitted canvas (screen px). */
export interface Inset {
  top: number;
  side: number;
}

/** `box` (image px) whole and centred in the free area; never above `maxZoom`. */
export function fitBox(box: Box, viewW: number, viewH: number, maxZoom: number, inset: Inset = { top: 24, side: 24 }): View {
  const availW = Math.max(1, viewW - 2 * inset.side);
  const availH = Math.max(1, viewH - inset.top - inset.side);
  const zoom = clampZoom(Math.min(availW / box.width, availH / box.height, maxZoom));
  return {
    zoom,
    panX: (viewW - box.width * zoom) / 2 - box.x * zoom,
    panY: inset.top + (availH - box.height * zoom) / 2 - box.y * zoom,
  };
}

/** `box` centred in the view at `zoom`. */
export function centerBox(zoom: number, box: Box, viewW: number, viewH: number): View {
  return { zoom, panX: (viewW - box.width * zoom) / 2 - box.x * zoom, panY: (viewH - box.height * zoom) / 2 - box.y * zoom };
}
