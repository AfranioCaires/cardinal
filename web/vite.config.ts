import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// The fonts come straight from the desktop app's assets, one folder above the web root.
export default defineConfig({
  plugins: [svelte()],
  base: './',
  server: { fs: { allow: ['..'] } },
  build: { target: 'es2022' },
});
