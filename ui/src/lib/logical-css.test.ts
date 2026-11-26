import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

// RTL-ready layout (spec §4): window styles use logical properties only.
const SRC = fileURLToPath(new URL('..', import.meta.url));
const CHECKED = ['lib', 'editor', 'history', 'settings', 'preview', 'welcome', 'scroll', 'pin'];
const PHYSICAL =
  /(?:margin|padding|border)-(?:left|right)\b|(?:^|[\s;{"'])(?:left|right)\s*:|text-align\s*:\s*(?:left|right)|float\s*:\s*(?:left|right)/m;

function styleFiles(): string[] {
  const out: string[] = [];
  for (const dir of CHECKED) {
    let entries: string[];
    try {
      entries = readdirSync(SRC + dir, { recursive: true });
    } catch {
      continue; // that window does not exist yet
    }
    for (const entry of entries) {
      if (entry.endsWith('.svelte') || entry.endsWith('.css')) out.push(`${dir}/${entry}`);
    }
  }
  return out;
}

describe('RTL-ready CSS', () => {
  it('uses logical properties only', () => {
    const offenders = styleFiles().filter((f) => PHYSICAL.test(readFileSync(SRC + f, 'utf8')));
    expect(offenders).toEqual([]);
  });

  it('catches physical properties', () => {
    for (const bad of ['margin-left: 4px', 'a { left: 0 }', 'text-align: right', 'padding-right:1px', 'border-left: 1px solid']) {
      expect(PHYSICAL.test(bad)).toBe(true);
    }
    for (const ok of ['margin-inline-start: 4px', 'inset-inline-start: 0', 'text-align: start', 'justify-content: flex-end']) {
      expect(PHYSICAL.test(ok)).toBe(false);
    }
  });
});
