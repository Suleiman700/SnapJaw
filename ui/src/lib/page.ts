import './theme.css';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { mount, type Component } from 'svelte';
import { applyLocale } from './i18n';
import { applyTheme } from './theme';
import type { Settings } from './settings-types';

/** Mount a window's root component with the user's theme and language, and keep
 *  both in sync when settings change in another window. */
export async function boot(component: Component): Promise<void> {
  const root = document.documentElement;
  const apply = (s: Settings) => {
    applyTheme(root, s.general.theme);
    applyLocale(root, s.general.language);
  };
  applyTheme(root, 'system');
  applyLocale(root, 'en');
  try {
    apply(await invoke<Settings>('get_settings'));
  } catch {
    // Keep the defaults; the window still works.
  }
  void listen<Settings>('settings:changed', (e) => apply(e.payload));
  mount(component, { target: document.getElementById('app')! });
}
