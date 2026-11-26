// Externalised UI strings (spec §4: English only at launch, RTL-ready).
import { common } from './common.en';
import { editor } from './editor.en';
import { overlay } from './overlay.en';
import { pin } from './pin.en';
import { preview } from './preview.en';
import { scroll } from './scroll.en';
import { settings } from './settings.en';
import { welcome } from './welcome.en';

const en = { ...common, ...editor, ...overlay, ...pin, ...preview, ...scroll, ...settings, ...welcome } as const;

export type StringKey = keyof typeof en;
export type Params = Record<string, string | number>;

const SUPPORTED = ['en'] as const;
const RTL = new Set(['ar', 'fa', 'he', 'ur']);

/** Replace `{name}` with `params.name`; unknown placeholders stay as written. */
export function format(text: string, params: Params): string {
  return text.replace(/\{(\w+)\}/g, (match, name: string) => (name in params ? String(params[name]) : match));
}

export function t(key: StringKey, params?: Params): string {
  const text: string = en[key];
  return params ? format(text, params) : text;
}

export function resolveLanguage(lang: string): (typeof SUPPORTED)[number] {
  return (SUPPORTED as readonly string[]).includes(lang) ? (lang as 'en') : 'en';
}

export function direction(lang: string): 'ltr' | 'rtl' {
  return RTL.has(lang.split('-')[0].toLowerCase()) ? 'rtl' : 'ltr';
}

export function applyLocale(root: HTMLElement, lang: string): void {
  const resolved = resolveLanguage(lang);
  root.lang = resolved;
  root.dir = direction(resolved);
}
