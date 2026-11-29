import type { Tool } from './types';

export interface KeyLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

export type Command =
  | { kind: 'tool'; tool: Tool }
  | {
      kind:
        | 'undo'
        | 'redo'
        | 'copy'
        | 'save'
        | 'saveAs'
        | 'delete'
        | 'zoomIn'
        | 'zoomOut'
        | 'zoomFit'
        | 'zoomActual'
        | 'escape'
        | 'close'
        | 'smaller'
        | 'larger'
        | 'addCapture';
    };

/** Physical keys (`code`), so layouts and Option-combinations do not matter. */
export const TOOL_KEYS: Record<string, Tool> = {
  KeyV: 'select',
  KeyA: 'arrow',
  KeyL: 'line',
  KeyR: 'rect',
  KeyE: 'ellipse',
  KeyP: 'pen',
  KeyH: 'highlighter',
  KeyT: 'text',
  KeyN: 'step',
  KeyB: 'blur',
  KeyS: 'spotlight',
  KeyC: 'crop',
  KeyI: 'picker',
};

export function commandFor(e: KeyLike, isMac: boolean): Command | null {
  const primary = isMac ? e.metaKey : e.ctrlKey;
  const other = isMac ? e.ctrlKey : e.metaKey;
  if (primary && !e.altKey && !other) {
    switch (e.code) {
      case 'KeyZ':
        return { kind: e.shiftKey ? 'redo' : 'undo' };
      case 'KeyY':
        return isMac ? null : { kind: 'redo' };
      case 'KeyC':
        return e.shiftKey ? null : { kind: 'copy' };
      case 'KeyS':
        return { kind: e.shiftKey ? 'saveAs' : 'save' };
      case 'Equal':
      case 'NumpadAdd':
        return { kind: 'zoomIn' };
      case 'Minus':
      case 'NumpadSubtract':
        return { kind: 'zoomOut' };
      case 'Digit0':
        return { kind: 'zoomFit' };
      case 'Digit1':
        return { kind: 'zoomActual' };
      case 'KeyW':
        return { kind: 'close' };
      case 'KeyA':
        return e.shiftKey ? { kind: 'addCapture' } : null;
      default:
        return null;
    }
  }
  if (e.metaKey || e.ctrlKey || e.altKey) return null;
  if (e.key === 'Escape') return { kind: 'escape' };
  if (e.key === 'Delete' || e.key === 'Backspace') return { kind: 'delete' };
  if (e.shiftKey) return null;
  if (e.code === 'BracketLeft') return { kind: 'smaller' };
  if (e.code === 'BracketRight') return { kind: 'larger' };
  const tool = TOOL_KEYS[e.code];
  return tool ? { kind: 'tool', tool } : null;
}
