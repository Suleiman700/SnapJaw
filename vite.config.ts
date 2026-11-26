import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';

// One HTML page per window. Each window task appends its page.
const pages = ['overlay', 'editor', 'preview', 'settings', 'welcome', 'scroll', 'pin'];

// Tauri serves `ui/dist` in release builds and this dev server in `tauri dev`.
export default defineConfig({
  root: 'ui',
  plugins: [svelte({ configFile: fileURLToPath(new URL('./svelte.config.js', import.meta.url)) })],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    rollupOptions: {
      input: Object.fromEntries(pages.map((p) => [p, fileURLToPath(new URL(`./ui/${p}.html`, import.meta.url))])),
    },
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
