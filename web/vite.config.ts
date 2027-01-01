import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Node's `process`, without pulling in all of Node's types for one variable.
declare const process: { env: Record<string, string | undefined> };

// Link previews only read full addresses, so the share tags in index.html are built from the site's own address.
const site = (process.env.SITE_URL || 'https://cardinal.afran.io').replace(/\/$/, '');

// The fonts and icons come straight from the desktop app's assets, one folder above the web root. The installable
// app's files (manifest, icons, service worker, share picture) are the ones the GPUI web build serves.
export default defineConfig({
  plugins: [
    react(),
    tailwindcss(),
    { name: 'site-address', transformIndexHtml: (html: string) => html.replaceAll('__SITE__', site) },
  ],
  base: './',
  publicDir: '../crates/cardinal/web/public',
  resolve: { alias: { '@': '/src' } },
  server: { fs: { allow: ['..'] } },
  build: {
    target: 'es2022',
    // React and the component libraries in chunks of their own, so the app's own code is cached apart from them.
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: 'react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/ },
            { name: 'vendor', test: /node_modules/ },
          ],
        },
      },
    },
  },
});
