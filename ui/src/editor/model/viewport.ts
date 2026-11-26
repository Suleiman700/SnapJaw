import type { Point } from './types';

/** Screen (CSS px, relative to the canvas) = image px × zoom + pan. */
export interface View {
  zoom: number;
  panX: number;
  panY: number;
}

export const MIN_ZOOM = 0.05;
export const MAX_ZOOM = 32;

export const clampZoom = (z: number): number => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

/** Whole image visible and centred; never larger than `maxZoom`. */
export function fit(imgW: number, imgH: number, viewW: number, viewH: number, maxZoom: number, margin = 24): View {
  const availW = Math.max(1, viewW - 2 * margin);
  const availH = Math.max(1, viewH - 2 * margin);
  const zoom = clampZoom(Math.min(availW / imgW, availH / imgH, maxZoom));
  return centered(zoom, imgW, imgH, viewW, viewH);
}

export function centered(zoom: number, imgW: number, imgH: number, viewW: number, viewH: number): View {
  return { zoom, panX: (viewW - imgW * zoom) / 2, panY: (viewH - imgH * zoom) / 2 };
}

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
