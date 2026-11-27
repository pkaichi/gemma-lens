import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;

/**
 * pdf.js が実行時に読む補助ファイル（日本語 PDF 用の CMap、標準フォント、画像デコーダの wasm など）を
 * `/pdfjs/<dir>/` で配信・同梱する。オフライン動作のため CDN は使わない。
 */
function pdfjsAssets(): Plugin {
  const root = dirname(createRequire(import.meta.url).resolve("pdfjs-dist/package.json"));
  const dirs = ["cmaps", "standard_fonts", "wasm", "iccs"];
  const prefix = "/pdfjs/";

  return {
    name: "pdfjs-assets",
    configureServer(server) {
      server.middlewares.use(prefix, (req, res, next) => {
        const rel = decodeURIComponent((req.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const [dir] = rel.split("/");
        const file = join(root, rel);
        if (!dirs.includes(dir) || rel.includes("..") || !existsSync(file) || !statSync(file).isFile()) return next();
        if (file.endsWith(".wasm")) res.setHeader("Content-Type", "application/wasm");
        res.end(readFileSync(file));
      });
    },
    generateBundle() {
      // pdf.js 本体のライセンス（Apache-2.0）。各フォルダのライセンスは下のループで一緒に同梱される
      this.emitFile({ type: "asset", fileName: "pdfjs/LICENSE", source: readFileSync(join(root, "LICENSE")) });
      for (const dir of dirs) {
        for (const name of readdirSync(join(root, dir))) {
          const file = join(root, dir, name);
          if (!statSync(file).isFile()) continue;
          this.emitFile({ type: "asset", fileName: `pdfjs/${dir}/${name}`, source: readFileSync(file) });
        }
      }
    },
  };
}

// Tauri 用の Vite 設定（https://v2.tauri.app/start/frontend/vite/）
export default defineConfig({
  plugins: [svelte(), pdfjsAssets()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    // モデル（数 GB）のダウンロード中の書き込みも監視しない
    watch: { ignored: ["**/src-tauri/**", "**/models/**"] },
    // ブラウザで開発サーバーを開いた時、推論 API はアプリ側 (src-tauri/src/server.rs) へ転送する
    proxy: { "/api": "http://127.0.0.1:1430" },
  },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
  },
});
