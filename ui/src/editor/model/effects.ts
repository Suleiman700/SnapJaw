// The effects tool: one toolbar button for blur, pixelate, erase and erase text.

import type { EffectMode, Tool } from './types';

export const EFFECT_MODES: EffectMode[] = ['blur', 'pixelate', 'erase', 'eraseText'];

export const nextEffect = (mode: EffectMode): EffectMode => EFFECT_MODES[(EFFECT_MODES.indexOf(mode) + 1) % EFFECT_MODES.length];

/** The effect after pressing the effects shortcut: the current one when the
 *  tool is not active yet, else the next. */
export const effectKey = (tool: Tool, mode: EffectMode): EffectMode => (tool === 'blur' ? nextEffect(mode) : mode);
