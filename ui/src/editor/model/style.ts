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
  const strength = Math.round(DEFAULT_STRENGTH * d);
  return {
    color: PALETTE[0],
    width: Math.round(3 * d),
    fontSize: Math.round(20 * d),
    fill: false,
    effect: 'pixelate',
    blurRadius: strength,
    pixelSize: strength,
    eraseFill: null,
    arrow: 'plain',
  };
}

/** Blur and pixelate strength at 1× (image pixels); also for older documents without one. */
export const DEFAULT_STRENGTH = 8;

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
