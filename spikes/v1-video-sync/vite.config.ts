import { defineConfig } from "vite";

// Porta fixa usada por tauri.conf.json (devUrl).
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022" },
});
