import type { StringKey } from '../lib/i18n';
import type { HotkeyAction } from '../lib/settings-types';

export interface KeyEventLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export type Recorded =
  | { kind: 'pending' }
  | { kind: 'cancel' }
  | { kind: 'clear' }
  | { kind: 'done'; accelerator: string }
  /** macOS keeps this combo for itself (quit, close, hide, minimise, app switcher). */
  | { kind: 'reserved'; accelerator: string };

const NAMED: Record<string, string> = {
  Space: 'Space',
  Enter: 'Enter',
  NumpadEnter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  PrintScreen: 'PrintScreen',
  Minus: 'Minus',
  Equal: 'Equal',
  Comma: 'Comma',
  Period: 'Period',
  Slash: 'Slash',
};

const MODIFIER_CODES = new Set([
  'ShiftLeft',
  'ShiftRight',
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight',
  'OSLeft',
  'OSRight',
  'CapsLock',
  'Fn',
]);

/** Accelerator key name for a physical key (`KeyboardEvent.code`). */
export function keyName(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(code);
  if (digit) return digit[1];
  const fn = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (fn) return `F${fn[1]}`;
  return NAMED[code] ?? null;
}

/**
 * Held modifiers in accelerator order. Cmd is recorded as `Super` (the physical
 * key), not `CmdOrCtrl`: a recorded shortcut means exactly the keys pressed.
 * Conflict checks resolve `CmdOrCtrl` to `Super` on macOS, so both compare equal.
 */
function modifiers(e: KeyEventLike, isMac: boolean): string[] {
  const mods: string[] = [];
  if (isMac) {
    if (e.metaKey) mods.push('Super');
    if (e.ctrlKey) mods.push('Ctrl');
  } else {
    if (e.ctrlKey) mods.push('Ctrl');
    if (e.metaKey) mods.push('Super');
  }
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  return mods;
}

/** macOS combos that never reach an app's global hotkey (Cmd+Q/W/H/M/Tab). */
const MAC_RESERVED = new Set(['Q', 'W', 'H', 'M', 'TAB']);

export function isReserved(acc: string, isMac: boolean): boolean {
  if (!isMac) return false;
  const parts = acc.split('+').map((p) => p.trim());
  const key = parts.pop() ?? '';
  const mods = parts.map((m) => ALIASES[m.toLowerCase()] ?? m);
  return mods.length === 1 && (mods[0] === 'Super' || mods[0] === 'CmdOrCtrl') && MAC_RESERVED.has(key.toUpperCase());
}

/**
 * One key press while recording. The key comes from `e.code` (physical key), never
 * `e.key`: on macOS Option/Shift turn it into "å", "Dead", "%"…
 * Rust (`accelerator_check`) validates the result.
 */
export function recordKey(e: KeyEventLike, isMac: boolean): Recorded {
  if (MODIFIER_CODES.has(e.code)) return { kind: 'pending' };
  const anyModifier = e.metaKey || e.ctrlKey || e.altKey || e.shiftKey;
  if (e.code === 'Escape' && !anyModifier) return { kind: 'cancel' };
  if ((e.code === 'Backspace' || e.code === 'Delete') && !anyModifier) return { kind: 'clear' };
  const key = keyName(e.code);
  if (!key) return { kind: 'pending' };
  const accelerator = [...modifiers(e, isMac), key].join('+');
  if (isReserved(accelerator, isMac)) return { kind: 'reserved', accelerator };
  return { kind: 'done', accelerator };
}

/** Modifiers held right now, shown while waiting for the key (e.g. "⌥⇧", "Ctrl+Alt+"). */
export function modifierPreview(e: KeyEventLike, isMac: boolean): string {
  const mods = modifiers(e, isMac);
  if (mods.length === 0) return '';
  return displayAccel([...mods, ''].join('+'), isMac);
}

const ALIASES: Record<string, string> = {
  cmdorctrl: 'CmdOrCtrl',
  commandorcontrol: 'CmdOrCtrl',
  ctrl: 'Ctrl',
  control: 'Ctrl',
  alt: 'Alt',
  option: 'Alt',
  shift: 'Shift',
  super: 'Super',
  cmd: 'Super',
  command: 'Super',
  meta: 'Super',
};
const MAC_ORDER = ['Ctrl', 'Alt', 'Shift', 'CmdOrCtrl', 'Super'];
const OTHER_ORDER = ['CmdOrCtrl', 'Ctrl', 'Alt', 'Shift', 'Super'];
const MAC_SYMBOLS: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', CmdOrCtrl: '⌘', Super: '⌘' };
const OTHER_NAMES: Record<string, string> = { CmdOrCtrl: 'Ctrl', Ctrl: 'Ctrl', Alt: 'Alt', Shift: 'Shift', Super: 'Win' };
const KEY_SYMBOLS: Record<string, string> = {
  Up: '↑',
  Down: '↓',
  Left: '←',
  Right: '→',
  Minus: '-',
  Equal: '=',
  Comma: ',',
  Period: '.',
  Slash: '/',
};

