import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolve } from 'node:path';

const root = import.meta.dirname;

// Zwei Seiten: Hauptfenster (index.html) und Overlay (overlay.html)
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: 'es2022',
    rollupOptions: {
      input: {
        main: resolve(root, 'index.html'),
        overlay: resolve(root, 'overlay.html'),
        invpanel: resolve(root, 'invpanel.html'),
        logwin: resolve(root, 'logwin.html'),
      },
    },
  },
});
