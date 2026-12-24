import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

/** @type {import('@sveltejs/kit').Config} */
const config = {
  // Consult https://svelte.dev/docs#compile-time-svelte-preprocess
  // for more information about preprocessors
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      pages: 'build',
      assets: 'build',
      fallback: 'index.html',
      precompress: false,
      strict: true,
    }),
    paths: {
      // Firebase sirve en la raíz; `BASE_PATH` es para publicar bajo una carpeta.
      base: process.env.BASE_PATH ?? "",
    },
    alias: {
      $shared: "src/shared",
      $entities: "src/entities",
      $features: "src/features",
      $widgets: "src/widgets",
      $pages: "src/pages",
      $app_layer: "src/app",
    },
  },
};

export default config;