export function displayAccel(acc: string | null, isMac: boolean): string {
  if (!acc) return '';
  const parts = acc.split('+').map((p) => p.trim());
  const key = parts.pop() ?? '';
  const order = isMac ? MAC_ORDER : OTHER_ORDER;
  const mods = parts.map((m) => ALIASES[m.toLowerCase()] ?? m).sort((a, b) => order.indexOf(a) - order.indexOf(b));
  const shown = KEY_SYMBOLS[key] ?? (key.length === 1 ? key.toUpperCase() : key);
  if (isMac) return mods.map((m) => MAC_SYMBOLS[m] ?? m).join('') + shown;
  return [...mods.map((m) => OTHER_NAMES[m] ?? m), shown].join('+');
}

/** Mirror of `registration::HotkeyStatus` (tag `status`). */
export type HotkeyStatus =
  | { status: 'registered' }
  | { status: 'unbound' }
  | { status: 'not_available' }
  | { status: 'conflict'; with: HotkeyAction }
  | { status: 'in_use' };

/** Mirror of `settings_view::HotkeyIssue`. */
export interface HotkeyIssue {
  action: HotkeyAction;
  kind: 'invalid' | 'same_key' | 'duplicate';
  with: HotkeyAction | null;
}

export type Flag =
  | { kind: 'conflict'; with: HotkeyAction }
  | { kind: 'invalid' }
  | { kind: 'duplicate' }
  | { kind: 'in_use' }
  | { kind: 'not_available' };

export function flagsFor(
  action: HotkeyAction,
  issues: HotkeyIssue[],
  status: Partial<Record<HotkeyAction, HotkeyStatus>>,
  changed: boolean,
): Flag[] {
  const flags: Flag[] = [];
  for (const issue of issues) {
    if (issue.action !== action) continue;
    if (issue.kind === 'invalid') flags.push({ kind: 'invalid' });
    else if (issue.kind === 'duplicate') flags.push({ kind: 'duplicate' });
    else if (issue.with) flags.push({ kind: 'conflict', with: issue.with });
  }
  if (!changed) {
    const s = status[action];
    if (s?.status === 'in_use') flags.push({ kind: 'in_use' });
    if (s?.status === 'not_available') flags.push({ kind: 'not_available' });
  }
  return flags;
}

const NOT_CAPTURE: HotkeyAction[] = ['pin_last', 'open_last', 'open_history'];

/** The delay applies to capture actions (capture modes and tools). */
export const isCaptureAction = (action: HotkeyAction): boolean => !NOT_CAPTURE.includes(action);

const TOOLS: HotkeyAction[] = ['ocr', 'color_picker', 'ruler'];

/** OCR, colour picker, ruler: always frozen, no after-capture step (mirrors `HotkeyAction::is_tool`). */
export const isToolAction = (action: HotkeyAction): boolean => TOOLS.includes(action);

/** Scrolling capture always uses the live screen, so its freeze setting is fixed. */
export const freezeApplies = (action: HotkeyAction): boolean => isCaptureAction(action) && action !== 'scrolling_capture';

export type Override = 'default' | 'on' | 'off';

export const freezeToOverride = (freeze: boolean | null): Override => (freeze === null ? 'default' : freeze ? 'on' : 'off');

export const overrideToFreeze = (o: Override): boolean | null => (o === 'default' ? null : o === 'on');

/** The "mode" column: what each action captures. */
export const ACTION_MODE: Record<HotkeyAction, StringKey | null> = {
  capture_region: 'mode.region',
  capture_window: 'mode.window',
  capture_screen: 'mode.screen',
  capture_all_screens: 'mode.all_screens',
  scrolling_capture: 'mode.scrolling',
  ocr: 'mode.region',
  color_picker: null,
  ruler: null,
  pin_last: null,
  open_last: null,
  open_history: null,
};
