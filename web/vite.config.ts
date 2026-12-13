import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  resolve: { alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) } },
  // `host: true` 监听 0.0.0.0：便于用同一局域网内的另一台机器（如 Windows）测渲染。
  server: { host: true, port: 5199, strictPort: true },
});
