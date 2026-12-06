import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

const host = process.env.TAURI_DEV_HOST;

// The message catalogs live at the repository root so the Rust core can embed the same files.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    fs: { allow: ["../.."] },
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // Android system WebViews can be old. Keep the output conservative.
    target: "es2020",
    sourcemap: false,
  },
});
