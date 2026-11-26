export type ThemeSetting = 'system' | 'light' | 'dark';

/** `theme.css` maps `system` to the OS preference. */
export function applyTheme(root: HTMLElement, theme: ThemeSetting): void {
  root.dataset.theme = theme;
}
