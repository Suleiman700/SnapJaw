// Session memory of each tool's last-used sizes. Colour stays shared across tools.

import type { Style, Tool } from './types';

export type ToolMemory = Partial<Record<Tool, Partial<Style>>>;

const PER_TOOL = ['width', 'fontSize', 'fill', 'arrow'] as const satisfies readonly (keyof Style)[];

function pick(s: Partial<Style>): Partial<Style> {
  const out: Partial<Style> = {};
  for (const k of PER_TOOL) {
    if (s[k] !== undefined) (out as Record<string, unknown>)[k] = s[k];
  }
  return out;
}

export function remember(mem: ToolMemory, tool: Tool, patch: Partial<Style>): ToolMemory {
  const kept = pick(patch);
  if (Object.keys(kept).length === 0) return mem;
  return { ...mem, [tool]: { ...mem[tool], ...kept } };
}

/** `current` with `tool`'s remembered sizes, or the defaults if it has none yet. */
export function recall(mem: ToolMemory, tool: Tool, current: Style, defaults: Style): Style {
  return { ...current, ...pick(defaults), ...mem[tool] };
}
