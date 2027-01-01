import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// The fonts and icons come straight from the desktop app's assets, one folder above the web root.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: './',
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
