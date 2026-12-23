import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

const serviceWorker: Plugin = {
  name: "service-worker",
  enforce: "post",
  async generateBundle(_, archivos) {
    const html = archivos["index.html"];
    if (html?.type !== "asset") throw new Error("falta index.html");
    const rutas = Object.keys(archivos).filter((r) => r !== "index.html").map((r) => `/${r}`);
    const huella = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify([rutas, html.source])));
    const version = [...new Uint8Array(huella)].slice(0, 6).join("-");
    const codigo = await this.fs.readFile("src/sw.js", { encoding: "utf8" });
    const source = `const ARCHIVOS = ${JSON.stringify(rutas)};\nconst VERSION = "${version}";\n${codigo}`;
    this.emitFile({ type: "asset", fileName: "sw.js", source });
  },
};

export default defineConfig({
  plugins: [tailwindcss(), svelte(), serviceWorker],
  server: { proxy: { "^/api/|^/[^/]+/(api|paginas|pdfs)/": "http://127.0.0.1:8602" } },
});
