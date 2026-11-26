import type { HotkeyAction, Settings } from '../lib/settings-types';

export const TABS = ['general', 'capture', 'hotkeys', 'output', 'history', 'permissions'] as const;
export type Tab = (typeof TABS)[number];

/** Input ranges (Rust `normalize` clamps the same way on save). */
export const LIMITS = {
  pngLevel: [1, 9],
  jpegQuality: [1, 100],
  magnifierZoom: [2, 32],
  stackPadding: [0, 256],
  maxAgeDays: [1, 3650],
  maxSizeMb: [50, 1_000_000],
} as const;

export const clone = (s: Settings): Settings => JSON.parse(JSON.stringify(s)) as Settings;

export const isDirty = (draft: Settings, saved: Settings): boolean => JSON.stringify(draft) !== JSON.stringify(saved);

export function clampInt(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, Math.round(value)));
}

/** An optional limit: `null` when switched off. */
export function limitValue(enabled: boolean, value: number, min: number, max: number): number | null {
  return enabled ? clampInt(value, min, max) : null;
}

/** Actions whose shortcut text differs from the saved one. */
export function changedActions(draft: Settings, saved: Settings): Set<HotkeyAction> {
  const before = new Map(saved.hotkeys.map((b) => [b.action, b.accelerator]));
  return new Set(draft.hotkeys.filter((b) => before.get(b.action) !== b.accelerator).map((b) => b.action));
}
