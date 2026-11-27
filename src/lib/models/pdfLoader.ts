// Model 層: pdf.js で PDF をページごとのテキスト・画像に変換する（ブラウザ内で完結、オフライン）
import { getDocument, GlobalWorkerOptions } from "pdfjs-dist";
import type { PDFPageProxy } from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import type { PdfPage } from "./types";

GlobalWorkerOptions.workerSrc = workerUrl;

/** 読み込むページ数の上限（これ以降は省略） */
export const MAX_PDF_PAGES = 200;
/** これより文字が少ないページはスキャン画像とみなし、画像として読ませる */
const SCANNED_PAGE_MIN_CHARS = 20;
/** 画像化するときの長辺ピクセル数 */
const RENDER_LONG_SIDE = 1280;

const ASSETS = "/pdfjs";

export interface PdfContent {
  pages: PdfPage[];
  totalPages: number;
}

async function pageText(page: PDFPageProxy): Promise<string> {
  const content = await page.getTextContent();
  let text = "";
  for (const item of content.items) {
    if ("str" in item) text += item.str + (item.hasEOL ? "\n" : "");
  }
  // NFKC: PDF によっては漢字が康熙部首（"⼈" U+2F08 など）として取り出されるので通常の漢字に揃える
  return text
    .normalize("NFKC")
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

async function renderPage(page: PDFPageProxy): Promise<string> {
  const base = page.getViewport({ scale: 1 });
  const viewport = page.getViewport({ scale: RENDER_LONG_SIDE / Math.max(base.width, base.height) });
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(viewport.width);
  canvas.height = Math.ceil(viewport.height);
  await page.render({ canvas, viewport }).promise;
  const dataUrl = canvas.toDataURL("image/jpeg", 0.85);
  canvas.width = 0;
  canvas.height = 0;
  return dataUrl;
}

/**
 * PDF を読み込む。
 * @param renderScanned 文字のないページを画像化するか（画像エンコーダが無効なら false）
 */
export async function loadPdf(data: ArrayBuffer, renderScanned: boolean): Promise<PdfContent> {
  const task = getDocument({
    data,
    cMapUrl: `${ASSETS}/cmaps/`,
    cMapPacked: true,
    standardFontDataUrl: `${ASSETS}/standard_fonts/`,
    wasmUrl: `${ASSETS}/wasm/`,
    iccUrl: `${ASSETS}/iccs/`,
  });

  try {
    const doc = await task.promise;
    const count = Math.min(doc.numPages, MAX_PDF_PAGES);
    const pages: PdfPage[] = [];
    for (let n = 1; n <= count; n++) {
      const page = await doc.getPage(n);
      const text = await pageText(page);
      const scanned = text.replace(/\s/g, "").length < SCANNED_PAGE_MIN_CHARS;
      const image = scanned && renderScanned ? await renderPage(page) : undefined;
      pages.push({ number: n, text, image });
      page.cleanup();
    }
    return { pages, totalPages: doc.numPages };
  } finally {
    // v6 では読み込みタスク側で文書とワーカーを破棄する
    await task.destroy();
  }
}
