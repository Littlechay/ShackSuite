import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Port 1420 is Tauri's default dev port. The Shack Server allows this origin.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // The detailed world coastline (Natural Earth 50m, ~750 kB) is its own chunk, loaded only
  // when the map is opened. It is bundled so the map works offline.
  build: { chunkSizeWarningLimit: 800 },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
