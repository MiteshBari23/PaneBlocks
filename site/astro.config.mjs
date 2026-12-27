import { defineConfig } from 'astro/config';

export default defineConfig({
  // GitHub Pages serves the site under /<repo>/; the deploy workflow sets this.
  base: process.env.BASE_PATH || '/',
  // Pages read block sources and READMEs from ../blocks at build time.
  vite: { server: { fs: { allow: ['..'] } } },
  markdown: { shikiConfig: { themes: { light: 'github-light', dark: 'github-dark' } } },
});
