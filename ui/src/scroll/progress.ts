import { t } from '../lib/i18n';

/** Mirrors `scrolling::Progress`. `height` is in image pixels. */
export interface Progress {
  frames: number;
  height: number;
  running: boolean;
}

/** 12345 → "12,345" (fixed grouping: the UI is English-only for now). */
export const grouped = (n: number): string => String(Math.max(0, Math.round(n))).replace(/\B(?=(\d{3})+(?!\d))/g, ',');

export function progressText(p: Progress): string {
  if (!p.running) return t('scroll.finishing');
  if (p.frames <= 1) return t('scroll.starting');
  return t('scroll.progress', { frames: p.frames, height: grouped(p.height) });
}
