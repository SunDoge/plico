import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
import { readComponentExamples } from './scripts/component-examples.mjs';

export default defineConfig(async ({ command }) => {
  const gallery = command === 'build';
  const directory = new URL('../apps/gallery/src/component_preview/', import.meta.url);
  const { components, sources } = await readComponentExamples(directory);
  return {
    plugins: [
      tailwindcss(),
      sveltekit({
        adapter: adapter({ pages: 'dist', assets: 'dist' }),
        // Each component declares its own entry. /gallery/ is a separate static app.
        prerender: { crawl: false },
      }),
    ],
    define: {
      __HAS_GALLERY__: JSON.stringify(Boolean(gallery)),
      __COMPONENT_EXAMPLES__: JSON.stringify(components),
      __COMPONENT_SOURCE__: JSON.stringify(sources),
    },
  };
});
