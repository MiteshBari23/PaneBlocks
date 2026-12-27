import { defineConfig } from 'astro/config';

export default defineConfig({
  // Pages read block sources and READMEs from ../blocks at build time.
  vite: { server: { fs: { allow: ['..'] } } },
  markdown: { shikiConfig: { themes: { light: 'github-light', dark: 'github-dark' } } },
});
