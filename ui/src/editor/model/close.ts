// What Esc does, and what closing the editor does with the capture.

import type { Doc } from './types';

export type EscapeStep = 'finishText' | 'cancelGesture' | 'deselect' | 'close';

/** Esc undoes the innermost thing in progress; only an Esc with nothing active closes. */
export function escapeStep(s: { editingText: boolean; gesture: boolean; selected: boolean }): EscapeStep {
  if (s.editingText) return 'finishText';
  if (s.gesture) return 'cancelGesture';
  if (s.selected) return 'deselect';
  return 'close';
}

export interface ClosePlan {
  copy: boolean;
  save: boolean;
}

/**
 * Closing keeps the capture: copy it, and save it unless the saved file already
 * shows this exact document. `savedDoc` is the document as last saved this
 * session (history entries are immutable, so identity means "no edits since").
 */
export function closePlan(s: { deleted: boolean; savedDoc: Doc | null; doc: Doc }): ClosePlan {
  if (s.deleted) return { copy: false, save: false };
  return { copy: true, save: s.savedDoc !== s.doc };
}
