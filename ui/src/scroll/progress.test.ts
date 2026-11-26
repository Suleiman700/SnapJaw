import { describe, expect, it } from 'vitest';
import { grouped, progressText } from './progress';

describe('scrolling progress', () => {
  it('groups pixel heights', () => {
    expect(grouped(0)).toBe('0');
    expect(grouped(999)).toBe('999');
    expect(grouped(12345)).toBe('12,345');
    expect(grouped(1234567.4)).toBe('1,234,567');
    expect(grouped(-5)).toBe('0');
  });

  it('describes each phase', () => {
    expect(progressText({ frames: 0, height: 0, running: true })).toBe('Starting…');
    expect(progressText({ frames: 1, height: 900, running: true })).toBe('Starting…');
    expect(progressText({ frames: 7, height: 5400, running: true })).toBe('7 frames · 5,400 px');
    expect(progressText({ frames: 7, height: 5400, running: false })).toBe('Finishing…');
  });
});
