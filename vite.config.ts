import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;

// Tauri 用の Vite 設定（https://v2.tauri.app/start/frontend/vite/）
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
    // ブラウザで開発サーバーを開いた時、推論 API はアプリ側 (src-tauri/src/server.rs) へ転送する
    proxy: { "/api": "http://127.0.0.1:1430" },
  },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
  },
});
