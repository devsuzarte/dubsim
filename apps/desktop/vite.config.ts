/// <reference types="vitest/config" />
// Configuração do Vite para o Tauri 2, conforme https://v2.tauri.app/start/frontend/vite/
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  // Mantém os erros do Rust visíveis no terminal do `tauri dev`.
  clearScreen: false,
  server: {
    // Porta fixa: o `devUrl` do tauri.conf.json aponta para ela.
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: {
      // O Vite não precisa observar o código Rust.
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    // WebView2 (Windows) é baseado no Chromium.
    target: process.env.TAURI_ENV_PLATFORM == "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/teste/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
