import { describe, expect, it } from 'vitest';
import { direction, format, resolveLanguage, t } from './index';

describe('i18n', () => {
  it('looks up strings and fills placeholders', () => {
    expect(t('common.cancel')).toBe('Cancel');
    expect(format('{n} of {total}', { n: 2, total: 5 })).toBe('2 of 5');
    expect(format('{app}_{stamp}', { n: 1 })).toBe('{app}_{stamp}');
  });

  it('knows right-to-left languages', () => {
    expect(direction('he')).toBe('rtl');
    expect(direction('ar-EG')).toBe('rtl');
    expect(direction('en')).toBe('ltr');
  });

  it('falls back to English', () => {
    expect(resolveLanguage('fr')).toBe('en');
    expect(resolveLanguage('en')).toBe('en');
  });
});
