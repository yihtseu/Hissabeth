// The landing page, deployed to GitHub Pages. `base: './'` keeps it working both at a
// custom domain and under /Hissabeth/ on github.io.
import { defineConfig } from 'vite';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
    root: import.meta.dirname,
    base: './',
    plugins: [tailwindcss()],
    build: { outDir: 'dist', emptyOutDir: true },
});
