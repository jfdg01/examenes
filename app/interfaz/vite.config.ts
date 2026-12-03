import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  server: { proxy: { "^/api/|^/[^/]+/(api|paginas|pdfs)/": "http://127.0.0.1:8602" } },
});
