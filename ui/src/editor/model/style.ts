import type { Style } from './types';

export const PALETTE = ['#e5484d', '#f76b15', '#ffc53d', '#46a758', '#0090ff', '#8e4ec6', '#ffffff', '#1c2024'];

/** The highlighter is this many times the stroke width. */
export const HIGHLIGHTER_FACTOR = 5;
export const LINE_HEIGHT = 1.25;
export const FONT_FAMILY = 'system-ui, -apple-system, "Segoe UI", Roboto, sans-serif';

const scale = (density: number): number => Math.max(1, Math.min(4, density));

/** Defaults in image pixels; `density` ≈ image pixels per screen point. */
export function defaultStyle(density: number): Style {
  const d = scale(density);
  return { color: PALETTE[0], width: Math.round(3 * d), fontSize: Math.round(20 * d), fill: false, blurMode: 'pixelate' };
}

export const widthOptions = (density: number): number[] => [1, 2, 3, 5, 8].map((w) => Math.round(w * scale(density)));
export const fontOptions = (density: number): number[] => [14, 20, 28, 40, 56].map((f) => Math.round(f * scale(density)));

/** Pixel block size of a new blur area. */
export const blurBlock = (width: number): number => Math.max(6, width * 4);

export const fontFor = (size: number): string => `600 ${size}px ${FONT_FAMILY}`;

export interface TextLayout {
  lines: string[];
  width: number;
  height: number;
  lineHeight: number;
}

export function layoutText(text: string, fontSize: number, measure: (line: string) => number): TextLayout {
  const lines = text.split('\n');
  const lineHeight = fontSize * LINE_HEIGHT;
  const width = Math.max(1, ...lines.map(measure));
  return { lines, width: Math.ceil(width), height: Math.ceil(lines.length * lineHeight), lineHeight };
}

export function toHex(r: number, g: number, b: number): string {
  return `#${[r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}
