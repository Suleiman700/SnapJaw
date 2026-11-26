import { describe, expect, it } from 'vitest';
import { closePlan, escapeStep } from './close';
import { emptyDoc } from './shapes';

describe('escape', () => {
  it('finishes the text edit first, then cancels a gesture, then deselects, then closes', () => {
    expect(escapeStep({ editingText: true, gesture: true, selected: true })).toBe('finishText');
    expect(escapeStep({ editingText: false, gesture: true, selected: true })).toBe('cancelGesture');
    expect(escapeStep({ editingText: false, gesture: false, selected: true })).toBe('deselect');
    expect(escapeStep({ editingText: false, gesture: false, selected: false })).toBe('close');
  });
});

describe('closing keeps the capture', () => {
  const doc = emptyDoc(10, 10);
  const edited = { ...doc, shapes: [] };

  it('copies and saves a capture that was never saved', () => {
    expect(closePlan({ deleted: false, savedDoc: null, doc })).toEqual({ copy: true, save: true });
  });

  it('does nothing after Delete', () => {
    expect(closePlan({ deleted: true, savedDoc: null, doc })).toEqual({ copy: false, save: false });
  });

  it('after a save, copies and re-saves only unsaved edits', () => {
    expect(closePlan({ deleted: false, savedDoc: doc, doc })).toEqual({ copy: true, save: false });
    expect(closePlan({ deleted: false, savedDoc: doc, doc: edited })).toEqual({ copy: true, save: true });
  });
});
